use gpui::{AnyElement, ClickEvent, Context, Role, div, prelude::*, px};

use super::super::AppView;
use super::super::helpers::*;
use crate::components::icons::Icon;
use crate::components::theme::Theme;
use crate::components::{alert, empty_state, widgets};
use crate::i18n::t;
use tm_trading_contracts::ResearchFreshnessDto;

impl AppView {
    pub(in crate::app) fn signals_screen(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *theme;
        let lang = self.settings.language;
        let mut body = div().flex().flex_col().gap(px(16.)).w_full();
        body = body.child(self.page_title(&theme));
        if let Some(error) = &self.research_error {
            body = body.child(alert::banner(
                alert::AlertKind::Danger,
                Some(t(lang, "common.error").into()),
                t(lang, "error.failed").replace("{}", error),
                &theme,
            ));
        }
        let list = self.research_events.clone();
        let total = list.as_ref().map_or(0, Vec::len);
        let fresh = list.as_ref().map_or(0, |events| {
            events
                .iter()
                .filter(|event| event.freshness == ResearchFreshnessDto::Fresh)
                .count()
        });
        let table = match list {
            None => div()
                .text_size(px(12.))
                .text_color(theme.muted)
                .child(t(lang, "common.loading"))
                .into_any_element(),
            Some(events) if events.is_empty() => empty_state::view(
                Icon::Rocket,
                t(lang, "empty.signals"),
                t(lang, "desc.signals"),
                None,
                &theme,
            )
            .into_any_element(),
            Some(events) => {
                let mut rows: Vec<AnyElement> = vec![
                    table_row(
                        &theme,
                        true,
                        vec![
                            text_cell(t(lang, "signals.symbol"), 90., false, &theme),
                            text_cell(t(lang, "signals.event"), 150., false, &theme),
                            text_cell(t(lang, "signals.timeframe"), 70., false, &theme),
                            text_cell(t(lang, "signals.direction"), 100., false, &theme),
                            text_cell(t(lang, "signals.score"), 65., true, &theme),
                            text_cell(t(lang, "signals.quality"), 85., false, &theme),
                            text_cell(t(lang, "signals.freshness"), 85., false, &theme),
                            text_cell(t(lang, "signals.detected"), 85., false, &theme),
                        ],
                    )
                    .into_any_element(),
                ];
                for (index, event) in events.iter().take(30).enumerate() {
                    let event_id = event.id.clone();
                    let direction = direction_label(event.direction, lang);
                    let direction_color = match event.direction {
                        1 => theme.success,
                        -1 => theme.danger,
                        _ => theme.muted,
                    };
                    let row = div()
                        .id(("signal-row", index))
                        .role(Role::Button)
                        .cursor_pointer()
                        .rounded(theme.r(6.))
                        .hover(move |style| style.bg(theme.surface_hover))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                            this.open_research(event_id.clone(), cx);
                        }))
                        .child(table_row(
                            &theme,
                            false,
                            vec![
                                text_cell(event.symbol.clone(), 90., false, &theme),
                                text_cell(event.event_type.clone(), 150., false, &theme),
                                text_cell(event.timeframe.clone(), 70., false, &theme),
                                div()
                                    .w(px(100.))
                                    .flex_none()
                                    .child(widgets::badge(
                                        direction,
                                        direction_color,
                                        theme.surface_hover,
                                        &theme,
                                    ))
                                    .into_any_element(),
                                text_cell(format!("{:.2}", event.score), 65., true, &theme),
                                text_cell(
                                    quality_label(event.quality_state, lang),
                                    85.,
                                    false,
                                    &theme,
                                ),
                                div()
                                    .w(px(85.))
                                    .flex_none()
                                    .child(widgets::badge(
                                        if event.freshness == ResearchFreshnessDto::Fresh {
                                            t(lang, "signals.fresh")
                                        } else {
                                            t(lang, "signals.stale")
                                        },
                                        if event.freshness == ResearchFreshnessDto::Fresh {
                                            theme.success
                                        } else {
                                            theme.warning
                                        },
                                        theme.surface_hover,
                                        &theme,
                                    ))
                                    .into_any_element(),
                                text_cell(format_time(&event.detected_at), 85., false, &theme),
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
            t(lang, "signals.title"),
            Some(
                t(lang, "signals.summary")
                    .replacen("{}", &total.to_string(), 1)
                    .replacen("{}", &fresh.to_string(), 1),
            ),
            None,
            table,
        ));
        body.into_any_element()
    }
}
