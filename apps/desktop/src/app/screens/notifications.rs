use gpui::{AnyElement, ClickEvent, Context, div, prelude::*, px};

use super::super::helpers::*;
use super::super::{AppView, DialogKind};
use crate::components::theme::Theme;
use crate::components::{alert, widgets};
use crate::i18n::t;

impl AppView {
    pub(in crate::app) fn notifications_screen(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *theme;
        let lang = self.settings.language;
        let mut body = div().flex().flex_col().gap(px(16.)).w_full();
        body = body.child(self.page_title(&theme));
        for error in [
            self.outbox_error.as_ref(),
            self.notification_logs_error.as_ref(),
            self.notification_summary_error.as_ref(),
        ]
        .into_iter()
        .flatten()
        {
            body = body.child(alert::banner(
                alert::AlertKind::Danger,
                Some(t(lang, "common.error").into()),
                t(lang, "error.failed").replace("{}", error),
                &theme,
            ));
        }
        let summary_text = self.notification_summary.as_ref().map_or_else(
            || {
                if self.notification_summary_error.is_some() {
                    t(lang, "common.empty").to_owned()
                } else {
                    t(lang, "common.loading").to_owned()
                }
            },
            |summary| {
                t(lang, "notifications.summary")
                    .replacen("{}", &summary.queued.to_string(), 1)
                    .replacen("{}", &summary.sent.to_string(), 1)
                    .replacen("{}", &summary.accepted.to_string(), 1)
                    .replacen("{}", &summary.failed.to_string(), 1)
                    .replacen("{}", &summary.dead.to_string(), 1)
            },
        );
        let chat = self.notification_chat_input.clone();
        let message = self.notification_message_input.clone();
        let test_form = div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .w_full()
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme.muted)
                    .child(summary_text),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(px(10.))
                    .items_end()
                    .child(labeled_input(
                        &theme,
                        t(lang, "notifications.chat_id"),
                        self.notification_chat_input.clone(),
                    ))
                    .child(labeled_input(
                        &theme,
                        t(lang, "notifications.message"),
                        self.notification_message_input.clone(),
                    ))
                    .child(
                        widgets::button(
                            "notif-test-send",
                            t(lang, "notifications.send_test"),
                            &theme,
                        )
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, _w, cx| {
                                let chat_value = chat.read(cx).content().trim().to_owned();
                                let message_value = message.read(cx).content().trim().to_owned();
                                this.open_dialog(
                                    DialogKind::TestNotification {
                                        chat_id: (!chat_value.is_empty()).then_some(chat_value),
                                        message: (!message_value.is_empty())
                                            .then_some(message_value),
                                    },
                                    "dialog.test_notification_title",
                                    "dialog.test_notification_body",
                                    None,
                                    "notifications.send_test",
                                    false,
                                    cx,
                                );
                            },
                        )),
                    ),
            );
        if let Some(response) = &self.test_notification_response {
            body = body.child(alert::banner(
                alert::AlertKind::Success,
                Some(t(lang, "notifications.test_ok").into()),
                format!(
                    "ok={} accepted={} message_id={}",
                    response.ok,
                    response.accepted,
                    response
                        .message_id
                        .clone()
                        .unwrap_or_else(|| "—".to_owned())
                ),
                &theme,
            ));
        }
        if let Some(error) = &self.test_notification_error {
            body = body.child(alert::banner(
                alert::AlertKind::Danger,
                Some(t(lang, "common.error").into()),
                t(lang, "notifications.test_failed").replace("{}", error),
                &theme,
            ));
        }
        body = body.child(panel(
            &theme,
            t(lang, "notifications.test_title"),
            None,
            None,
            test_form,
        ));

        let outbox_body = match &self.outbox {
            None => div()
                .text_size(px(12.))
                .text_color(theme.muted)
                .child(t(lang, "common.loading"))
                .into_any_element(),
            Some(items) if items.is_empty() => div()
                .text_size(px(12.))
                .text_color(theme.muted)
                .child(t(lang, "common.empty"))
                .into_any_element(),
            Some(items) => {
                let mut rows = vec![table_row(
                    &theme,
                    true,
                    vec![
                        text_cell(t(lang, "notifications.kind"), 120., false, &theme),
                        text_cell(t(lang, "notifications.channel"), 100., false, &theme),
                        text_cell(t(lang, "notifications.priority"), 90., false, &theme),
                        text_cell(t(lang, "notifications.state"), 90., false, &theme),
                        text_cell(t(lang, "notifications.attempts"), 70., true, &theme),
                        text_cell(t(lang, "notifications.at"), 90., false, &theme),
                    ],
                )];
                for item in items.iter().take(20) {
                    rows.push(table_row(
                        &theme,
                        false,
                        vec![
                            text_cell(item.kind.clone(), 120., false, &theme),
                            text_cell(
                                notification_channel_label(item.channel, lang),
                                100.,
                                false,
                                &theme,
                            ),
                            text_cell(
                                notification_priority_label(item.priority, lang),
                                90.,
                                false,
                                &theme,
                            ),
                            text_cell(
                                notification_state_label(item.state, lang),
                                90.,
                                false,
                                &theme,
                            ),
                            text_cell(item.attempts.to_string(), 70., true, &theme),
                            text_cell(format_time(&item.at), 90., false, &theme),
                        ],
                    ));
                }
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .children(rows)
                    .into_any_element()
            }
        };
        body = body.child(panel(
            &theme,
            t(lang, "notifications.outbox"),
            None,
            None,
            outbox_body,
        ));

        let logs_body = match &self.notification_logs {
            None => div()
                .text_size(px(12.))
                .text_color(theme.muted)
                .child(t(lang, "common.loading"))
                .into_any_element(),
            Some(logs) if logs.is_empty() => div()
                .text_size(px(12.))
                .text_color(theme.muted)
                .child(t(lang, "common.empty"))
                .into_any_element(),
            Some(logs) => {
                let mut rows = vec![table_row(
                    &theme,
                    true,
                    vec![
                        text_cell(t(lang, "notifications.kind"), 120., false, &theme),
                        text_cell(t(lang, "notifications.title_col"), 220., false, &theme),
                        text_cell(t(lang, "notifications.delivered"), 140., false, &theme),
                        text_cell(t(lang, "notifications.sent_at"), 90., false, &theme),
                    ],
                )];
                for log in logs.iter().take(20) {
                    rows.push(table_row(
                        &theme,
                        false,
                        vec![
                            text_cell(log.kind.clone(), 120., false, &theme),
                            text_cell(
                                log.title.clone().unwrap_or_else(|| "—".to_owned()),
                                220.,
                                false,
                                &theme,
                            ),
                            text_cell(
                                log.delivered
                                    .iter()
                                    .map(|channel| notification_channel_label(*channel, lang))
                                    .collect::<Vec<_>>()
                                    .join(", "),
                                140.,
                                false,
                                &theme,
                            ),
                            text_cell(format_time(&log.sent_at), 90., false, &theme),
                        ],
                    ));
                }
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .children(rows)
                    .into_any_element()
            }
        };
        body = body.child(panel(
            &theme,
            t(lang, "notifications.logs"),
            None,
            None,
            logs_body,
        ));
        body.into_any_element()
    }
}
