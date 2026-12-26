use gpui::{
    AnyElement, ClickEvent, Context, FontWeight, Role, ScrollDelta, ScrollEvent, SharedString, div,
    prelude::*, px,
};
use gpui_kit::component::chart::{BarChart, CandlestickChart, LineChart};

use super::super::AppView;
use super::super::helpers::*;
use super::super::worker::WorkerCommand;
use crate::components::empty_state;
use crate::components::icons::Icon;
use crate::components::theme::Theme;
use crate::i18n::t;
use crate::services::settings::Language;
use tm_trading_contracts::MarketCandleDto;

impl AppView {
    pub(in crate::app) fn chart_screen(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *theme;
        let lang = self.settings.language;
        let chart_body = self.market_chart_body(&theme, lang, cx);
        div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .w_full()
            .child(self.page_title(&theme))
            .child(panel(
                &theme,
                t(lang, "market.chart_title"),
                self.market_candles
                    .as_ref()
                    .map(|series| format!("{} {}", series.symbol, series.timeframe)),
                None,
                chart_body,
            ))
            .into_any_element()
    }

    fn zoom_chart(&mut self, zoom_in: bool, cx: &mut Context<Self>) {
        let current = self.effective_chart_limit();
        let next = if zoom_in {
            (current as f32 * 0.85).floor() as u32
        } else {
            (current as f32 * 1.18).ceil() as u32
        }
        .clamp(15, 500);
        if next == current {
            return;
        }
        // Update in memory for instant slicing without blocking the UI thread on disk fsync.
        self.settings.chart_limit = next;
        let cached_len = self
            .market_candles
            .as_ref()
            .map(|s| s.candles.len())
            .unwrap_or(0);
        // Only hit the API when zooming out beyond the bars already loaded in memory.
        if !zoom_in && (next as usize) > cached_len {
            let symbol = self
                .chart_symbol
                .clone()
                .or_else(|| self.market_candles.as_ref().map(|s| s.symbol.clone()))
                .or_else(|| {
                    self.market_overview
                        .as_ref()
                        .and_then(|o| o.symbols.first().map(|s| s.symbol.clone()))
                });
            if let Some(symbol) = symbol {
                let timeframe = self.effective_chart_timeframe();
                self.chart_symbol = Some(symbol.clone());
                let _ = self.cmd_tx.send(WorkerCommand::SelectChart {
                    symbol,
                    timeframe,
                    limit: next,
                });
            }
        }
        cx.notify();
    }

