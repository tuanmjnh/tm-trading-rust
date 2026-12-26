use gpui::{AnyElement, ClickEvent, Context, Role, div, prelude::*, px};

use super::super::AppView;
use super::super::helpers::*;
use crate::components::icons::Icon;
use crate::components::theme::Theme;
use crate::components::{alert, empty_state, widgets};
use crate::i18n::t;
use tm_trading_contracts::AiJobStatusDto;

impl AppView {
    pub(in crate::app) fn briefings_screen(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *theme;
        let lang = self.settings.language;
        let mut body = div().flex().flex_col().gap(px(16.)).w_full();
        body = body.child(self.page_title(&theme));
        if let Some(error) = &self.briefings_error {
            body = body.child(alert::banner(
                alert::AlertKind::Danger,
                Some(t(lang, "common.error").into()),
                t(lang, "error.failed").replace("{}", error),
                &theme,
            ));
        }
        if let Some(error) = &self.ai_jobs_error {
            body = body.child(alert::banner(
                alert::AlertKind::Warning,
                Some(t(lang, "common.error").into()),
                t(lang, "error.failed").replace("{}", error),
                &theme,
            ));
        }
        let briefings_body = match self.briefings.clone() {
            None => div()
                .text_size(px(12.))
                .text_color(theme.muted)
                .child(t(lang, "common.loading"))
                .into_any_element(),
            Some(list) if list.is_empty() => empty_state::view(
                Icon::Book,
                t(lang, "empty.briefings"),
                t(lang, "briefings.subtitle"),
                None,
                &theme,
            )
            .into_any_element(),
            Some(list) => {
                let mut rows: Vec<AnyElement> = vec![
                    table_row(
                        &theme,
                        true,
                        vec![
                            text_cell(t(lang, "briefings.task"), 160., false, &theme),
                            text_cell(t(lang, "briefings.provider"), 130., false, &theme),
                            text_cell(t(lang, "briefings.model"), 160., false, &theme),
                            text_cell(t(lang, "briefings.generated"), 110., false, &theme),
                        ],
                    )
                    .into_any_element(),
                ];
                for (index, briefing) in list.iter().take(25).enumerate() {
                    let id = briefing.id.clone();
                    let row = div()
                        .id(("briefing-row", index))
                        .role(Role::Button)
                        .cursor_pointer()
                        .rounded(theme.r(6.))
                        .hover(move |style| style.bg(theme.surface_hover))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                            this.open_briefing(id.clone(), cx);
                        }))
                        .child(table_row(
                            &theme,
                            false,
                            vec![
                                text_cell(
                                    briefing_task_label(briefing.task, lang),
                                    160.,
                                    false,
                                    &theme,
                                ),
                                text_cell(briefing.provider_id.clone(), 130., false, &theme),
                                text_cell(briefing.model_id.clone(), 160., false, &theme),
                                text_cell(format_time(&briefing.generated_at), 110., false, &theme),
                            ],
                        ));
                    rows.push(row.into_any_element());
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
            t(lang, "briefings.list_title"),
            None,
            None,
            briefings_body,
        ));
        let jobs_body = match self.ai_jobs.clone() {
            None => div()
                .text_size(px(12.))
                .text_color(theme.muted)
                .child(t(lang, "common.loading"))
                .into_any_element(),
            Some(jobs) if jobs.is_empty() => div()
                .text_size(px(12.))
                .text_color(theme.muted)
                .child(t(lang, "common.empty"))
                .into_any_element(),
            Some(jobs) => {
                let mut rows = vec![table_row(
                    &theme,
                    true,
                    vec![
                        text_cell(t(lang, "briefings.status"), 120., false, &theme),
                        text_cell(t(lang, "briefings.attempt"), 70., true, &theme),
                        text_cell(t(lang, "briefings.requested"), 110., false, &theme),
                        text_cell(t(lang, "briefings.model"), 160., false, &theme),
                    ],
                )];
                for job in jobs.iter().take(20) {
                    let status_color = match job.status {
                        AiJobStatusDto::Succeeded => theme.success,
                        AiJobStatusDto::Failed | AiJobStatusDto::Expired => theme.danger,
                        _ => theme.warning,
                    };
                    rows.push(table_row(
                        &theme,
                        false,
                        vec![
                            div()
                                .w(px(120.))
                                .flex_none()
                                .child(widgets::badge(
                                    ai_job_status_label(job.status, lang),
                                    status_color,
                                    theme.surface_hover,
                                    &theme,
                                ))
                                .into_any_element(),
                            text_cell(job.attempt.to_string(), 70., true, &theme),
                            text_cell(format_time(&job.requested_at), 110., false, &theme),
                            text_cell(
                                job.briefing_id.clone().unwrap_or_else(|| "—".to_owned()),
                                160.,
                                false,
                                &theme,
                            ),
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
            t(lang, "briefings.jobs_title"),
            None,
            None,
            jobs_body,
        ));
        body.into_any_element()
    }
}
