use gpui::{AnyElement, ClickEvent, Context, FontWeight, Role, div, prelude::*, px};

use super::super::AppView;
use super::super::helpers::*;
use super::super::worker::WorkerCommand;
use crate::components::icons::Icon;
use crate::components::theme::Theme;
use crate::components::{alert, empty_state, widgets};
use crate::i18n::t;
use tm_trading_contracts::ResearchFreshnessDto;

impl AppView {
    fn set_signals_filter(&mut self, timeframe: String, limit: u32, cx: &mut Context<Self>) {
        self.settings.signals_timeframe = timeframe.clone();
        self.settings.signals_limit = limit.clamp(1, 200);
        self.persist_settings();
        let _ = self.cmd_tx.send(WorkerCommand::SetSignalsFilter {
            timeframe,
            limit: self.settings.signals_limit,
        });
        cx.notify();
    }

    pub(in crate::app) fn signals_screen(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        const TIMEFRAMES: [&str; 9] = ["all", "1m", "5m", "15m", "30m", "1h", "4h", "1d", "1w"];
        const LIMITS: [u32; 4] = [25, 50, 100, 200];

        let theme = *theme;
        let lang = self.settings.language;
        let active_tf = if self.settings.signals_timeframe.trim().is_empty() {
            "15m".to_owned()
        } else {
            self.settings.signals_timeframe.trim().to_ascii_lowercase()
        };
        let active_limit = if self.settings.signals_limit == 0 {
            50
        } else {
            self.settings.signals_limit.clamp(1, 200)
        };

        let mut tf_picker = div().flex().flex_row().flex_wrap().gap(px(4.));
        for (index, tf) in TIMEFRAMES.into_iter().enumerate() {
            let is_active = active_tf == tf;
            let target = tf.to_owned();
            let label = if tf == "all" { "All" } else { tf };
            tf_picker = tf_picker.child(
                div()
                    .id(("signals-tf", index))
                    .role(Role::Button)
                    .flex_none()
                    .px(px(7.))
                    .py(px(3.))
                    .rounded(theme.r(5.))
                    .border_1()
                    .border_color(if is_active {
                        theme.accent
                    } else {
                        theme.border
                    })
                    .bg(if is_active {
                        theme.accent
                    } else {
                        theme.surface
                    })
                    .text_size(px(11.))
                    .font_weight(if is_active {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::NORMAL
                    })
                    .text_color(if is_active {
                        gpui::white()
                    } else {
                        theme.muted
                    })
                    .cursor_pointer()
                    .hover(move |style| {
                        if is_active {
                            style
                        } else {
                            style.bg(theme.surface_hover)
                        }
                    })
                    .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                        this.set_signals_filter(target.clone(), active_limit, cx);
                    }))
                    .child(label),
            );
        }

        let mut limit_picker = div().flex().flex_row().gap(px(4.));
        for (index, limit) in LIMITS.into_iter().enumerate() {
            let is_active = active_limit == limit;
            let tf_keep = active_tf.clone();
            limit_picker = limit_picker.child(
                div()
                    .id(("signals-limit", index))
                    .role(Role::Button)
                    .flex_none()
                    .px(px(6.))
                    .py(px(3.))
                    .rounded(theme.r(5.))
                    .border_1()
                    .border_color(if is_active {
                        theme.accent
                    } else {
                        theme.border
                    })
                    .bg(if is_active {
                        theme.surface_hover
                    } else {
                        theme.surface
                    })
                    .text_size(px(10.))
                    .font_weight(if is_active {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::NORMAL
                    })
                    .text_color(if is_active { theme.text } else { theme.muted })
                    .cursor_pointer()
                    .hover(move |style| style.bg(theme.surface_hover))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                        this.set_signals_filter(tf_keep.clone(), limit, cx);
                    }))
                    .child(format!("{limit}")),
            );
        }

        let only_fresh = self.settings.signals_freshness == "fresh";
        let mut freshness_picker = div().flex().flex_row().gap(px(4.));
        for (index, (val, label)) in [("all", "All"), ("fresh", "Fresh")].into_iter().enumerate() {
            let is_active = (val == "fresh") == only_fresh;
            let target = val.to_owned();
            freshness_picker = freshness_picker.child(
                div()
                    .id(("signals-fresh", index))
                    .role(Role::Button)
                    .flex_none()
                    .px(px(6.))
                    .py(px(3.))
                    .rounded(theme.r(5.))
                    .border_1()
                    .border_color(if is_active {
                        theme.accent
                    } else {
                        theme.border
                    })
                    .bg(if is_active {
                        theme.surface_hover
                    } else {
                        theme.surface
                    })
                    .text_size(px(10.))
                    .font_weight(if is_active {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::NORMAL
                    })
                    .text_color(if is_active { theme.text } else { theme.muted })
                    .cursor_pointer()
                    .hover(move |style| style.bg(theme.surface_hover))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                        this.settings.signals_freshness = target.clone();
                        this.persist_settings();
                        cx.notify();
                    }))
                    .child(label),
            );
        }

        let filter_bar = div()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .w_full()
            .child(tf_picker)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(8.))
                    .child(freshness_picker)
                    .child(limit_picker),
            );

        let mut body = div().flex().flex_col().gap(px(16.)).w_full();
        body = body.child(self.page_title(&theme));
        body = body.child(filter_bar);
        if let Some(error) = &self.research_error {
            body = body.child(alert::banner(
                alert::AlertKind::Danger,
                Some(t(lang, "common.error").into()),
                t(lang, "error.failed").replace("{}", error),
                &theme,
            ));
        }
        let list = self.research_events.clone().map(|events| {
            if only_fresh {
                events
                    .into_iter()
                    .filter(|event| event.freshness == ResearchFreshnessDto::Fresh)
                    .collect::<Vec<_>>()
            } else {
                events
            }
        });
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
