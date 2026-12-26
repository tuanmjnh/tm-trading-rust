use gpui::{AnyElement, ClickEvent, Context, FontWeight, Role, SharedString, div, prelude::*, px};
use gpui_kit::component::chart::{BarChart, CandlestickChart, LineChart};

use super::super::AppView;
use super::super::helpers::*;
use super::super::worker::WorkerCommand;
use crate::components::icons::Icon;
use crate::components::theme::Theme;
use crate::components::{alert, empty_state, widgets};
use crate::i18n::t;
use crate::services::settings::Language;
use tm_trading_contracts::MarketCandleDto;

impl AppView {
    pub(in crate::app) fn market_screen(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *theme;
        let lang = self.settings.language;
        let mut body = div().flex().flex_col().gap(px(16.)).w_full();
        body = body.child(self.page_title(&theme));
        if let Some(error) = &self.market_error {
            body = body.child(alert::banner(
                alert::AlertKind::Danger,
                Some(t(lang, "common.error").into()),
                t(lang, "error.failed").replace("{}", error),
                &theme,
            ));
        }
        let overview_body = if let Some(overview) = self.market_overview.clone() {
            let mut rows: Vec<AnyElement> = vec![
                table_row(
                    &theme,
                    true,
                    vec![
                        text_cell(t(lang, "market.symbol"), 110., false, &theme),
                        text_cell(t(lang, "market.last_close"), 100., true, &theme),
                        text_cell(t(lang, "market.change"), 86., true, &theme),
                        text_cell(t(lang, "market.high"), 90., true, &theme),
                        text_cell(t(lang, "market.low"), 90., true, &theme),
                        text_cell(t(lang, "market.volume"), 100., true, &theme),
                        text_cell(t(lang, "market.status"), 96., false, &theme),
                    ],
                )
                .into_any_element(),
            ];
            for (index, symbol) in overview.symbols.iter().enumerate() {
                let target = symbol.symbol.clone();
                rows.push(
                    div()
                        .id(("market-row", index))
                        .role(Role::Button)
                        .cursor_pointer()
                        .rounded(theme.r(6.))
                        .hover(move |style| style.bg(theme.surface_hover))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                            this.select_chart_symbol(target.clone(), cx);
                        }))
                        .child(table_row(
                            &theme,
                            false,
                            vec![
                                div()
                                    .w(px(110.))
                                    .flex_none()
                                    .truncate()
                                    .text_size(px(12.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.text)
                                    .child(symbol.symbol.clone())
                                    .into_any_element(),
                                text_cell(format_number(symbol.last_close), 100., true, &theme),
                                text_cell(format_percent(symbol.change_percent), 86., true, &theme),
                                text_cell(format_number(symbol.high), 90., true, &theme),
                                text_cell(format_number(symbol.low), 90., true, &theme),
                                text_cell(format_number(symbol.volume), 100., true, &theme),
                                div()
                                    .w(px(96.))
                                    .flex_none()
                                    .child(widgets::badge(
                                        t(lang, market_state_key(symbol.state)),
                                        market_state_color(&theme, symbol.state),
                                        theme.surface_hover,
                                        &theme,
                                    ))
                                    .into_any_element(),
                            ],
                        ))
                        .into_any_element(),
                );
            }
            div()
                .flex()
                .flex_col()
                .w_full()
                .children(rows)
                .into_any_element()
        } else {
            empty_state::view(
                Icon::Globe,
                t(lang, "empty.market"),
                t(lang, "empty.market_hint"),
                None,
                &theme,
            )
            .into_any_element()
        };
        let chart_body = self.market_chart_body(&theme, lang, cx);
        body = body.child(panel(
            &theme,
            t(lang, "market.chart_title"),
            self.market_candles
                .as_ref()
                .map(|series| format!("{} {}", series.symbol, series.timeframe)),
            None,
            chart_body,
        ));
        body = body.child(panel(
            &theme,
            t(lang, "market.overview_title"),
            self.market_overview
                .as_ref()
                .map(|o| t(lang, "market.timeframe").replace("{}", &o.timeframe)),
            None,
            overview_body,
        ));
        body = body.child(panel(
            &theme,
            t(lang, "market.pulse_title"),
            None,
            None,
            self.market_pulse_table(&theme),
        ));

        let funding_body = self.funding_body(&theme);
        body = body.child(panel(
            &theme,
            t(lang, "market.funding_title"),
            None,
            None,
            funding_body,
        ));

        let intel_body = self.intelligence_body(&theme);
        body = body.child(panel(
            &theme,
            t(lang, "market.intelligence_title"),
            None,
            None,
            intel_body,
        ));
        body.into_any_element()
    }

    /// Shows the candles of the symbol, timeframe, and bar depth picked on the market screen.
    fn select_chart_symbol(&mut self, symbol: String, cx: &mut Context<Self>) {
        let timeframe = self.effective_chart_timeframe();
        let limit = self.effective_chart_limit();
        self.chart_symbol = Some(symbol.clone());
        let _ = self.cmd_tx.send(WorkerCommand::SelectChart {
            symbol,
            timeframe,
            limit,
        });
        cx.notify();
    }

    fn select_chart_timeframe(&mut self, timeframe: String, cx: &mut Context<Self>) {
        let symbol = self
            .chart_symbol
            .clone()
            .or_else(|| self.market_candles.as_ref().map(|s| s.symbol.clone()))
            .or_else(|| {
                self.market_overview
                    .as_ref()
                    .and_then(|o| o.symbols.first().map(|s| s.symbol.clone()))
            });
        self.settings.chart_timeframe = timeframe.clone();
        self.persist_settings();
        if let Some(symbol) = symbol {
            let limit = self.effective_chart_limit();
            self.chart_symbol = Some(symbol.clone());
            let _ = self.cmd_tx.send(WorkerCommand::SelectChart {
                symbol,
                timeframe,
                limit,
            });
        }
        cx.notify();
    }

    fn select_chart_limit(&mut self, limit: u32, cx: &mut Context<Self>) {
        let symbol = self
            .chart_symbol
            .clone()
            .or_else(|| self.market_candles.as_ref().map(|s| s.symbol.clone()))
            .or_else(|| {
                self.market_overview
                    .as_ref()
                    .and_then(|o| o.symbols.first().map(|s| s.symbol.clone()))
            });
        self.settings.chart_limit = limit.clamp(1, 500);
        self.persist_settings();
        if let Some(symbol) = symbol {
            let timeframe = self.effective_chart_timeframe();
            self.chart_symbol = Some(symbol.clone());
            let _ = self.cmd_tx.send(WorkerCommand::SelectChart {
                symbol,
                timeframe,
                limit: self.settings.chart_limit,
            });
        }
        cx.notify();
    }

    fn effective_chart_timeframe(&self) -> String {
        let tf = self.settings.chart_timeframe.trim();
        if tf.is_empty() {
            "1m".to_owned()
        } else {
            tf.to_owned()
        }
    }

    fn effective_chart_limit(&self) -> u32 {
        if self.settings.chart_limit == 0 {
            60
        } else {
            self.settings.chart_limit.clamp(1, 500)
        }
    }

    /// Candles for the selected symbol, drawn with the chart component that ships
    /// with `gpui-kit`, with TradingView-style timeframe, depth, and OHLCV header controls.
    fn market_chart_body(
        &mut self,
        theme: &Theme,
        lang: Language,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        const TIMEFRAMES: [&str; 8] = ["1m", "5m", "15m", "30m", "1h", "4h", "1d", "1w"];
        const LIMITS: [u32; 4] = [30, 60, 120, 240];

        let theme = *theme;
        let active_tf = self.effective_chart_timeframe();
        let active_limit = self.effective_chart_limit();
        let active_symbol = self
            .chart_symbol
            .clone()
            .or_else(|| self.market_candles.as_ref().map(|s| s.symbol.clone()))
            .unwrap_or_default();

        let picker_symbols: Vec<String> = self
            .market_overview
            .as_ref()
            .map(|overview| {
                overview
                    .symbols
                    .iter()
                    .map(|symbol| symbol.symbol.clone())
                    .collect()
            })
            .unwrap_or_default();

        let mut symbol_picker = div().flex().flex_row().flex_wrap().gap(px(6.));
        for (index, symbol) in picker_symbols.iter().enumerate() {
            let is_active = symbol == &active_symbol;
            let target = symbol.clone();
            symbol_picker = symbol_picker.child(
                div()
                    .id(("chart-symbol", index))
                    .role(Role::Button)
                    .flex_none()
                    .px(px(8.))
                    .py(px(3.))
                    .rounded(theme.r(6.))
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
                    .text_size(px(11.))
                    .font_weight(if is_active {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::NORMAL
                    })
                    .text_color(if is_active { theme.text } else { theme.muted })
                    .cursor_pointer()
                    .hover(move |style| style.bg(theme.surface_hover))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                        this.select_chart_symbol(target.clone(), cx);
                    }))
                    .child(symbol.clone()),
            );
        }

        let mut tf_picker = div().flex().flex_row().flex_wrap().gap(px(4.));
        for (index, tf) in TIMEFRAMES.into_iter().enumerate() {
            let is_active = active_tf == tf;
            let target = tf.to_owned();
            tf_picker = tf_picker.child(
                div()
                    .id(("chart-tf", index))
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
                        this.select_chart_timeframe(target.clone(), cx);
                    }))
                    .child(tf),
            );
        }

        let mut limit_picker = div().flex().flex_row().gap(px(4.));
        for (index, limit) in LIMITS.into_iter().enumerate() {
            let is_active = active_limit == limit;
            limit_picker = limit_picker.child(
                div()
                    .id(("chart-limit", index))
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
                        this.select_chart_limit(limit, cx);
                    }))
                    .child(format!("{limit}")),
            );
        }

        let is_line_mode = self.settings.chart_mode == "line";
        let mut mode_picker = div().flex().flex_row().gap(px(4.));
        for (index, (mode, label)) in [("candlestick", "Candle"), ("line", "Line")]
            .into_iter()
            .enumerate()
        {
            let is_active = (mode == "line") == is_line_mode;
            let target_mode = mode.to_owned();
            mode_picker = mode_picker.child(
                div()
                    .id(("chart-mode", index))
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
                        if this.settings.chart_mode != target_mode {
                            this.settings.chart_mode = target_mode.clone();
                            this.persist_settings();
                            cx.notify();
                        }
                    }))
                    .child(label),
            );
        }

        let toolbar = div()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(10.))
            .w_full()
            .child(symbol_picker)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .gap(px(10.))
                    .child(tf_picker)
                    .child(limit_picker)
                    .child(mode_picker),
            );

        let Some(series) = self
            .market_candles
            .clone()
            .filter(|s| !s.candles.is_empty())
        else {
            return div()
                .flex()
                .flex_col()
                .gap(px(10.))
                .w_full()
                .child(toolbar)
                .child(empty_state::view(
                    Icon::Globe,
                    t(lang, "market.chart_empty"),
                    t(lang, "market.chart_hint"),
                    None,
                    &theme,
                ))
                .into_any_element();
        };

        let first_open = series
            .candles
            .first()
            .map(|candle| candle.open)
            .unwrap_or_default();
        let last_close = series
            .candles
            .last()
            .map(|candle| candle.close)
            .unwrap_or_default();
        let series_high = series
            .candles
            .iter()
            .map(|candle| candle.high)
            .fold(f64::NEG_INFINITY, f64::max);
        let series_low = series
            .candles
            .iter()
            .map(|candle| candle.low)
            .fold(f64::INFINITY, f64::min);
        let total_volume: f64 = series.candles.iter().map(|candle| candle.volume).sum();
        let pct_change = if first_open.abs() > f64::EPSILON {
            Some(((last_close - first_open) / first_open) * 100.0)
        } else {
            None
        };
        let is_up = last_close >= first_open;
        let price_color = if is_up { theme.success } else { theme.danger };

        let ohlcv_strip = div()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap(px(14.))
            .px(px(10.))
            .py(px(6.))
            .rounded(theme.r(6.))
            .bg(theme.surface_hover.opacity(0.5))
            .text_size(px(11.))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.text)
                    .child(format!("{} · {}", series.symbol, series.timeframe)),
            )
            .child(
                div()
                    .font_weight(FontWeight::BOLD)
                    .text_color(price_color)
                    .child(format_number(Some(last_close))),
            )
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(price_color)
                    .child(format_percent(pct_change)),
            )
            .child(
                div()
                    .text_color(theme.muted)
                    .child(format!("O {}", format_number(Some(first_open)))),
            )
            .child(
                div()
                    .text_color(theme.muted)
                    .child(format!("H {}", format_number(Some(series_high)))),
            )
            .child(
                div()
                    .text_color(theme.muted)
                    .child(format!("L {}", format_number(Some(series_low)))),
            )
            .child(
                div()
                    .text_color(theme.muted)
                    .child(format!("V {:.2}", total_volume)),
            )
            .child(
                div()
                    .text_color(theme.muted)
                    .child(format!("{} bars", series.candles.len())),
            );

        let is_daily_or_above = matches!(series.timeframe.as_str(), "1d" | "1D" | "1w" | "1W");
        let label = format!(
            "{} {} — {}",
            series.symbol,
            series.timeframe,
            t(lang, "market.chart_title")
        );
        // One label per six candles keeps the axis readable at any length.
        let tick_margin = (series.candles.len() / 6).max(1);
        let appear_key = format!(
            "{}:{}:{}:{}",
            series.symbol,
            series.timeframe,
            series.candles.len(),
            if is_line_mode { "line" } else { "candle" }
        );
        let mid_price = (series_high + series_low) / 2.0;
        let main_chart: AnyElement = if is_line_mode {
            LineChart::new(series.candles.clone())
                .id("market-line-chart")
                .accessibility_label(SharedString::from(label.clone()))
                .x(move |candle: &MarketCandleDto| {
                    let fmt = if is_daily_or_above { "%m/%d" } else { "%H:%M" };
                    SharedString::from(candle.open_time.format(fmt).to_string())
                })
                .y(|candle: &MarketCandleDto| candle.close)
                .stroke(price_color)
                .linear()
                .grid(true)
                .x_axis(true)
                .y_axis(false)
                .tick_margin(tick_margin)
                .appear_key(appear_key.clone())
                .into_any_element()
        } else {
            CandlestickChart::new(series.candles.clone())
                .id("market-candles-chart")
                .accessibility_label(SharedString::from(label.clone()))
                .x(move |candle: &MarketCandleDto| {
                    let fmt = if is_daily_or_above { "%m/%d" } else { "%H:%M" };
                    SharedString::from(candle.open_time.format(fmt).to_string())
                })
                .open(|candle: &MarketCandleDto| candle.open)
                .high(|candle: &MarketCandleDto| candle.high)
                .low(|candle: &MarketCandleDto| candle.low)
                .close(|candle: &MarketCandleDto| candle.close)
                .bullish(theme.success)
                .bearish(theme.danger)
                .max_band_width(px(18.))
                .tick_margin(tick_margin)
                .appear_key(appear_key.clone())
                .into_any_element()
        };

        let price_axis = div()
            .w(px(84.))
            .flex_none()
            .h(px(280.))
            .flex()
            .flex_col()
            .justify_between()
            .pl(px(8.))
            .py(px(6.))
            .border_l_1()
            .border_color(theme.border.opacity(0.6))
            .text_size(px(10.))
            .child(
                div()
                    .text_color(theme.muted)
                    .child(format_number(Some(series_high))),
            )
            .child(
                div()
                    .text_color(theme.muted)
                    .child(format_number(Some(mid_price))),
            )
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(price_color)
                    .child(format_number(Some(last_close))),
            )
            .child(
                div()
                    .text_color(theme.muted)
                    .child(format_number(Some(series_low))),
            );

        let bull = theme.success.opacity(0.65);
        let bear = theme.danger.opacity(0.65);
        let volume_chart = BarChart::new(series.candles.clone())
            .id("market-volume-chart")
            .accessibility_label("Volume histogram")
            .band(move |candle: &MarketCandleDto| {
                let fmt = if is_daily_or_above { "%m/%d" } else { "%H:%M" };
                SharedString::from(candle.open_time.format(fmt).to_string())
            })
            .value(|candle: &MarketCandleDto| candle.volume)
            .fill(move |candle: &MarketCandleDto, _, _, _| {
                if candle.close >= candle.open {
                    bull
                } else {
                    bear
                }
            })
            .label_axis(false)
            .value_axis(false)
            .tick_margin(tick_margin)
            .appear_key(appear_key);

        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .w_full()
            .child(toolbar)
            .child(ohlcv_strip)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .w_full()
                    .h(px(280.))
                    .child(div().flex_1().min_w(px(0.)).h_full().child(main_chart))
                    .child(price_axis),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .w_full()
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(theme.muted)
                            .child(format!("Volume · {:.2}", total_volume)),
                    )
                    .child(div().w_full().h(px(72.)).child(volume_chart)),
            )
            .into_any_element()
    }

    fn funding_body(&self, theme: &Theme) -> AnyElement {
        let theme = *theme;
        let lang = self.settings.language;
        let mut content = div().flex().flex_col().gap(px(12.)).w_full();
        if let Some(funding) = &self.market_funding {
            let mut rows = vec![table_row(
                &theme,
                true,
                vec![
                    text_cell(t(lang, "market.symbol"), 110., false, &theme),
                    text_cell(t(lang, "market.rate"), 100., true, &theme),
                    text_cell(t(lang, "market.price"), 110., true, &theme),
                ],
            )];
            let rates: Vec<_> = if funding.snapshot.is_empty() {
                funding.extremes.iter().collect()
            } else {
                funding.snapshot.iter().collect()
            };
            for rate in rates.into_iter().take(12) {
                rows.push(table_row(
                    &theme,
                    false,
                    vec![
                        text_cell(rate.symbol.clone(), 110., false, &theme),
                        text_cell(format!("{:+.4}%", rate.pct), 100., true, &theme),
                        text_cell(format!("${:.4}", rate.price), 110., true, &theme),
                    ],
                ));
            }
            content = content.child(div().flex().flex_col().w_full().children(rows));
        } else {
            content = content.child(
                div()
                    .text_size(px(12.))
                    .text_color(theme.muted)
                    .child(t(lang, "common.empty")),
            );
        }
        for liquidation in &self.market_liquidations {
            let mut rows = vec![table_row(
                &theme,
                true,
                vec![
                    text_cell(t(lang, "market.side"), 70., false, &theme),
                    text_cell(t(lang, "market.leverage"), 70., true, &theme),
                    text_cell(t(lang, "market.liq_price"), 110., true, &theme),
                    text_cell(t(lang, "market.distance"), 90., true, &theme),
                ],
            )];
            for zone in liquidation.zones.iter().take(8) {
                rows.push(table_row(
                    &theme,
                    false,
                    vec![
                        text_cell(zone.side.clone(), 70., false, &theme),
                        text_cell(format!("{:.0}x", zone.lev), 70., true, &theme),
                        text_cell(format!("${:.2}", zone.price), 110., true, &theme),
                        text_cell(format!("{:+.2}%", zone.pct), 90., true, &theme),
                    ],
                ));
            }
            content = content.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .w_full()
                    .child(
                        div()
                            .text_size(px(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.text)
                            .child(format!(
                                "{} · ${:.2} · {} ${:.2}B",
                                liquidation.symbol,
                                liquidation.mark_price,
                                t(lang, "market.oi"),
                                liquidation.open_interest_usd / 1_000_000_000.0
                            )),
                    )
                    .child(div().flex().flex_col().w_full().children(rows)),
            );
        }
        content.into_any_element()
    }

    fn intelligence_body(&self, theme: &Theme) -> AnyElement {
        let theme = *theme;
        let lang = self.settings.language;
        let Some(intel) = self.market_intelligence.as_ref() else {
            return div()
                .text_size(px(12.))
                .text_color(theme.muted)
                .child(if self.market_error.is_some() {
                    t(lang, "common.empty")
                } else {
                    t(lang, "common.loading")
                })
                .into_any_element();
        };
        let mut content = div().flex().flex_col().gap(px(12.)).w_full();
        let fng = match (
            intel.regime.fng_value,
            intel.regime.fng_classification.as_deref(),
        ) {
            (Some(value), Some(class)) => format!("F&G {value} ({class})"),
            (Some(value), None) => format!("F&G {value}"),
            _ => "F&G —".to_owned(),
        };
        content = content.child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap(px(8.))
                .child(widgets::badge(
                    t(lang, "market.season").replace("{}", &intel.regime.season.to_uppercase()),
                    theme.accent,
                    theme.accent_bg(),
                    &theme,
                ))
                .child(widgets::badge(fng, theme.text, theme.surface_hover, &theme)),
        );

        let mut confluence_rows = vec![table_row(
            &theme,
            true,
            vec![
                text_cell(t(lang, "market.symbol"), 100., false, &theme),
                text_cell(t(lang, "market.method"), 80., true, &theme),
                text_cell(t(lang, "market.regime_score"), 80., true, &theme),
                text_cell(t(lang, "market.funding"), 80., true, &theme),
                text_cell(t(lang, "market.total"), 80., true, &theme),
                text_cell(t(lang, "market.bias"), 90., false, &theme),
            ],
        )];
        for row in intel.confluence.iter().take(12) {
            confluence_rows.push(table_row(
                &theme,
                false,
                vec![
                    text_cell(row.symbol.clone(), 100., false, &theme),
                    text_cell(format!("{:+.2}", row.method_score), 80., true, &theme),
                    text_cell(format!("{:+.2}", row.regime_score), 80., true, &theme),
                    text_cell(format!("{:+.2}", row.funding_score), 80., true, &theme),
                    text_cell(format!("{:+.2}", row.total_score), 80., true, &theme),
                    text_cell(row.bias.clone(), 90., false, &theme),
                ],
            ));
        }
        content = content.child(div().flex().flex_col().w_full().children(confluence_rows));

        let mut mover_rows = vec![table_row(
            &theme,
            true,
            vec![
                text_cell(t(lang, "market.symbol"), 100., false, &theme),
                text_cell(t(lang, "market.price"), 100., true, &theme),
                text_cell(t(lang, "market.change_24h"), 90., true, &theme),
                text_cell(t(lang, "market.volume_usd"), 110., true, &theme),
            ],
        )];
        for mover in intel.scanner_movers.iter().take(12) {
            mover_rows.push(table_row(
                &theme,
                false,
                vec![
                    text_cell(mover.symbol.clone(), 100., false, &theme),
                    text_cell(format!("{:.4}", mover.last_price), 100., true, &theme),
                    text_cell(format!("{:+.2}%", mover.pct_24h), 90., true, &theme),
                    text_cell(
                        format!("${:.1}M", mover.quote_volume / 1_000_000.0),
                        110.,
                        true,
                        &theme,
                    ),
                ],
            ));
        }
        content = content.child(div().flex().flex_col().w_full().children(mover_rows));

        if !intel.cross_scans.is_empty() {
            let mut cross_rows = vec![table_row(
                &theme,
                true,
                vec![
                    text_cell(t(lang, "market.instrument"), 120., false, &theme),
                    text_cell(t(lang, "market.pair"), 90., false, &theme),
                    text_cell(t(lang, "market.abs_spread"), 100., true, &theme),
                    text_cell(t(lang, "market.rel_spread"), 100., true, &theme),
                ],
            )];
            for cross in intel.cross_scans.iter().take(10) {
                cross_rows.push(table_row(
                    &theme,
                    false,
                    vec![
                        text_cell(cross.instrument.clone(), 120., false, &theme),
                        text_cell(cross.pair.clone(), 90., false, &theme),
                        text_cell(format!("{:.2}", cross.abs_spread), 100., true, &theme),
                        text_cell(format!("{:.3}%", cross.rel_spread_pct), 100., true, &theme),
                    ],
                ));
            }
            content = content.child(div().flex().flex_col().w_full().children(cross_rows));
        }

        content = content.child(
            div()
                .text_size(px(11.))
                .text_color(theme.muted)
                .child(format!(
                    "{} · {} · {}",
                    t(lang, "market.alerts")
                        .replace("{}", &intel.alert_evaluation.matched_events.to_string()),
                    t(lang, "market.extract_eligible")
                        .replace("{}", &intel.platform.news_extract_eligible.to_string()),
                    t(lang, "market.retention")
                        .replace("{}", &intel.platform.retention_days.to_string())
                )),
        );
        for reconcile in intel.platform.reconcile.iter().take(4) {
            content = content.child(
                div().text_size(px(11.)).text_color(theme.muted).child(
                    t(lang, "market.reconcile")
                        .replacen("{}", &reconcile.symbol, 1)
                        .replacen("{}", &reconcile.timeframe, 1)
                        .replacen("{}", &reconcile.verdict, 1)
                        .replacen("{}", &reconcile.checked.to_string(), 1)
                        .replacen("{}", &reconcile.mismatched.to_string(), 1)
                        .replacen("{}", &reconcile.missing_local.to_string(), 1),
                ),
            );
        }
        for series in intel.macro_series.iter().take(4) {
            content = content.child(
                div().text_size(px(11.)).text_color(theme.muted).child(
                    t(lang, "market.macro_row")
                        .replacen("{}", &series.series_id, 1)
                        .replacen("{}", &series.date, 1)
                        .replacen("{}", &series.name, 1)
                        .replacen("{}", &series.value.to_string(), 1)
                        .replacen("{}", &series.unit, 1),
                ),
            );
        }
        content.into_any_element()
    }
}
