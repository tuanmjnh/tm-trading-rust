use gpui::{
    AnyElement, ClickEvent, ClipboardItem, Context, FontWeight, MouseButton, MouseDownEvent, Role,
    deferred, div, prelude::*, px,
};
use gpui_kit::component::Disableable as _;

use super::super::helpers::*;
use super::super::worker::WorkerCommand;
use super::super::{AppView, SlideoverKind};
use crate::components::icons::Icon;
use crate::components::theme::Theme;
use crate::components::{alert, dropdown_menu, widgets};
use crate::i18n::t;
use tm_trading_contracts::OperationActionDto;

impl AppView {
    pub(in crate::app) fn slideover_body(
        &self,
        kind: &SlideoverKind,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *theme;
        let lang = self.settings.language;
        match kind {
            SlideoverKind::Terms => div()
                .text_size(px(12.))
                .line_height(px(19.))
                .text_color(theme.text)
                .child(t(lang, "terms.body"))
                .into_any_element(),
            SlideoverKind::Security => div()
                .text_size(px(12.))
                .line_height(px(19.))
                .text_color(theme.text)
                .child(t(lang, "security.body"))
                .into_any_element(),
            SlideoverKind::ServicesManager => {
                let api_url = crate::config_value("TM_TRADING_API_URL")
                    .unwrap_or_else(|| self.settings.api_url.clone());
                let is_loopback = crate::services::local_stack::is_loopback_api_url(&api_url);
                let conn_label = connection_label(&self.connection, lang);
                let conn_color = match self.connection {
                    super::super::ConnectionState::Connected => theme.success,
                    super::super::ConnectionState::Connecting => theme.warning,
                    super::super::ConnectionState::Disconnected(_) => theme.danger,
                };

                let any_running = !self.local_processes.is_empty()
                    || matches!(self.connection, super::super::ConnectionState::Connected);
                let mut api_actions = div().flex().items_center().justify_end().gap(px(4.));
                if is_loopback {
                    api_actions = api_actions
                        .child(
                            widgets::icon_button(
                                "mgr-start-all",
                                Icon::Rocket,
                                t(lang, "settings.start_all"),
                                &theme,
                            )
                            .on_click(cx.listener(
                                |this, _: &ClickEvent, _w, cx| {
                                    this.start_local_stack(cx);
                                },
                            )),
                        )
                        .child(
                            widgets::icon_button(
                                "mgr-restart-all",
                                Icon::RefreshCw,
                                t(lang, "settings.restart_all"),
                                &theme,
                            )
                            .disabled(!any_running)
                            .on_click(cx.listener(
                                |this, _: &ClickEvent, _w, cx| {
                                    this.restart_local_stack(cx);
                                },
                            )),
                        )
                        .child(
                            widgets::icon_button(
                                "mgr-stop-all",
                                Icon::CircleX,
                                t(lang, "settings.stop_all"),
                                &theme,
                            )
                            .disabled(!any_running)
                            .on_click(cx.listener(
                                |this, _: &ClickEvent, _w, cx| {
                                    this.request_stop_local_stack(cx);
                                },
                            )),
                        );
                } else {
                    api_actions = api_actions.child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme.warning)
                            .child(t(lang, "settings.stack_remote_only")),
                    );
                }

                let api_panel = panel(
                    &theme,
                    t(lang, "services_mgr.api_section"),
                    None,
                    None,
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap(px(8.))
                        .w_full()
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(8.))
                                .flex_1()
                                .min_w(px(0.))
                                .child(
                                    div()
                                        .truncate()
                                        .text_size(px(12.))
                                        .text_color(theme.text)
                                        .child(api_url),
                                )
                                .child(widgets::badge(
                                    conn_label,
                                    conn_color,
                                    theme.surface_hover,
                                    &theme,
                                )),
                        )
                        .child(api_actions),
                );

                let find_proc = |exe_name: &str| {
                    self.local_processes
                        .iter()
                        .find(|p| p.name.eq_ignore_ascii_case(exe_name))
                        .cloned()
                };

                // Core local daemons (Management API & Host Agent) with live PID/RAM/CPU
                // and right-click / `⋮` context menu.
                let mut core_list = div().flex().flex_col().gap(px(6.)).w_full();
                for (c_idx, (menu_key, display_name, exe_name, log_file, log_title)) in [
                    (
                        "core:management-api",
                        "Management API",
                        "tm-trading-management-api",
                        "api.log",
                        "TM Trading API Log",
                    ),
                    (
                        "core:agent",
                        "Host Agent",
                        "tm-trading-agent",
                        "agent.log",
                        "TM Trading Agent Log",
                    ),
                ]
                .into_iter()
                .enumerate()
                {
                    let proc_info = find_proc(exe_name);
                    let is_running = proc_info.is_some();
                    let metrics = match &proc_info {
                        Some(p) => format!(
                            "PID {} · RAM {:.1} MB · CPU {:.1}s",
                            p.pid, p.memory_mb, p.cpu_secs
                        ),
                        None => t(lang, "state.stopped").to_owned(),
                    };
                    let badge_label = if is_running {
                        t(lang, "state.running")
                    } else {
                        t(lang, "state.stopped")
                    };
                    let badge_color = if is_running {
                        theme.success
                    } else {
                        theme.muted
                    };
                    let is_open = self.open_service_menu.as_deref() == Some(menu_key);
                    let menu_pos = if is_open { self.service_menu_pos } else { None };
                    let trigger = div()
                        .id(("mgr-core-more", c_idx))
                        .role(Role::Button)
                        .aria_label("Core service actions")
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(28.))
                        .rounded(theme.r(6.))
                        .cursor_pointer()
                        .hover(|s| s.bg(theme.surface_hover))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                            this.service_menu_pos = None;
                            this.open_service_menu =
                                if this.open_service_menu.as_deref() == Some(menu_key) {
                                    None
                                } else {
                                    Some(menu_key.to_owned())
                                };
                            cx.notify();
                        }))
                        .child(crate::components::icons::icon(
                            Icon::Ellipsis,
                            14.,
                            theme.muted,
                        ));
                    let mut more_wrap = div().relative().flex_none().child(trigger);
                    if is_open {
                        let mut menu_panel = div()
                            .w(px(210.))
                            .p(px(4.))
                            .bg(theme.surface.opacity(1.0))
                            .border_1()
                            .border_color(theme.border_strong)
                            .rounded(theme.r(8.))
                            .shadow_lg()
                            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                cx.stop_propagation();
                            })
                            .flex()
                            .flex_col()
                            .gap(px(2.));
                        if let Some(pid) = proc_info.as_ref().map(|p| p.pid) {
                            menu_panel = menu_panel.child(dropdown_menu::menu_item(
                                ("mgr-core-copy-pid", c_idx),
                                t(lang, "services_mgr.copy_pid").replace("{}", &pid.to_string()),
                                theme.text,
                                &theme,
                                cx.listener(move |this, _: &ClickEvent, _w, cx| {
                                    this.open_service_menu = None;
                                    this.service_menu_pos = None;
                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                        pid.to_string(),
                                    ));
                                    this.push_toast(
                                        super::super::ToastKind::Info,
                                        t(lang, "services_mgr.pid_copied")
                                            .replace("{}", &pid.to_string()),
                                    );
                                    cx.notify();
                                }),
                            ));
                        }
                        menu_panel =
                            menu_panel.child(dropdown_menu::menu_item(
                                ("mgr-core-log", c_idx),
                                t(lang, "services_mgr.tail_log").replace("{}", display_name),
                                theme.text,
                                &theme,
                                cx.listener(move |this, _: &ClickEvent, _w, cx| {
                                    this.open_service_menu = None;
                                    this.service_menu_pos = None;
                                    let log = crate::services::local_stack::find_app_root()
                                        .map(|root| root.join("logs").join(log_file))
                                        .unwrap_or_else(|| {
                                            std::path::PathBuf::from("logs").join(log_file)
                                        });
                                    if let Err(err) =
                                        crate::services::local_stack::open_log_tail_window(
                                            &log,
                                            log_title,
                                            this.settings.powershell_mode,
                                        )
                                    {
                                        this.push_toast(super::super::ToastKind::Danger, err);
                                        cx.notify();
                                    }
                                }),
                            ));
                        more_wrap = more_wrap.child(
                            deferred(dropdown_menu::anchored_at(menu_pos).child(menu_panel))
                                .with_priority(800),
                        );
                    }
                    core_list = core_list.child(
                        div()
                            .id(("mgr-core-row", c_idx))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(10.))
                            .px(px(10.))
                            .py(px(8.))
                            .rounded(theme.r(8.))
                            .border_1()
                            .border_color(theme.border)
                            .bg(theme.surface)
                            .on_mouse_down(
                                MouseButton::Right,
                                cx.listener(move |this, event: &MouseDownEvent, _w, cx| {
                                    this.open_service_menu = Some(menu_key.to_owned());
                                    this.service_menu_pos = Some(event.position);
                                    cx.stop_propagation();
                                    cx.notify();
                                }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .flex_1()
                                    .min_w(px(0.))
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(px(12.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme.text)
                                            .child(display_name),
                                    )
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(px(10.))
                                            .text_color(theme.muted)
                                            .child(metrics),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_none()
                                    .items_center()
                                    .gap(px(6.))
                                    .child(widgets::badge(
                                        badge_label,
                                        badge_color,
                                        theme.surface_hover,
                                        &theme,
                                    ))
                                    .child(more_wrap),
                            ),
                    );
                }

                let api_connected =
                    matches!(self.connection, super::super::ConnectionState::Connected);
                let running_core = ["tm-trading-management-api", "tm-trading-agent"]
                    .iter()
                    .filter(|exe| find_proc(exe).is_some())
                    .count();
                let core_panel = panel(
                    &theme,
                    t(lang, "services_mgr.core_section"),
                    Some(format!("{running_core}/2")),
                    None,
                    core_list,
                );

                // Always show all known workers merged with live API snapshots and local
                // OS process metrics (PID / RAM / CPU).
                let mut svc_defs: Vec<String> = crate::services::local_stack::KNOWN_WORKERS
                    .iter()
                    .map(|s| (*s).to_owned())
                    .collect();
                for svc in &self.services {
                    if !svc_defs.iter().any(|d| d == &svc.service_definition_id) {
                        svc_defs.push(svc.service_definition_id.clone());
                    }
                }
                let mut svc_list = div().flex().flex_col().gap(px(6.)).w_full();
                for (idx, def_id) in svc_defs.iter().enumerate() {
                    let api_svc = self
                        .services
                        .iter()
                        .find(|s| &s.service_definition_id == def_id)
                        .cloned();
                    let proc_info = find_proc(&format!("tm-trading-{def_id}"));
                    let menu_key = api_svc
                        .as_ref()
                        .map(|s| s.service_instance_id.clone())
                        .unwrap_or_else(|| format!("worker:{def_id}"));
                    let is_open = self.open_service_menu.as_deref() == Some(menu_key.as_str());
                    let menu_pos = if is_open { self.service_menu_pos } else { None };
                    let key_for_right = menu_key.clone();
                    let key_for_btn = menu_key.clone();

                    let (badge_text, badge_col, state_line) = match (&api_svc, &proc_info) {
                        (Some(svc), Some(p)) if api_connected => (
                            readiness_label(svc.readiness, lang).to_owned(),
                            readiness_color(&theme, svc.readiness),
                            format!(
                                "{} · PID {} · RAM {:.1} MB · CPU {:.1}s",
                                observed_state_label(svc.observed_state.as_str(), lang),
                                p.pid,
                                p.memory_mb,
                                p.cpu_secs
                            ),
                        ),
                        (Some(svc), None) if api_connected => (
                            readiness_label(svc.readiness, lang).to_owned(),
                            readiness_color(&theme, svc.readiness),
                            observed_state_label(svc.observed_state.as_str(), lang),
                        ),
                        (_, Some(p)) => (
                            t(lang, "state.running").to_owned(),
                            theme.success,
                            format!(
                                "PID {} · RAM {:.1} MB · CPU {:.1}s",
                                p.pid, p.memory_mb, p.cpu_secs
                            ),
                        ),
                        (_, None) => (
                            t(lang, "state.stopped").to_owned(),
                            theme.muted,
                            t(lang, "state.stopped").to_owned(),
                        ),
                    };
                    let is_retry_blocked = api_svc.as_ref().is_some_and(|s| s.retry_blocked);

                    let trigger = div()
                        .id(("mgr-svc-more", idx))
                        .role(Role::Button)
                        .aria_label("Service actions")
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(28.))
                        .rounded(theme.r(6.))
                        .cursor_pointer()
                        .hover(|s| s.bg(theme.surface_hover))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                            this.service_menu_pos = None;
                            this.open_service_menu = if this.open_service_menu.as_deref()
                                == Some(key_for_btn.as_str())
                            {
                                None
                            } else {
                                Some(key_for_btn.clone())
                            };
                            cx.notify();
                        }))
                        .child(crate::components::icons::icon(
                            Icon::Ellipsis,
                            14.,
                            theme.muted,
                        ));

                    let mut more_wrap = div().relative().flex_none().child(trigger);
                    if is_open {
                        let mut menu_panel = div()
                            .w(px(210.))
                            .p(px(4.))
                            .bg(theme.surface.opacity(1.0))
                            .border_1()
                            .border_color(theme.border_strong)
                            .rounded(theme.r(8.))
                            .shadow_lg()
                            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                cx.stop_propagation();
                            })
                            .flex()
                            .flex_col()
                            .gap(px(2.));
                        if let Some(svc) = &api_svc {
                            let mk_item =
                                |suffix: &'static str,
                                 label_key: &'static str,
                                 color,
                                 action: OperationActionDto| {
                                    let iid = svc.service_instance_id.clone();
                                    let did = svc.service_definition_id.clone();
                                    dropdown_menu::menu_item(
                                        (suffix, idx),
                                        t(lang, label_key),
                                        color,
                                        &theme,
                                        cx.listener(move |this, _: &ClickEvent, _w, cx| {
                                            this.open_service_menu = None;
                                            this.service_menu_pos = None;
                                            this.open_service_dialog(
                                                iid.clone(),
                                                did.clone(),
                                                action,
                                                cx,
                                            );
                                        }),
                                    )
                                };
                            menu_panel = menu_panel
                                .child(mk_item(
                                    "mgr-start",
                                    "service.start",
                                    theme.success,
                                    OperationActionDto::Start,
                                ))
                                .child(mk_item(
                                    "mgr-restart",
                                    "service.restart",
                                    theme.warning,
                                    OperationActionDto::Restart,
                                ))
                                .child(mk_item(
                                    "mgr-stop",
                                    "service.stop",
                                    theme.danger,
                                    OperationActionDto::Stop,
                                ));
                            if svc.retry_blocked {
                                menu_panel = menu_panel.child(mk_item(
                                    "mgr-clear",
                                    "service.clear_retry",
                                    theme.accent,
                                    OperationActionDto::ClearRetryBlock,
                                ));
                            }
                        } else if is_loopback {
                            menu_panel = menu_panel
                                .child(dropdown_menu::menu_item(
                                    ("mgr-offline-start", idx),
                                    t(lang, "settings.start_all"),
                                    theme.success,
                                    &theme,
                                    cx.listener(|this, _: &ClickEvent, _w, cx| {
                                        this.open_service_menu = None;
                                        this.service_menu_pos = None;
                                        this.start_local_stack(cx);
                                    }),
                                ))
                                .child(dropdown_menu::menu_item(
                                    ("mgr-offline-stop", idx),
                                    t(lang, "settings.stop_all"),
                                    theme.danger,
                                    &theme,
                                    cx.listener(|this, _: &ClickEvent, _w, cx| {
                                        this.open_service_menu = None;
                                        this.service_menu_pos = None;
                                        this.request_stop_local_stack(cx);
                                    }),
                                ));
                        }
                        more_wrap = more_wrap.child(
                            deferred(dropdown_menu::anchored_at(menu_pos).child(menu_panel))
                                .with_priority(800),
                        );
                    }

                    svc_list = svc_list.child(
                        div()
                            .id(("mgr-svc-row", idx))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(10.))
                            .px(px(10.))
                            .py(px(8.))
                            .rounded(theme.r(8.))
                            .border_1()
                            .border_color(theme.border)
                            .bg(theme.surface)
                            .on_mouse_down(
                                MouseButton::Right,
                                cx.listener(move |this, event: &MouseDownEvent, _w, cx| {
                                    this.open_service_menu = Some(key_for_right.clone());
                                    this.service_menu_pos = Some(event.position);
                                    cx.stop_propagation();
                                    cx.notify();
                                }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .flex_1()
                                    .min_w(px(0.))
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(px(12.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme.text)
                                            .child(short_service_name(def_id)),
                                    )
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(px(10.))
                                            .text_color(theme.muted)
                                            .child(state_line),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_none()
                                    .items_center()
                                    .gap(px(6.))
                                    .when(is_retry_blocked, |row| {
                                        row.child(widgets::badge(
                                            t(lang, "services_mgr.retry_blocked"),
                                            theme.warning,
                                            theme.surface_hover,
                                            &theme,
                                        ))
                                    })
                                    .child(widgets::badge(
                                        badge_text,
                                        badge_col,
                                        theme.surface_hover,
                                        &theme,
                                    ))
                                    .child(more_wrap),
                            ),
                    );
                }

                let running_workers = svc_defs
                    .iter()
                    .filter(|def_id| {
                        find_proc(&format!("tm-trading-{def_id}")).is_some()
                            || (api_connected
                                && self.services.iter().any(|s| {
                                    &s.service_definition_id == *def_id
                                        && s.observed_state.as_str() == "RUNNING"
                                }))
                    })
                    .count();
                let services_panel = panel(
                    &theme,
                    t(lang, "services_mgr.services_section"),
                    Some(format!("{running_workers}/{}", svc_defs.len())),
                    None,
                    svc_list,
                );

                div()
                    .flex()
                    .flex_col()
                    .gap(px(14.))
                    .w_full()
                    .child(api_panel)
                    .child(core_panel)
                    .child(services_panel)
                    .into_any_element()
                    .into_any_element()
            }
            SlideoverKind::Research(_) => {
                if let Some(error) = &self.research_detail_error {
                    return alert::banner(
                        alert::AlertKind::Danger,
                        Some(t(lang, "common.error").into()),
                        t(lang, "error.failed").replace("{}", error),
                        &theme,
                    )
                    .into_any_element();
                }
                let Some(event) = self.research_detail.as_ref() else {
                    return div()
                        .text_size(px(12.))
                        .text_color(theme.muted)
                        .child(t(lang, "common.loading"))
                        .into_any_element();
                };
                let mut content = div().flex().flex_col().gap(px(8.)).w_full();
                content = content
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .text_size(px(15.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.text)
                                    .child(format!("{} · {}", event.symbol, event.event_type)),
                            )
                            .child(widgets::badge(
                                direction_label(event.direction, lang),
                                match event.direction {
                                    1 => theme.success,
                                    -1 => theme.danger,
                                    _ => theme.muted,
                                },
                                theme.surface_hover,
                                &theme,
                            )),
                    )
                    .child(kv_row(
                        &theme,
                        t(lang, "signals.timeframe"),
                        event.timeframe.clone(),
                    ))
                    .child(kv_row(
                        &theme,
                        t(lang, "signals.score"),
                        format!("{:.4}", event.score),
                    ))
                    .child(kv_row(
                        &theme,
                        t(lang, "signals.quality"),
                        quality_label(event.quality_state, lang),
                    ))
                    .child(kv_row(
                        &theme,
                        t(lang, "signals.freshness"),
                        freshness_label(event.freshness, lang),
                    ))
                    .child(kv_row(
                        &theme,
                        t(lang, "signals.method"),
                        format!("{} v{}", event.method, event.method_version),
                    ))
                    .child(kv_row(
                        &theme,
                        t(lang, "signals.observed"),
                        format_datetime(&event.observed_at),
                    ))
                    .child(kv_row(
                        &theme,
                        t(lang, "signals.detected"),
                        format_datetime(&event.detected_at),
                    ))
                    .child(kv_row(
                        &theme,
                        t(lang, "signals.source"),
                        format!("{} / {}", event.source_id, event.provider_method),
                    ))
                    .child(kv_row(
                        &theme,
                        t(lang, "signals.producer"),
                        format!("{} · {}", event.producer_version, event.schema_version),
                    ))
                    .child(kv_row(
                        &theme,
                        t(lang, "signals.input_snapshot"),
                        event.input_snapshot_id.clone(),
                    ));
                if !event.context.is_empty() {
                    let mut context_text = Vec::new();
                    for (key, value) in &event.context {
                        context_text.push(format!("{key}={value}"));
                    }
                    content = content.child(kv_row(
                        &theme,
                        t(lang, "signals.context"),
                        context_text.join(" · "),
                    ));
                }
                if !event.evidence.is_empty() {
                    let mut evidence_text = Vec::new();
                    for (key, value) in &event.evidence {
                        evidence_text.push(format!("{key}={value:.4}"));
                    }
                    content = content.child(kv_row(
                        &theme,
                        t(lang, "signals.evidence"),
                        evidence_text.join(" · "),
                    ));
                }
                if !event.quality_reasons.is_empty() {
                    content = content.child(kv_row(
                        &theme,
                        t(lang, "signals.quality_reasons"),
                        event.quality_reasons.join(" · "),
                    ));
                }
                let event_id = event.id.clone();
                content = content.child(
                    div().pt(px(4.)).child(
                        widgets::button(
                            "research-request-briefing",
                            t(lang, "signals.request_briefing"),
                            &theme,
                        )
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, _w, cx| {
                                this.send(WorkerCommand::RequestBriefing {
                                    research_event_id: event_id.clone(),
                                });
                                cx.notify();
                            },
                        )),
                    ),
                );
                content.into_any_element()
            }
            SlideoverKind::News(_) => {
                if let Some(error) = &self.news_detail_error {
                    return alert::banner(
                        alert::AlertKind::Danger,
                        Some(t(lang, "common.error").into()),
                        t(lang, "error.failed").replace("{}", error),
                        &theme,
                    )
                    .into_any_element();
                }
                let Some(item) = self.news_detail.as_ref() else {
                    return div()
                        .text_size(px(12.))
                        .text_color(theme.muted)
                        .child(t(lang, "common.loading"))
                        .into_any_element();
                };
                let mut content = div().flex().flex_col().gap(px(8.)).w_full();
                content = content
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.text)
                            .child(item.title.clone()),
                    )
                    .child(kv_row(
                        &theme,
                        t(lang, "news.source"),
                        item.source_id.clone(),
                    ))
                    .child(kv_row(
                        &theme,
                        t(lang, "news.market_group"),
                        item.market_group.clone(),
                    ))
                    .child(kv_row(
                        &theme,
                        t(lang, "news.level"),
                        news_level_label(item.level, lang),
                    ))
                    .child(kv_row(
                        &theme,
                        t(lang, "news.direction"),
                        news_direction_label(item.direction, lang),
                    ))
                    .child(kv_row(
                        &theme,
                        t(lang, "news.score"),
                        format!("{:.4}", item.score),
                    ))
                    .child(kv_row(
                        &theme,
                        t(lang, "news.published"),
                        item.published_at
                            .as_ref()
                            .map_or_else(|| "—".to_owned(), format_datetime),
                    ))
                    .child(kv_row(
                        &theme,
                        t(lang, "news.freshness"),
                        freshness_label_news(item.freshness, lang),
                    ))
                    .child(kv_row(
                        &theme,
                        t(lang, "news.tags"),
                        if item.tags.is_empty() {
                            "—".to_owned()
                        } else {
                            item.tags.join(", ")
                        },
                    ))
                    .child(kv_row(&theme, t(lang, "news.open_link"), item.url.clone()))
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme.muted)
                            .child(format!("{}:", t(lang, "news.excerpt"))),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .line_height(px(18.))
                            .text_color(theme.text)
                            .child(item.excerpt.clone()),
                    );
                content.into_any_element()
            }
            SlideoverKind::Briefing(_) => {
                if let Some(error) = &self.briefing_detail_error {
                    return alert::banner(
                        alert::AlertKind::Danger,
                        Some(t(lang, "common.error").into()),
                        t(lang, "error.failed").replace("{}", error),
                        &theme,
                    )
                    .into_any_element();
                }
                let Some(briefing) = self.briefing_detail.as_ref() else {
                    return div()
                        .text_size(px(12.))
                        .text_color(theme.muted)
                        .child(t(lang, "common.loading"))
                        .into_any_element();
                };
                let mut content = div().flex().flex_col().gap(px(8.)).w_full();
                content = content
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.text)
                            .child(briefing_task_label(briefing.task, lang)),
                    )
                    .child(kv_row(
                        &theme,
                        t(lang, "briefings.provider"),
                        briefing.provider_id.clone(),
                    ))
                    .child(kv_row(
                        &theme,
                        t(lang, "briefings.model"),
                        briefing.model_id.clone(),
                    ))
                    .child(kv_row(
                        &theme,
                        t(lang, "briefings.generated"),
                        format_datetime(&briefing.generated_at),
                    ));
                for (title_key, items) in [
                    ("briefings.facts", &briefing.facts),
                    ("briefings.interpretations", &briefing.interpretations),
                    ("briefings.uncertainties", &briefing.uncertainties),
                    ("briefings.missing_inputs", &briefing.missing_inputs),
                    ("briefings.stale_inputs", &briefing.stale_inputs),
                ] {
                    let lines = if items.is_empty() {
                        "—".to_owned()
                    } else {
                        items.join("\n")
                    };
                    content = content
                        .child(
                            div()
                                .text_size(px(11.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.muted)
                                .child(t(lang, title_key)),
                        )
                        .child(
                            div()
                                .text_size(px(12.))
                                .line_height(px(18.))
                                .text_color(theme.text)
                                .child(lines),
                        );
                }
                if !briefing.references.is_empty() {
                    let refs = briefing
                        .references
                        .iter()
                        .map(|reference| format!("{:?}: {}", reference.kind, reference.value))
                        .collect::<Vec<_>>()
                        .join("\n");
                    content = content
                        .child(
                            div()
                                .text_size(px(11.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.muted)
                                .child(t(lang, "briefings.references")),
                        )
                        .child(
                            div()
                                .text_size(px(12.))
                                .line_height(px(18.))
                                .text_color(theme.text)
                                .child(refs),
                        );
                }
                content.into_any_element()
            }
        }
    }
}
