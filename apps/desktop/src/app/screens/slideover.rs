use gpui::{
    AnyElement, ClickEvent, Context, FontWeight, MouseButton, MouseDownEvent, Role, deferred, div,
    prelude::*, px,
};

use super::super::helpers::*;
use super::super::worker::WorkerCommand;
use super::super::{AppView, SlideoverKind};
use crate::components::icons::Icon;
use crate::components::theme::Theme;
use crate::components::{alert, dropdown_menu, empty_state, widgets};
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

                let mut api_actions = div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(8.))
                    .flex_wrap();
                if is_loopback {
                    api_actions = api_actions
                        .child(
                            widgets::button("mgr-start-all", t(lang, "settings.start_all"), &theme)
                                .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                                    this.start_local_stack(cx);
                                })),
                        )
                        .child(
                            widgets::danger_button(
                                "mgr-stop-all",
                                t(lang, "settings.stop_all"),
                                &theme,
                            )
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
                        .flex_col()
                        .gap(px(10.))
                        .w_full()
                        .child(setting_row(
                            &theme,
                            api_url,
                            widgets::badge(conn_label, conn_color, theme.surface_hover, &theme)
                                .into_any_element(),
                        ))
                        .child(api_actions),
                );

                let mut svc_list = div().flex().flex_col().gap(px(6.)).w_full();
                if self.services.is_empty() {
                    svc_list = svc_list.child(empty_state::view(
                        Icon::Blocks,
                        t(lang, "empty.services"),
                        t(lang, "empty.services_hint"),
                        None,
                        &theme,
                    ));
                } else {
                    for (idx, svc) in self.services.clone().into_iter().enumerate() {
                        let instance_id = svc.service_instance_id.clone();
                        let def_id = svc.service_definition_id.clone();
                        let is_open =
                            self.open_service_menu.as_deref() == Some(instance_id.as_str());
                        let menu_pos = if is_open { self.service_menu_pos } else { None };
                        let id_for_right = instance_id.clone();
                        let id_for_btn = instance_id.clone();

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
                                    == Some(id_for_btn.as_str())
                                {
                                    None
                                } else {
                                    Some(id_for_btn.clone())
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
                            let mk_item =
                                |suffix: &'static str,
                                 label_key: &'static str,
                                 color,
                                 action: OperationActionDto| {
                                    let iid = instance_id.clone();
                                    let did = def_id.clone();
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
                            let mut menu_panel = div()
                                .w(px(190.))
                                .p(px(4.))
                                .bg(theme.surface)
                                .border_1()
                                .border_color(theme.border_strong)
                                .rounded(theme.r(8.))
                                .when(theme.shadows_enabled, |s| s.shadow_lg())
                                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                    cx.stop_propagation();
                                })
                                .flex()
                                .flex_col()
                                .gap(px(2.))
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
                                        this.open_service_menu = Some(id_for_right.clone());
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
                                                .child(short_service_name(
                                                    &svc.service_definition_id,
                                                )),
                                        )
                                        .child(
                                            div()
                                                .truncate()
                                                .text_size(px(10.))
                                                .text_color(theme.muted)
                                                .child(format!(
                                                    "{} · {}",
                                                    observed_state_label(
                                                        svc.observed_state.as_str(),
                                                        lang
                                                    ),
                                                    readiness_label(svc.readiness, lang)
                                                )),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_none()
                                        .items_center()
                                        .gap(px(6.))
                                        .child(widgets::badge(
                                            readiness_label(svc.readiness, lang),
                                            readiness_color(&theme, svc.readiness),
                                            theme.surface_hover,
                                            &theme,
                                        ))
                                        .child(more_wrap),
                                ),
                        );
                    }
                }

                let services_panel = panel(
                    &theme,
                    t(lang, "services_mgr.services_section"),
                    Some(format!("{}", self.services.len())),
                    None,
                    svc_list,
                );

                div()
                    .flex()
                    .flex_col()
                    .gap(px(14.))
                    .w_full()
                    .child(api_panel)
                    .child(services_panel)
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
