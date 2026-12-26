use gpui::{AnyElement, ClickEvent, Context, FontWeight, div, prelude::*, px};

use super::super::helpers::*;
use super::super::{AppView, Screen};
use crate::components::icons::Icon;
use crate::components::theme::Theme;
use crate::components::{alert, card, empty_state, widgets};
use crate::i18n::t;
use tm_trading_contracts::{OperationActionDto, ReadinessDto};

impl AppView {
    pub(in crate::app) fn overview_screen(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *theme;
        let lang = self.settings.language;
        let mut metric_row = div().flex().flex_row().flex_wrap().gap(px(12.)).w_full();
        if let Some(summary) = self.summary.clone() {
            metric_row = metric_row
                .child(card::metric(
                    t(lang, "overview.services"),
                    format!("{}/{}", summary.services.ready, summary.services.total),
                    t(lang, "overview.services_detail")
                        .replacen("{}", &summary.services.running.to_string(), 1)
                        .replacen("{}", &summary.services.degraded.to_string(), 1)
                        .replacen("{}", &summary.services.failed.to_string(), 1)
                        .replacen("{}", &summary.services.stopped.to_string(), 1),
                    &theme,
                ))
                .child(card::metric(
                    t(lang, "overview.market"),
                    summary.market.tracked_symbols.to_string(),
                    t(lang, "overview.market_detail")
                        .replacen("{}", &summary.market.tracked_symbols.to_string(), 1)
                        .replacen("{}", &summary.market.total_candles.to_string(), 1),
                    &theme,
                ))
                .child(card::metric(
                    t(lang, "overview.research"),
                    summary.research.events_24h.to_string(),
                    t(lang, "overview.research_detail")
                        .replacen("{}", &summary.research.total_events.to_string(), 1)
                        .replacen("{}", &summary.research.events_24h.to_string(), 1),
                    &theme,
                ))
                .child(card::metric(
                    t(lang, "overview.news"),
                    summary.news.total_articles.to_string(),
                    t(lang, "overview.news_detail")
                        .replacen("{}", &summary.news.total_articles.to_string(), 1)
                        .replacen("{}", &summary.news.articles_24h.to_string(), 1)
                        .replacen("{}", &summary.news.active_sources.to_string(), 1)
                        .replacen("{}", &summary.news.total_sources.to_string(), 1),
                    &theme,
                ))
                .child(card::metric(
                    t(lang, "overview.ai"),
                    summary.ai.total_briefings.to_string(),
                    t(lang, "overview.ai_detail")
                        .replacen("{}", &summary.ai.queued_jobs.to_string(), 1)
                        .replacen("{}", &summary.ai.running_jobs.to_string(), 1)
                        .replacen("{}", &summary.ai.total_briefings.to_string(), 1),
                    &theme,
                ))
                .child(card::metric(
                    t(lang, "overview.notifications"),
                    summary.notifications.queued.to_string(),
                    t(lang, "overview.notifications_detail")
                        .replacen("{}", &summary.notifications.queued.to_string(), 1)
                        .replacen("{}", &summary.notifications.sent.to_string(), 1)
                        .replacen("{}", &summary.notifications.failed.to_string(), 1),
                    &theme,
                ));
        } else if self.summary_error.is_some() {
            metric_row = metric_row.child(card::metric(t(lang, "common.empty"), "—", "", &theme));
        } else {
            metric_row = metric_row.child(card::metric(t(lang, "common.loading"), "—", "", &theme));
        }

        let mut body = div().flex().flex_col().gap(px(16.)).w_full();
        body = body.child(self.page_title(&theme));
        if let Some(error) = &self.startup_error_banner() {
            body = body.child(alert::banner(
                alert::AlertKind::Danger,
                Some(t(lang, "status.config_error").into()),
                error.clone(),
                &theme,
            ));
        }
        if let Some(error) = &self.summary_error {
            body = body.child(alert::banner(
                alert::AlertKind::Danger,
                Some(t(lang, "common.error").into()),
                t(lang, "error.failed").replace("{}", error),
                &theme,
            ));
        }
        body = body.child(metric_row);

        // Market pulse + service fleet side by side.
        let pulse = panel(
            &theme,
            t(lang, "overview.market_pulse"),
            self.market_pulse
                .as_ref()
                .map(|p| t(lang, "market.timeframe").replace("{}", &p.timeframe)),
            None,
            self.market_pulse_table(&theme),
        );
        let fleet = panel(
            &theme,
            t(lang, "overview.fleet"),
            Some(format!("{}/{}", self.ready_count(), self.services.len())),
            Some(
                widgets::secondary_button(
                    "overview-fleet-actions",
                    t(lang, "overview.view_all"),
                    &theme,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                    this.open_services_manager(cx);
                }))
                .into_any_element(),
            ),
            self.services_table(&theme, cx),
        );
        body = body.child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap(px(16.))
                .w_full()
                .child(div().w(px(420.)).flex_none().child(pulse))
                .child(div().flex_1().min_w(px(570.)).child(fleet)),
        );

        let watchlist_body = if self.watchlists.is_empty() {
            empty_state::view(
                Icon::List,
                t(lang, "empty.watchlists"),
                t(lang, "empty.watchlists_hint"),
                None,
                &theme,
            )
            .into_any_element()
        } else {
            let mut list = div().flex().flex_col().gap(px(8.)).w_full();
            for watchlist in self.watchlists.iter().take(6) {
                let mut chips = div().flex().flex_row().flex_wrap().gap(px(6.));
                for symbol in watchlist.symbols.iter().take(12) {
                    chips = chips.child(widgets::badge(
                        symbol.clone(),
                        theme.text,
                        theme.surface_hover,
                        &theme,
                    ));
                }
                list = list.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .child(
                            div()
                                .text_size(px(12.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.text)
                                .child(watchlist.name.clone()),
                        )
                        .child(chips),
                );
            }
            list.into_any_element()
        };
        let watchlists_panel = panel(
            &theme,
            t(lang, "overview.watchlists"),
            None,
            Some(
                widgets::secondary_button(
                    "overview-manage-watchlists",
                    t(lang, "overview.manage"),
                    &theme,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                    this.go_to(Screen::Watchlists, cx);
                }))
                .into_any_element(),
            ),
            watchlist_body,
        );
        body = body.child(watchlists_panel);

        if let Some(operation) = self.operation.clone() {
            let mut op_body = div().flex().flex_col().gap(px(6.)).w_full();
            op_body = op_body.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(widgets::badge(
                        operation_status_label(operation.status, lang),
                        status_color(&theme, operation.status),
                        theme.surface_hover,
                        &theme,
                    ))
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme.muted)
                            .child(operation.operation_id.clone()),
                    ),
            );
            if let Some(summary) = operation.result_summary.clone() {
                op_body = op_body.child(
                    div()
                        .text_size(px(12.))
                        .text_color(theme.text)
                        .child(summary),
                );
            } else if let Some(error) = operation.redacted_error.clone() {
                op_body = op_body.child(
                    div()
                        .text_size(px(12.))
                        .text_color(theme.danger)
                        .child(error),
                );
            } else {
                op_body = op_body.child(
                    div()
                        .text_size(px(12.))
                        .text_color(theme.muted)
                        .child(t(lang, "overview.operation_pending")),
                );
            }
            if let Some(error) = &self.command_error {
                op_body = op_body.child(
                    div()
                        .text_size(px(11.))
                        .text_color(theme.danger)
                        .child(error.clone()),
                );
            }
            body = body.child(panel(
                &theme,
                t(lang, "overview.operation"),
                None,
                None,
                op_body,
            ));
        }

        body.into_any_element()
    }

    fn startup_error_banner(&self) -> Option<String> {
        crate::startup_error()
    }

    fn ready_count(&self) -> usize {
        self.services
            .iter()
            .filter(|service| service.readiness == ReadinessDto::Ready)
            .count()
    }

    pub(in crate::app) fn market_pulse_table(&self, theme: &Theme) -> AnyElement {
        let theme = *theme;
        let lang = self.settings.language;
        let Some(pulse) = self.market_pulse.as_ref() else {
            return empty_state::view(
                Icon::Globe,
                t(lang, "empty.market"),
                t(lang, "empty.market_hint"),
                None,
                &theme,
            )
            .into_any_element();
        };
        if pulse.movers.is_empty() {
            return empty_state::view(
                Icon::Globe,
                t(lang, "empty.market"),
                t(lang, "empty.market_hint"),
                None,
                &theme,
            )
            .into_any_element();
        }
        let mut rows = vec![table_row(
            &theme,
            true,
            vec![
                text_cell(t(lang, "market.symbol"), 100., false, &theme),
                text_cell(t(lang, "market.last_close"), 100., true, &theme),
                text_cell(t(lang, "market.change"), 75., true, &theme),
                text_cell(t(lang, "market.status"), 80., false, &theme),
            ],
        )];
        for mover in pulse.movers.iter().take(8) {
            rows.push(table_row(
                &theme,
                false,
                vec![
                    div()
                        .w(px(100.))
                        .flex_none()
                        .truncate()
                        .text_size(px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.text)
                        .child(mover.symbol.clone())
                        .into_any_element(),
                    text_cell(format_number(mover.last_close), 100., true, &theme),
                    text_cell(format_percent(mover.change_percent), 75., true, &theme),
                    div()
                        .w(px(80.))
                        .flex_none()
                        .child(widgets::badge(
                            t(lang, market_state_key(mover.state)),
                            market_state_color(&theme, mover.state),
                            theme.surface_hover,
                            &theme,
                        ))
                        .into_any_element(),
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

    fn services_table(&self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let theme = *theme;
        let lang = self.settings.language;
        if self.services.is_empty() {
            return empty_state::view(
                Icon::Blocks,
                t(lang, "empty.services"),
                t(lang, "empty.services_hint"),
                None,
                &theme,
            )
            .into_any_element();
        }
        let mut rows = vec![table_row(
            &theme,
            true,
            vec![
                text_cell(t(lang, "service.definition"), 150., false, &theme),
                text_cell(t(lang, "service.observed"), 86., false, &theme),
                text_cell(t(lang, "service.readiness"), 90., false, &theme),
                text_cell(t(lang, "service.restarts"), 74., true, &theme),
                text_cell(t(lang, "service.actions"), 112., false, &theme),
            ],
        )];
        for (index, service) in self.services.iter().enumerate() {
            let definition = short_service_name(&service.service_definition_id);
            let observed_color = observed_state_color(&theme, service.observed_state.as_str());
            let readiness_color = readiness_color(&theme, service.readiness);
            let mut cells = vec![
                div()
                    .w(px(150.))
                    .min_w(px(0.))
                    .flex_none()
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.text)
                            .child(definition),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(9.))
                            .text_color(theme.muted)
                            .child(service.service_instance_id.clone()),
                    )
                    .into_any_element(),
                div()
                    .w(px(86.))
                    .flex_none()
                    .child(widgets::badge(
                        observed_state_label(service.observed_state.as_str(), lang),
                        observed_color,
                        theme.surface_hover,
                        &theme,
                    ))
                    .into_any_element(),
                div()
                    .w(px(90.))
                    .flex_none()
                    .child(widgets::badge(
                        readiness_label(service.readiness, lang),
                        readiness_color,
                        theme.surface_hover,
                        &theme,
                    ))
                    .into_any_element(),
                text_cell(service.restart_count.to_string(), 74., true, &theme),
            ];
            let inst_clear = service.service_instance_id.clone();
            let def_clear = service.service_definition_id.clone();
            let mut actions = div()
                .w(px(112.))
                .flex_none()
                .flex()
                .items_center()
                .gap(px(2.));
            let inst_start = service.service_instance_id.clone();
            let def_start = service.service_definition_id.clone();
            actions = actions.child(
                widgets::icon_button(
                    ("svc-start", index),
                    Icon::Rocket,
                    t(lang, "service.start"),
                    &theme,
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                    this.open_service_dialog(
                        inst_start.clone(),
                        def_start.clone(),
                        OperationActionDto::Start,
                        cx,
                    );
                })),
            );
            let inst_stop = service.service_instance_id.clone();
            let def_stop = service.service_definition_id.clone();
            actions = actions.child(
                widgets::icon_button(
                    ("svc-stop", index),
                    Icon::CircleX,
                    t(lang, "service.stop"),
                    &theme,
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                    this.open_service_dialog(
                        inst_stop.clone(),
                        def_stop.clone(),
                        OperationActionDto::Stop,
                        cx,
                    );
                })),
            );
            let inst_restart = service.service_instance_id.clone();
            let def_restart = service.service_definition_id.clone();
            actions = actions.child(
                widgets::icon_button(
                    ("svc-restart", index),
                    Icon::RefreshCw,
                    t(lang, "service.restart"),
                    &theme,
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                    this.open_service_dialog(
                        inst_restart.clone(),
                        def_restart.clone(),
                        OperationActionDto::Restart,
                        cx,
                    );
                })),
            );
            if service.retry_blocked {
                actions = actions.child(
                    widgets::icon_button(
                        ("svc-clear", index),
                        Icon::Check,
                        t(lang, "service.clear_retry"),
                        &theme,
                    )
                    .on_click(cx.listener(
                        move |this, _: &ClickEvent, _w, cx| {
                            this.open_service_dialog(
                                inst_clear.clone(),
                                def_clear.clone(),
                                OperationActionDto::ClearRetryBlock,
                                cx,
                            );
                        },
                    )),
                );
            }
            cells.push(actions.into_any_element());
            rows.push(table_row(&theme, false, cells));
        }
        div()
            .flex()
            .flex_col()
            .w_full()
            .children(rows)
            .into_any_element()
    }
}