    pub(in crate::app) fn select_chart_symbol(&mut self, symbol: String, cx: &mut Context<Self>) {
        let timeframe = self.effective_chart_timeframe();
        let limit = self.effective_chart_limit();
        self.chart_symbol = Some(symbol.clone());
        self.settings.chart_symbol = symbol.clone();
        self.persist_settings();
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

        let zoom_controls = div()
            .flex()
            .flex_row()
            .gap(px(4.))
            .child(
                div()
                    .id("chart-zoom-in")
                    .role(Role::Button)
                    .aria_label("Zoom in")
                    .flex_none()
                    .px(px(7.))
                    .py(px(3.))
                    .rounded(theme.r(5.))
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.surface)
                    .text_size(px(11.))
                    .text_color(theme.text)
                    .cursor_pointer()
                    .hover(move |style| style.bg(theme.surface_hover))
                    .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                        this.zoom_chart(true, cx);
                    }))
                    .child("+"),
            )
            .child(
                div()
                    .id("chart-zoom-out")
                    .role(Role::Button)
                    .aria_label("Zoom out")
                    .flex_none()
                    .px(px(7.))
                    .py(px(3.))
                    .rounded(theme.r(5.))
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.surface)
                    .text_size(px(11.))
                    .text_color(theme.text)
                    .cursor_pointer()
                    .hover(move |style| style.bg(theme.surface_hover))
                    .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                        this.zoom_chart(false, cx);
                    }))
                    .child("−"),
            );

        let show_volume = self.settings.chart_show_volume;
        let vol_toggle = div()
            .id("chart-toggle-vol")
            .role(Role::Button)
            .flex_none()
            .px(px(7.))
            .py(px(3.))
            .rounded(theme.r(5.))
            .border_1()
            .border_color(if show_volume {
                theme.accent
            } else {
                theme.border
            })
            .bg(if show_volume {
                theme.surface_hover
            } else {
                theme.surface
            })
            .text_size(px(10.))
            .font_weight(if show_volume {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::NORMAL
            })
            .text_color(if show_volume { theme.text } else { theme.muted })
            .cursor_pointer()
            .hover(move |style| style.bg(theme.surface_hover))
            .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                this.settings.chart_show_volume = !this.settings.chart_show_volume;
                this.persist_settings();
                cx.notify();
            }))
            .child("Vol");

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
                    .child(zoom_controls)
                    .child(vol_toggle)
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

        let visible_len = series.candles.len().min(active_limit as usize);
        let visible_start = series.candles.len().saturating_sub(visible_len);
        let visible_candles: Vec<MarketCandleDto> = series.candles[visible_start..].to_vec();
        let first_open = visible_candles
            .first()
            .map(|candle| candle.open)
            .unwrap_or_default();
        let last_close = visible_candles
            .last()
            .map(|candle| candle.close)
            .unwrap_or_default();
        let series_high = visible_candles
            .iter()
            .map(|candle| candle.high)
            .fold(f64::NEG_INFINITY, f64::max);
        let series_low = visible_candles
            .iter()
            .map(|candle| candle.low)
            .fold(f64::INFINITY, f64::min);
        let total_volume: f64 = visible_candles.iter().map(|candle| candle.volume).sum();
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
                    .child(format!("{} bars", visible_candles.len())),
            );

        let is_daily_or_above = matches!(series.timeframe.as_str(), "1d" | "1D" | "1w" | "1W");
        let label = format!(
            "{} {} — {}",
            series.symbol,
            series.timeframe,
            t(lang, "market.chart_title")
        );
        // One label per six candles keeps the axis readable at any length.
        let tick_margin = (visible_candles.len() / 6).max(1);
        // Exclude bar count from `appear_key` so zooming does not replay the entrance animation.
        let appear_key = format!(
            "{}:{}:{}",
            series.symbol,
            series.timeframe,
            if is_line_mode { "line" } else { "candle" }
        );
        let mid_price = (series_high + series_low) / 2.0;
        let main_chart: AnyElement = if is_line_mode {
            LineChart::new(visible_candles.clone())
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
            CandlestickChart::new(visible_candles.clone())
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
            .h(px(400.))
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
        let volume_chart = BarChart::new(visible_candles)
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
            .id("chart-interactive-area")
            .flex()
            .flex_col()
            .gap(px(8.))
            .w_full()
            .on_scroll(cx.listener(|this, event: &ScrollEvent, _w, cx| {
                if !event.modifiers.control {
                    return;
                }
                let dy = match event.delta {
                    ScrollDelta::Lines(point) => point.y,
                    ScrollDelta::Pixels(point) => point.y.as_f32(),
                };
                if dy.abs() > 0.01 {
                    cx.stop_propagation();
                    this.zoom_chart(dy > 0.0, cx);
                }
            }))
            .child(toolbar)
            .child(ohlcv_strip)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .w_full()
                    .h(px(400.))
                    .child(div().flex_1().min_w(px(0.)).h_full().child(main_chart))
                    .child(price_axis),
            )
            .when(show_volume, |container| {
                container.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .w_full()
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .text_size(px(10.))
                                .text_color(theme.muted)
                                .child(format!("Volume · {:.2}", total_volume))
                                .child(t(lang, "chart.zoom_hint")),
                        )
                        .child(div().w_full().h(px(92.)).child(volume_chart)),
                )
            })
            .into_any_element()
    }
}
