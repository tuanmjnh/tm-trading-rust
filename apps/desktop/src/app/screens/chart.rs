use gpui::{
    AnyElement, ClickEvent, Context, FontWeight, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Role, ScrollDelta, ScrollEvent, SharedString, div, prelude::*, px,
};
use gpui_kit::component::chart::{BarChart, CandlestickChart, LineChart};

use super::super::AppView;
use super::super::helpers::*;
use super::super::worker::WorkerCommand;
use crate::components::dropdown_menu;
use crate::components::empty_state;
use crate::components::icons::Icon;
use crate::components::theme::Theme;
use crate::components::timeframe_bar::{self, ALL_TIMEFRAMES};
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
        // Pure in-memory slicing: `worker.rs` always caches up to 500 bars per symbol/timeframe,
        // so Ctrl+Scroll zooming never fires HTTP requests or blocks the UI thread on disk fsync.
        self.settings.chart_limit = next;
        cx.notify();
    }

    fn pan_chart(&mut self, delta_bars: isize, cx: &mut Context<Self>) {
        let total = self
            .market_candles
            .as_ref()
            .map(|s| s.candles.len())
            .unwrap_or(0);
        let visible = total.min(self.effective_chart_limit() as usize);
        let max_offset = total.saturating_sub(visible);
        let next = if delta_bars >= 0 {
            self.chart_offset.saturating_add(delta_bars as usize)
        } else {
            self.chart_offset.saturating_sub(delta_bars.unsigned_abs())
        }
        .min(max_offset);
        if next != self.chart_offset {
            self.chart_offset = next;
            cx.notify();
        }
    }

    pub(in crate::app) fn select_chart_symbol(&mut self, symbol: String, cx: &mut Context<Self>) {
        let timeframe = self.effective_chart_timeframe();
        self.chart_symbol = Some(symbol.clone());
        self.chart_offset = 0;
        self.settings.chart_symbol = symbol.clone();
        self.persist_settings();
        let _ = self
            .cmd_tx
            .send(WorkerCommand::SelectChart { symbol, timeframe });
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
        self.chart_offset = 0;
        self.settings.chart_timeframe = timeframe.clone();
        self.persist_settings();
        if let Some(symbol) = symbol {
            self.chart_symbol = Some(symbol.clone());
            let _ = self
                .cmd_tx
                .send(WorkerCommand::SelectChart { symbol, timeframe });
        }
        cx.notify();
    }

    fn select_chart_limit(&mut self, limit: u32, cx: &mut Context<Self>) {
        self.settings.chart_limit = limit.clamp(15, 500);
        self.persist_settings();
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
        const LIMITS: [u32; 4] = [30, 60, 120, 240];

        let theme = *theme;
        let active_tf = self.effective_chart_timeframe();
        let active_limit = self.effective_chart_limit();
        let favorites: Vec<String> = if self.settings.favorite_timeframes.is_empty() {
            timeframe_bar::default_favorites()
        } else {
            self.settings.favorite_timeframes.clone()
        };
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

        let mut tf_picker = div()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap(px(4.));
        for (index, tf) in favorites.iter().enumerate() {
            let is_active = active_tf == *tf || (tf != "1M" && active_tf.eq_ignore_ascii_case(tf));
            let target = tf.clone();
            tf_picker = tf_picker.child(timeframe_bar::pill(
                ("chart-tf", index),
                tf.clone(),
                is_active,
                true,
                &theme,
                cx.listener(move |this, _: &ClickEvent, _w, cx| {
                    this.select_chart_timeframe(target.clone(), cx);
                }),
            ));
        }

        let tf_menu_open = self.tf_menu_open;
        let tf_customize = div()
            .relative()
            .flex_none()
            .child(timeframe_bar::pill(
                "chart-tf-customize",
                "+",
                tf_menu_open,
                false,
                &theme,
                cx.listener(|this, _: &ClickEvent, _w, cx| {
                    this.tf_menu_open = !this.tf_menu_open;
                    cx.notify();
                }),
            ))
            .when(tf_menu_open, |container| {
                let mut panel = div()
                    .w(px(140.))
                    .p(px(6.))
                    .bg(theme.surface.opacity(1.0))
                    .border_1()
                    .border_color(theme.border_strong)
                    .rounded(theme.r(8.))
                    .when(theme.shadows_enabled, |s| s.shadow_lg())
                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                        cx.stop_propagation();
                    })
                    .flex()
                    .flex_col()
                    .gap(px(2.));
                for (index, tf) in ALL_TIMEFRAMES.into_iter().enumerate() {
                    let is_pinned = favorites.iter().any(|f| f == tf);
                    let target = tf.to_owned();
                    let label = if is_pinned {
                        format!("✓  {tf}")
                    } else {
                        format!("    {tf}")
                    };
                    panel = panel.child(dropdown_menu::menu_item(
                        ("chart-tf-fav", index),
                        label,
                        if is_pinned { theme.accent } else { theme.text },
                        &theme,
                        cx.listener(move |this, _: &ClickEvent, _w, cx| {
                            let mut next = if this.settings.favorite_timeframes.is_empty() {
                                timeframe_bar::default_favorites()
                            } else {
                                this.settings.favorite_timeframes.clone()
                            };
                            if let Some(pos) = next.iter().position(|f| f == &target) {
                                // Always keep at least one timeframe visible in the quick bar.
                                if next.len() > 1 {
                                    next.remove(pos);
                                }
                            } else {
                                next.push(target.clone());
                                next.sort_by_key(|f| {
                                    ALL_TIMEFRAMES
                                        .iter()
                                        .position(|all| *all == f.as_str())
                                        .unwrap_or(usize::MAX)
                                });
                            }
                            this.settings.favorite_timeframes = next;
                            this.persist_settings();
                            cx.notify();
                        }),
                    ));
                }
                container.child(
                    gpui::deferred(dropdown_menu::anchored_at(None).child(panel))
                        .with_priority(800),
                )
            });
        tf_picker = tf_picker.child(tf_customize);

        let mut limit_picker = div().flex().flex_row().gap(px(4.));
        for (index, limit) in LIMITS.into_iter().enumerate() {
            let is_active = active_limit == limit;
            limit_picker = limit_picker.child(timeframe_bar::pill(
                ("chart-limit", index),
                format!("{limit}"),
                is_active,
                false,
                &theme,
                cx.listener(move |this, _: &ClickEvent, _w, cx| {
                    this.select_chart_limit(limit, cx);
                }),
            ));
        }

        let is_line_mode = self.settings.chart_mode == "line";
        let mut mode_picker = div().flex().flex_row().gap(px(4.));
        for (index, (mode, label)) in [("candlestick", "Candle"), ("line", "Line")]
            .into_iter()
            .enumerate()
        {
            let is_active = (mode == "line") == is_line_mode;
            let target_mode = mode.to_owned();
            mode_picker = mode_picker.child(timeframe_bar::pill(
                ("chart-mode", index),
                label,
                is_active,
                false,
                &theme,
                cx.listener(move |this, _: &ClickEvent, _w, cx| {
                    if this.settings.chart_mode != target_mode {
                        this.settings.chart_mode = target_mode.clone();
                        this.persist_settings();
                        cx.notify();
                    }
                }),
            ));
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

        let vol_mode = if !self.settings.chart_show_volume {
            "off"
        } else {
            match self.settings.chart_volume_mode.as_str() {
                "below" => "below",
                "off" => "off",
                _ => "overlay",
            }
        };
        let vol_label = match vol_mode {
            "overlay" => "Vol: In",
            "below" => "Vol: Out",
            _ => "Vol: Off",
        };
        let vol_active = vol_mode != "off";
        let vol_toggle = div()
            .id("chart-toggle-vol")
            .role(Role::Button)
            .flex_none()
            .px(px(7.))
            .py(px(3.))
            .rounded(theme.r(5.))
            .border_1()
            .border_color(if vol_active {
                theme.accent
            } else {
                theme.border
            })
            .bg(if vol_active {
                theme.surface_hover
            } else {
                theme.surface
            })
            .text_size(px(10.))
            .font_weight(if vol_active {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::NORMAL
            })
            .text_color(if vol_active { theme.text } else { theme.muted })
            .cursor_pointer()
            .hover(move |style| style.bg(theme.surface_hover))
            .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                let next = if !this.settings.chart_show_volume
                    || this.settings.chart_volume_mode == "off"
                {
                    ("overlay", true)
                } else if this.settings.chart_volume_mode == "below" {
                    ("off", false)
                } else {
                    ("below", true)
                };
                this.settings.chart_volume_mode = next.0.to_owned();
                this.settings.chart_show_volume = next.1;
                this.persist_settings();
                cx.notify();
            }))
            .child(vol_label);

        let chart_offset = self.chart_offset;
        let pan_controls = div()
            .flex()
            .flex_row()
            .gap(px(4.))
            .child(
                div()
                    .id("chart-pan-left")
                    .role(Role::Button)
                    .aria_label("Pan older")
                    .flex_none()
                    .px(px(6.))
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
                        let step = (this.effective_chart_limit() / 4).max(5) as isize;
                        this.pan_chart(step, cx);
                    }))
                    .child("‹"),
            )
            .child(
                div()
                    .id("chart-pan-right")
                    .role(Role::Button)
                    .aria_label("Pan newer")
                    .flex_none()
                    .px(px(6.))
                    .py(px(3.))
                    .rounded(theme.r(5.))
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.surface)
                    .text_size(px(11.))
                    .text_color(if chart_offset > 0 {
                        theme.text
                    } else {
                        theme.muted
                    })
                    .cursor_pointer()
                    .hover(move |style| style.bg(theme.surface_hover))
                    .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                        let step = (this.effective_chart_limit() / 4).max(5) as isize;
                        this.pan_chart(-step, cx);
                    }))
                    .child("›"),
            )
            .when(chart_offset > 0, |row| {
                row.child(
                    div()
                        .id("chart-pan-latest")
                        .role(Role::Button)
                        .flex_none()
                        .px(px(7.))
                        .py(px(3.))
                        .rounded(theme.r(5.))
                        .border_1()
                        .border_color(theme.accent)
                        .bg(theme.surface_hover)
                        .text_size(px(10.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.text)
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                            this.chart_offset = 0;
                            cx.notify();
                        }))
                        .child("Latest →"),
                )
            });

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
                    .gap(px(8.))
                    .child(tf_picker)
                    .child(limit_picker)
                    .child(pan_controls)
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

        let total_bars = series.candles.len();
        let visible_len = total_bars.min(active_limit as usize);
        let max_offset = total_bars.saturating_sub(visible_len);
        let effective_offset = self.chart_offset.min(max_offset);
        self.chart_offset = effective_offset;
        let visible_end = total_bars.saturating_sub(effective_offset);
        let visible_start = visible_end.saturating_sub(visible_len);
        let visible_candles: Vec<MarketCandleDto> =
            series.candles[visible_start..visible_end].to_vec();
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

        let is_monthly = series.timeframe == "1M";
        let is_daily_or_above =
            matches!(series.timeframe.as_str(), "1d" | "1D" | "1w" | "1W" | "1M");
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
        let chart_bars = build_chart_bars(&visible_candles, is_daily_or_above, is_monthly);
        // Scale candle band width purely from the zoom level (`active_limit`) so switching
        // between large and small timeframes keeps candle thickness consistent.
        let target_band = (1100.0 / active_limit.max(15) as f32).clamp(3.0, 22.0);
        let main_chart: AnyElement = if is_line_mode {
            LineChart::new(chart_bars.clone())
                .id("market-line-chart")
                .accessibility_label(SharedString::from(label.clone()))
                .x(|bar: &ChartBar| bar.label.clone())
                .y(|bar: &ChartBar| bar.candle.close)
                .stroke(price_color)
                .linear()
                .grid(true)
                .x_axis(true)
                .y_axis(false)
                .tick_margin(tick_margin)
                .appear(false)
                .appear_key(appear_key.clone())
                .into_any_element()
        } else {
            CandlestickChart::new(chart_bars.clone())
                .id("market-candles-chart")
                .accessibility_label(SharedString::from(label.clone()))
                .x(|bar: &ChartBar| bar.label.clone())
                .open(|bar: &ChartBar| bar.candle.open)
                .high(|bar: &ChartBar| bar.candle.high)
                .low(|bar: &ChartBar| bar.candle.low)
                .close(|bar: &ChartBar| bar.candle.close)
                .bullish(theme.success)
                .bearish(theme.danger)
                .max_band_width(px(target_band))
                .tick_margin(tick_margin)
                .appear(false)
                .appear_key(appear_key.clone())
                .into_any_element()
        };

        let axis_height = 400.0_f32;
        let price_range = (series_high - series_low).max(f64::EPSILON);
        let last_ratio = ((series_high - last_close) / price_range).clamp(0.0, 1.0) as f32;
        let last_top = (last_ratio * (axis_height - 24.0)).round();
        let price_axis = div()
            .relative()
            .w(px(88.))
            .flex_none()
            .h(px(axis_height))
            .pl(px(8.))
            .border_l_1()
            .border_color(theme.border.opacity(0.6))
            .text_size(px(10.))
            .child(
                div()
                    .absolute()
                    .top(px(4.))
                    .left(px(8.))
                    .text_color(theme.muted)
                    .child(format_number(Some(series_high))),
            )
            .child(
                div()
                    .absolute()
                    .top(px((axis_height - 16.0) / 2.0))
                    .left(px(8.))
                    .text_color(theme.muted)
                    .child(format_number(Some(mid_price))),
            )
            .child(
                div()
                    .absolute()
                    .bottom(px(20.))
                    .left(px(8.))
                    .text_color(theme.muted)
                    .child(format_number(Some(series_low))),
            )
            .child(
                div()
                    .absolute()
                    .top(px(last_top))
                    .left(px(4.))
                    .px(px(5.))
                    .py(px(1.))
                    .rounded(theme.r(4.))
                    .bg(price_color)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(gpui::white())
                    .child(format_number(Some(last_close))),
            );

        let vol_alpha = if vol_mode == "overlay" { 0.28 } else { 0.65 };
        let bull = theme.success.opacity(vol_alpha);
        let bear = theme.danger.opacity(vol_alpha);
        let mut volume_chart = Some(
            BarChart::new(chart_bars)
                .id("market-volume-chart")
                .accessibility_label("Volume histogram")
                .band(|bar: &ChartBar| bar.label.clone())
                .value(|bar: &ChartBar| bar.candle.volume)
                .fill(move |bar: &ChartBar, _, _, _| {
                    if bar.candle.close >= bar.candle.open {
                        bull
                    } else {
                        bear
                    }
                })
                .label_axis(false)
                .value_axis(false)
                .interactive(vol_mode == "below")
                .tick_margin(tick_margin)
                .appear(false)
                .appear_key(appear_key),
        );

        let plot_pane = div()
            .relative()
            .flex_1()
            .min_w(px(0.))
            .h_full()
            .pr(px(36.))
            .when(vol_mode == "overlay", |pane| {
                pane.child(
                    div()
                        .absolute()
                        .left_0()
                        .right(px(36.))
                        .bottom(px(22.))
                        .h(px(90.))
                        .children(volume_chart.take()),
                )
            })
            .child(main_chart);

        div()
            .id("chart-interactive-area")
            .flex()
            .flex_col()
            .gap(px(8.))
            .w_full()
            .on_scroll(cx.listener(|this, event: &ScrollEvent, _w, cx| {
                let dy = match event.delta {
                    ScrollDelta::Lines(point) => point.y,
                    ScrollDelta::Pixels(point) => point.y.as_f32(),
                };
                if dy.abs() <= 0.01 {
                    return;
                }
                if event.modifiers.control {
                    cx.stop_propagation();
                    this.zoom_chart(dy > 0.0, cx);
                } else if event.modifiers.shift {
                    cx.stop_propagation();
                    let step = (this.effective_chart_limit() / 10).max(2) as isize;
                    this.pan_chart(if dy > 0.0 { step } else { -step }, cx);
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, _w, cx| {
                    this.chart_drag_start = Some((event.position.x.as_f32(), this.chart_offset));
                    cx.notify();
                }),
            )
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _w, cx| {
                let Some((start_x, start_offset)) = this.chart_drag_start else {
                    return;
                };
                let dx = event.position.x.as_f32() - start_x;
                let px_per_bar = (900.0 / this.effective_chart_limit().max(15) as f32).max(4.0);
                let delta_bars = (dx / px_per_bar).round() as isize;
                let total = this
                    .market_candles
                    .as_ref()
                    .map(|s| s.candles.len())
                    .unwrap_or(0);
                let visible = total.min(this.effective_chart_limit() as usize);
                let max_offset = total.saturating_sub(visible);
                let next = if delta_bars >= 0 {
                    start_offset.saturating_add(delta_bars as usize)
                } else {
                    start_offset.saturating_sub(delta_bars.unsigned_abs())
                }
                .min(max_offset);
                if next != this.chart_offset {
                    this.chart_offset = next;
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _w, _cx| {
                    this.chart_drag_start = None;
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _w, _cx| {
                    this.chart_drag_start = None;
                }),
            )
            .child(toolbar)
            .child(ohlcv_strip)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .w_full()
                    .h(px(400.))
                    .child(plot_pane)
                    .child(price_axis),
            )
            .when(vol_mode == "below", |container| {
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
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .w_full()
                                .h(px(92.))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(0.))
                                        .h_full()
                                        .pr(px(36.))
                                        .children(volume_chart.take()),
                                )
                                .child(div().w(px(88.)).flex_none()),
                        ),
                )
            })
            .when(vol_mode != "below", |container| {
                container.child(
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
            })
            .into_any_element()
    }
}

