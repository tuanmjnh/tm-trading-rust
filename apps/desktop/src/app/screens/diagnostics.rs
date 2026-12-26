use gpui::{AnyElement, ClickEvent, Context, FontWeight, div, prelude::*, px};

use super::super::helpers::*;
use super::super::{AppView, DialogKind, ToastKind};
use crate::components::theme::Theme;
use crate::components::{alert, widgets};
use crate::i18n::t;

impl AppView {
    pub(in crate::app) fn diagnostics_screen(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *theme;
        let lang = self.settings.language;
        let mut body = div().flex().flex_col().gap(px(16.)).w_full();
        body = body.child(self.page_title(&theme));
        if let Some(error) = &self.diagnostics_error {
            body = body.child(alert::banner(
                alert::AlertKind::Danger,
                Some(t(lang, "common.error").into()),
                t(lang, "error.failed").replace("{}", error),
                &theme,
            ));
        }
        if let Some(error) = &self.bundle_error {
            body = body.child(alert::banner(
                alert::AlertKind::Danger,
                Some(t(lang, "common.error").into()),
                error.clone(),
                &theme,
            ));
        }
        let diag_body = match &self.diagnostics {
            None => div()
                .text_size(px(12.))
                .text_color(theme.muted)
                .child(if self.diagnostics_error.is_some() {
                    t(lang, "common.empty")
                } else {
                    t(lang, "common.loading")
                })
                .into_any_element(),
            Some(diag) => {
                let mut content = div().flex().flex_col().gap(px(10.)).w_full();
                content = content.child(kv_row(
                    &theme,
                    t(lang, "diagnostics.version"),
                    format!(
                        "{} · {} · {}",
                        diag.version.api_version,
                        diag.version.contract_version,
                        diag.version.service_version
                    ),
                ));
                content = content.child(kv_row(
                    &theme,
                    t(lang, "diagnostics.os"),
                    format!("{} · {}", diag.os, diag.arch),
                ));
                content = content.child(kv_row(
                    &theme,
                    t(lang, "diagnostics.uptime"),
                    t(lang, "diagnostics.seconds").replacen(
                        "{}",
                        &diag.uptime_seconds.to_string(),
                        1,
                    ),
                ));
                content = content.child(kv_row(
                    &theme,
                    t(lang, "diagnostics.storage"),
                    t(lang, "diagnostics.storage_detail")
                        .replacen("{}", &diag.storage.storage_kind, 1)
                        .replacen(
                            "{}",
                            if diag.storage.connected {
                                t(lang, "common.yes")
                            } else {
                                t(lang, "common.no")
                            },
                            1,
                        )
                        .replacen(
                            "{}",
                            diag.storage.database_name.as_deref().unwrap_or("—"),
                            1,
                        ),
                ));
                content = content.child(kv_row(
                    &theme,
                    t(lang, "diagnostics.notifications"),
                    format!(
                        "{} · {}",
                        t(lang, "diagnostics.telegram").replace(
                            "{}",
                            if diag.notifications.telegram_configured {
                                t(lang, "common.yes")
                            } else {
                                t(lang, "common.no")
                            }
                        ),
                        t(lang, "diagnostics.outbox")
                            .replacen("{}", &diag.notifications.outbox_queued.to_string(), 1)
                            .replacen("{}", &diag.notifications.outbox_dead.to_string(), 1)
                    ),
                ));
                let mut worker_rows = vec![table_row(
                    &theme,
                    true,
                    vec![
                        text_cell(t(lang, "diagnostics.worker"), 200., false, &theme),
                        text_cell(t(lang, "diagnostics.state"), 100., false, &theme),
                        text_cell(t(lang, "diagnostics.readiness"), 110., false, &theme),
                        text_cell(t(lang, "diagnostics.alive"), 90., false, &theme),
                        text_cell(t(lang, "diagnostics.restarts"), 70., true, &theme),
                    ],
                )];
                for worker in &diag.workers {
                    worker_rows.push(table_row(
                        &theme,
                        false,
                        vec![
                            text_cell(worker.service_instance_id.clone(), 200., false, &theme),
                            text_cell(
                                observed_state_label(&worker.observed_state, lang),
                                100.,
                                false,
                                &theme,
                            ),
                            text_cell(
                                readiness_string_label(&worker.readiness, lang),
                                110.,
                                false,
                                &theme,
                            ),
                            text_cell(
                                if worker.process_alive {
                                    t(lang, "common.yes")
                                } else {
                                    t(lang, "common.no")
                                },
                                90.,
                                false,
                                &theme,
                            ),
                            text_cell(worker.restart_count.to_string(), 70., true, &theme),
                        ],
                    ));
                }
                content = content.child(div().flex().flex_col().w_full().children(worker_rows));
                content.into_any_element()
            }
        };
        let generate = widgets::button(
            "diagnostics-generate",
            t(lang, "diagnostics.generate_bundle"),
            &theme,
        )
        .when(!self.bundle_generating, |btn| {
            btn.on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                this.open_dialog(
                    DialogKind::GenerateSupportBundle,
                    "diagnostics.bundle_confirm_title",
                    "diagnostics.bundle_confirm_body",
                    None,
                    "diagnostics.generate_bundle",
                    false,
                    cx,
                );
            }))
        });
        let mut bundle_content = div().flex().flex_col().gap(px(10.)).w_full().child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(generate)
                .when(self.bundle_generating, |row| {
                    row.child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme.muted)
                            .child(t(lang, "common.working")),
                    )
                }),
        );
        if let Some(bundle) = &self.support_bundle {
            bundle_content = bundle_content
                .child(
                    div()
                        .text_size(px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.text)
                        .child(
                            t(lang, "diagnostics.bundle_ready")
                                .replacen("{}", &bundle.bundle_id, 1)
                                .replacen("{}", &bundle.snapshot_count.to_string(), 1),
                        ),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(theme.muted)
                        .child(format!(
                            "{}: {}",
                            t(lang, "diagnostics.bundle_summary"),
                            bundle.redacted_summary
                        )),
                );
        }
        body = body.child(panel(
            &theme,
            t(lang, "diagnostics.title"),
            None,
            None,
            diag_body,
        ));
        body = body.child(panel(
            &theme,
            t(lang, "diagnostics.bundle"),
            None,
            None,
            bundle_content,
        ));
        let tools_row = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .flex_wrap()
            .child(
                widgets::secondary_button(
                    "diag-open-logs",
                    t(lang, "diagnostics.open_logs"),
                    &theme,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                    let target = crate::services::local_stack::find_app_root()
                        .map(|root| root.join("logs"))
                        .or_else(|| this.paths.as_ref().map(|p| p.logs.clone()));
                    if let Some(dir) = target
                        && let Err(err) = crate::services::local_stack::open_folder(&dir)
                    {
                        this.push_toast(ToastKind::Danger, err);
                        cx.notify();
                    }
                })),
            )
            .child(
                widgets::secondary_button(
                    "diag-open-data",
                    t(lang, "diagnostics.open_data"),
                    &theme,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                    let target = crate::services::local_stack::find_app_root()
                        .map(|root| root.join("data"))
                        .or_else(|| this.paths.as_ref().map(|p| p.data.clone()));
                    if let Some(dir) = target
                        && let Err(err) = crate::services::local_stack::open_folder(&dir)
                    {
                        this.push_toast(ToastKind::Danger, err);
                        cx.notify();
                    }
                })),
            )
            .child(
                widgets::secondary_button(
                    "diag-tail-api",
                    t(lang, "diagnostics.tail_api_log"),
                    &theme,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                    let log = crate::services::local_stack::find_app_root()
                        .map(|root| root.join("logs").join("api.log"))
                        .unwrap_or_else(|| std::path::PathBuf::from("logs/api.log"));
                    if let Err(err) = crate::services::local_stack::open_log_tail_window(
                        &log,
                        "TM Trading API Log",
                        this.settings.powershell_mode,
                    ) {
                        this.push_toast(ToastKind::Danger, err);
                        cx.notify();
                    }
                })),
            )
            .child(
                widgets::secondary_button(
                    "diag-tail-agent",
                    t(lang, "diagnostics.tail_agent_log"),
                    &theme,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                    let log = crate::services::local_stack::find_app_root()
                        .map(|root| root.join("logs").join("agent.log"))
                        .unwrap_or_else(|| std::path::PathBuf::from("logs/agent.log"));
                    if let Err(err) = crate::services::local_stack::open_log_tail_window(
                        &log,
                        "TM Trading Agent Log",
                        this.settings.powershell_mode,
                    ) {
                        this.push_toast(ToastKind::Danger, err);
                        cx.notify();
                    }
                })),
            );
        body = body.child(panel(
            &theme,
            t(lang, "diagnostics.tools"),
            None,
            None,
            tools_row,
        ));
        body.into_any_element()
    }
}
