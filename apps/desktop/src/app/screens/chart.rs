use std::sync::Arc;

use gpui::{
    AnyElement, ClickEvent, Context, FontWeight, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Role, ScrollDelta, ScrollEvent, div, prelude::*, px,
};

use super::super::AppView;
use super::super::helpers::*;
use super::super::worker::WorkerCommand;
use crate::components::alert;
use crate::components::dropdown_menu;
use crate::components::empty_state;
use crate::components::icons::Icon;
use crate::components::theme::Theme;
use crate::components::timeframe_bar::{self, CHART_BAR_ITEMS};
use crate::components::trading_chart::{self, ChartMode, TradingChartConfig, VolumeMode};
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
        .clamp(15, 1000);
        if next == current {
            return;
        }
        // Pure in-memory slicing: `worker.rs` always caches up to 1000 bars per symbol/timeframe,
        // so Ctrl+Scroll zooming never fires HTTP requests or blocks the UI thread on disk fsync.
        self.settings.chart_limit = next;
        cx.notify();
    }

    fn maybe_load_older_candles(&mut self) {
        if self.chart_loading_older || self.chart_no_more_history {
            return;
        }
        let Some(series) = self.market_candles.as_ref() else {
            return;
        };
        let total = series.candles.len();
        let visible = total.min(self.effective_chart_limit() as usize);
        // Trigger background fetch once the user scrolls within 30 bars of the oldest cached bar.
        if self.chart_offset + visible + 30 < total {
            return;
        }
        let Some(oldest) = series.candles.first() else {
            return;
        };
        self.chart_loading_older = true;
        let _ = self.cmd_tx.send(WorkerCommand::LoadOlderCandles {
            symbol: series.symbol.clone(),
            timeframe: series.timeframe.clone(),
            before_ms: oldest.open_time.timestamp_millis(),
        });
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
            if delta_bars > 0 {
                self.maybe_load_older_candles();
            }
            cx.notify();
        }
    }

    pub(in crate::app) fn select_chart_symbol(&mut self, symbol: String, cx: &mut Context<Self>) {
        let timeframe = self.effective_chart_timeframe();
        self.chart_symbol = Some(symbol.clone());
        self.chart_offset = 0;
        self.chart_loading_older = false;
        self.chart_no_more_history = false;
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
        self.chart_loading_older = false;
        self.chart_no_more_history = false;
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

    fn select_chart_range(&mut self, timeframe: &'static str, limit: u32, cx: &mut Context<Self>) {
        self.settings.chart_limit = limit.clamp(15, 1000);
        self.select_chart_timeframe(timeframe.to_owned(), cx);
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
            self.settings.chart_limit.clamp(1, 1000)
        }
    }

    /// Candles for the selected symbol, drawn with the chart component that ships
    /// with `gpui-kit`, with TradingView-style timeframe, range, and OHLCV header controls.
    fn market_chart_body(
        &mut self,
        theme: &Theme,
        lang: Language,
        cx: &mut Context<Self>,
    ) -> AnyElement {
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

        let active_range: Option<&str> = if active_tf.eq_ignore_ascii_case("1d") {
            match active_limit {
                180 => Some("6M"),
                365 => Some("1Y"),
                _ => None,
            }
        } else {
            None
        };

        let mut tf_picker = div()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap(px(4.));
        for (index, item) in favorites.iter().enumerate() {
            let is_range = timeframe_bar::range_preset(item).is_some();
            let is_active = if is_range {
                active_range == Some(item.as_str())
            } else {
                active_range.is_none()
                    && (active_tf == *item
                        || (item != "1M" && active_tf.eq_ignore_ascii_case(item)))
            };
            let target = item.clone();
            tf_picker = tf_picker.child(timeframe_bar::pill(
                ("chart-tf", index),
                item.clone(),
                is_active,
                true,
                &theme,
                cx.listener(move |this, _: &ClickEvent, _w, cx| {
                    if let Some((tf, limit)) = timeframe_bar::range_preset(&target) {
                        this.select_chart_range(tf, limit, cx);
                    } else {
                        // Preserve the user's current candle zoom level across timeframe switches.
                        this.select_chart_timeframe(target.clone(), cx);
                    }
                }),
            ));
        }

        let tf_menu_open = self.tf_menu_open;
        let tf_customize = div()
            .relative()
            .flex_none()
            .child(
                div()
                    .id("chart-tf-customize")
                    .role(Role::Button)
                    .aria_label("Customize timeframes")
                    .flex()
                    .items_center()
                    .justify_center()
                    .px(px(5.))
                    .py(px(4.))
                    .rounded(theme.r(5.))
                    .border_1()
                    .border_color(if tf_menu_open {
                        theme.accent
                    } else {
                        theme.border
                    })
                    .bg(if tf_menu_open {
                        theme.surface_hover
                    } else {
                        theme.surface
                    })
                    .cursor_pointer()
                    .hover(move |style| style.bg(theme.surface_hover))
                    .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                        this.tf_menu_open = !this.tf_menu_open;
                        cx.notify();
                    }))
                    .child(crate::components::icons::icon(
                        Icon::ChevronDown,
                        12.,
                        if tf_menu_open {
                            theme.accent
                        } else {
                            theme.muted
                        },
                    )),
            )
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
                for (index, item) in CHART_BAR_ITEMS.into_iter().enumerate() {
                    let is_pinned = favorites.iter().any(|f| f == item);
                    let target = item.to_owned();
                    let label = if is_pinned {
                        format!("✓  {item}")
                    } else {
                        format!("    {item}")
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
                                // Always keep at least one item visible in the quick bar.
                                if next.len() > 1 {
                                    next.remove(pos);
                                }
                            } else {
                                next.push(target.clone());
                                next.sort_by_key(|f| {
                                    CHART_BAR_ITEMS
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
        let latest_button = (chart_offset > 0).then(|| {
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
                .child("Latest →")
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
                    .children(latest_button)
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
        let visible_candles: &[MarketCandleDto] = &series.candles[visible_start..visible_end];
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

        let stale_api_mismatch = active_tf == "1M" && series.timeframe == "1m";
        let ohlcv_label = if let Some(range) = active_range {
            format!("{} · {} ({})", series.symbol, range, series.timeframe)
        } else {
            format!("{} · {}", series.symbol, series.timeframe)
        };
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
                    .child(ohlcv_label),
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

        let chart_mode = if is_line_mode {
            ChartMode::Line
        } else {
            ChartMode::Candlestick
        };
        let chart_vol_mode = match vol_mode {
            "overlay" => VolumeMode::Overlay,
            "below" => VolumeMode::Below,
            _ => VolumeMode::Off,
        };
        let canvas_height = if chart_vol_mode == VolumeMode::Below {
            500.0
        } else {
            440.0
        };
        let candles_arc: Arc<[MarketCandleDto]> = Arc::from(series.candles.into_boxed_slice());
        let chart_view = trading_chart::render(
            TradingChartConfig {
                candles: candles_arc,
                visible_start,
                visible_end,
                target_visible_bars: active_limit as usize,
                mode: chart_mode,
                volume_mode: chart_vol_mode,
                timeframe: series.timeframe,
                hover_pos: self.chart_hover_pos,
                theme,
            },
            canvas_height,
        );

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
                if let Some((start_x, start_offset)) = this.chart_drag_start {
                    let dx = event.position.x.as_f32() - start_x;
                    let px_per_bar =
                        (1100.0 / this.effective_chart_limit().max(15) as f32).max(3.0);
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
                        this.chart_hover_pos = Some(event.position);
                        if delta_bars > 0 {
                            this.maybe_load_older_candles();
                        }
                        cx.notify();
                    }
                } else {
                    this.chart_hover_pos = Some(event.position);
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
                cx.listener(|this, _: &MouseUpEvent, _w, cx| {
                    this.chart_drag_start = None;
                    if this.chart_hover_pos.take().is_some() {
                        cx.notify();
                    }
                }),
            )
            .child(toolbar)
            .when(stale_api_mismatch, |container| {
                container.child(alert::banner(
                    alert::AlertKind::Warning,
                    Some("1M ≠ 1m".into()),
                    "Management API returned 1m instead of 1M — rebuild and restart tm-trading-management-api to enable monthly candles.",
                    &theme,
                ))
            })
            .child(ohlcv_strip)
            .child(chart_view)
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
            .into_any_element()
    }
}