/// Chart wrapper giving every candle a guaranteed-unique X-axis label so
/// `gpui-kit`'s `ScaleBand` never collapses candles from different dates that
/// share the same `%H:%M` clock time.
#[derive(Clone)]
struct ChartBar {
    label: SharedString,
    candle: MarketCandleDto,
}

fn build_chart_bars(
    candles: &[MarketCandleDto],
    is_daily_or_above: bool,
    is_monthly: bool,
) -> Vec<ChartBar> {
    let first_day = candles.first().map(|c| c.open_time.date_naive());
    let spans_multiple_days = candles
        .iter()
        .any(|c| Some(c.open_time.date_naive()) != first_day);
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    candles
        .iter()
        .map(|candle| {
            let base = if is_monthly {
                candle.open_time.format("%Y-%m").to_string()
            } else if is_daily_or_above {
                candle.open_time.format("%m/%d").to_string()
            } else if spans_multiple_days {
                candle.open_time.format("%m/%d %H:%M").to_string()
            } else {
                candle.open_time.format("%H:%M").to_string()
            };
            let mut key = base.clone();
            let mut suffix = 2usize;
            while !seen.insert(key.clone()) {
                key = format!("{base} #{suffix}");
                suffix += 1;
            }
            ChartBar {
                label: SharedString::from(key),
                candle: candle.clone(),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{DateTime, Utc};

    fn sample(ts: &str, close: f64) -> MarketCandleDto {
        MarketCandleDto {
            open_time: DateTime::parse_from_rfc3339(ts)
                .expect("valid ts")
                .with_timezone(&Utc),
            open: close,
            high: close + 1.0,
            low: close - 1.0,
            close,
            volume: 10.0,
        }
    }

    #[test]
    fn chart_bars_keep_multi_day_labels_unique() {
        let bars = build_chart_bars(
            &[
                sample("2026-12-26T06:00:00Z", 100.0),
                sample("2026-12-27T06:00:00Z", 102.0),
            ],
            false,
            false,
        );
        assert_eq!(bars.len(), 2);
        assert_ne!(bars[0].label, bars[1].label);
        assert!(bars[0].label.contains("12/26 06:00"));
        assert!(bars[1].label.contains("12/27 06:00"));
    }

    #[test]
    fn chart_bars_disambiguate_identical_timestamps() {
        let bars = build_chart_bars(
            &[
                sample("2026-12-26T06:00:00Z", 100.0),
                sample("2026-12-26T06:00:00Z", 101.0),
            ],
            false,
            false,
        );
        assert_eq!(bars.len(), 2);
        assert_ne!(bars[0].label, bars[1].label);
    }

    #[test]
    fn chart_bars_format_monthly_labels_as_year_month() {
        let bars = build_chart_bars(
            &[
                sample("2026-11-01T00:00:00Z", 100.0),
                sample("2026-12-01T00:00:00Z", 110.0),
            ],
            true,
            true,
        );
        assert_eq!(bars[0].label.as_ref(), "2026-11");
        assert_eq!(bars[1].label.as_ref(), "2026-12");
    }
}
