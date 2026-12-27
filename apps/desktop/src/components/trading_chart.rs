//! High-performance TradingView-style financial chart drawn directly on a GPUI canvas.
//!
//! Avoids string-keyed `ScaleBand` layouts and per-frame allocations: every candle,
//! wick, aligned volume bar, nice price grid tick, live price line, time label, and
//! crosshair pill is computed in `O(visible_bars)` float math straight from the
//! visible `&[MarketCandleDto]` slice.

use std::sync::Arc;

use gpui::{
    AnyElement, Bounds, FontWeight, Hsla, PathBuilder, Point, SharedString, TextRun, Window,
    canvas, fill, point, prelude::*, px, size, white,
};
use tm_trading_contracts::MarketCandleDto;

use super::theme::Theme;

/// Right price axis gutter width in logical pixels.
pub const PRICE_AXIS_W: f32 = 86.0;
/// Bottom time axis gutter height in logical pixels.
pub const TIME_AXIS_H: f32 = 24.0;
/// Breathing room between the latest candle and the right price axis.
pub const RIGHT_PAD_PX: f32 = 44.0;
/// Top/bottom padding inside the price plot area.
const PLOT_TOP_PAD: f32 = 14.0;
const PLOT_BOTTOM_PAD: f32 = 10.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ChartMode {
    Candlestick,
    Line,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum VolumeMode {
    Overlay,
    Below,
    Off,
}

#[derive(Clone)]
pub struct TradingChartConfig {
    pub candles: Arc<[MarketCandleDto]>,
    pub visible_start: usize,
    pub visible_end: usize,
    /// Target visible bar slots (from the zoom level). Keeping `bar_step` locked to this
    /// value prevents candles from stretching fat on sparse higher timeframes (`1w`/`1M`).
    pub target_visible_bars: usize,
    pub mode: ChartMode,
    pub volume_mode: VolumeMode,
    pub timeframe: String,
    pub hover_pos: Option<Point<gpui::Pixels>>,
    pub theme: Theme,
}

/// Computes the hovered visible bar index (0..visible_len) for a local X position
/// inside the plot area, accounting for right-alignment when `visible_len < target_bars`.
pub fn bar_index_at_x(
    local_x: f32,
    plot_w: f32,
    visible_len: usize,
    target_bars: usize,
) -> Option<usize> {
    let slots = target_bars.max(visible_len);
    if visible_len == 0 || slots == 0 || plot_w <= 0.0 || local_x < 0.0 {
        return None;
    }
    let step = plot_w / slots as f32;
    if step <= 0.0 {
        return None;
    }
    let slot_offset = slots.saturating_sub(visible_len);
    let slot = (local_x / step).floor() as isize;
    let idx = slot - slot_offset as isize;
    if idx >= 0 && (idx as usize) < visible_len {
        Some(idx as usize)
    } else {
        None
    }
}

/// Computes a clean TradingView-style price step for roughly `target_ticks` grid lines.
pub fn nice_price_step(range: f64, target_ticks: usize) -> f64 {
    if !range.is_finite() || range <= 0.0 || target_ticks == 0 {
        return 1.0;
    }
    let rough = range / target_ticks as f64;
    let exp = rough.log10().floor();
    let mag = 10.0_f64.powf(exp);
    let norm = rough / mag;
    let nice = if norm <= 1.5 {
        1.0
    } else if norm <= 3.0 {
        2.0
    } else if norm <= 7.0 {
        5.0
    } else {
        10.0
    };
    nice * mag
}

/// Formats price values with adaptive precision matching asset magnitude.
pub fn format_price(value: f64) -> String {
    if !value.is_finite() {
        return "—".to_owned();
    }
    let abs = value.abs();
    if abs >= 1000.0 {
        format!("{value:.2}")
    } else if abs >= 1.0 {
        format!("{value:.4}")
    } else if abs >= 0.01 {
        format!("{value:.5}")
    } else {
        format!("{value:.6}")
    }
}

/// Formats a candle timestamp for the X axis or crosshair pill.
pub fn format_bar_time(candle: &MarketCandleDto, timeframe: &str, multi_day: bool) -> String {
    if timeframe == "1M" {
        candle.open_time.format("%Y-%m").to_string()
    } else if matches!(timeframe, "1d" | "1D" | "1w" | "1W") {
        candle.open_time.format("%m/%d").to_string()
    } else if multi_day {
        candle.open_time.format("%m/%d %H:%M").to_string()
    } else {
        candle.open_time.format("%H:%M").to_string()
    }
}

/// Formats a compact timestamp for the crosshair pill on the time axis.
pub fn format_crosshair_time(candle: &MarketCandleDto, timeframe: &str) -> String {
    if timeframe == "1M" {
        candle.open_time.format("%Y-%m").to_string()
    } else if matches!(timeframe, "1d" | "1D" | "1w" | "1W") {
        candle.open_time.format("%Y-%m-%d").to_string()
    } else {
        candle.open_time.format("%m/%d %H:%M").to_string()
    }
}

fn paint_dashed_hline(
    window: &mut Window,
    x0: f32,
    x1: f32,
    y: f32,
    color: Hsla,
    dash: f32,
    gap: f32,
) {
    let mut x = x0;
    while x < x1 {
        let seg_end = (x + dash).min(x1);
        window.paint_quad(fill(
            Bounds::new(point(px(x), px(y)), size(px(seg_end - x), px(1.))),
            color,
        ));
        x += dash + gap;
    }
}

fn paint_dashed_vline(
    window: &mut Window,
    x: f32,
    y0: f32,
    y1: f32,
    color: Hsla,
    dash: f32,
    gap: f32,
) {
    let mut y = y0;
    while y < y1 {
        let seg_end = (y + dash).min(y1);
        window.paint_quad(fill(
            Bounds::new(point(px(x), px(y)), size(px(1.), px(seg_end - y))),
            color,
        ));
        y += dash + gap;
    }
}

/// Renders the TradingView-style financial chart canvas filling its parent height.
pub fn render(config: TradingChartConfig, height_px: f32) -> AnyElement {
    let canvas_el = canvas(
        |_bounds, _window, _cx| {},
        move |bounds, _state, window, cx| {
            let start = config.visible_start.min(config.candles.len());
            let end = config.visible_end.min(config.candles.len()).max(start);
            let slice = &config.candles[start..end];
            if slice.is_empty() {
                return;
            }

            let theme = config.theme;
            let origin_x = bounds.origin.x.as_f32();
            let origin_y = bounds.origin.y.as_f32();
            let total_w = bounds.size.width.as_f32();
            let total_h = bounds.size.height.as_f32();
            if total_w <= PRICE_AXIS_W + 20.0 || total_h <= TIME_AXIS_H + 40.0 {
                return;
            }

            let plot_left = origin_x;
            let axis_x = origin_x + total_w - PRICE_AXIS_W;
            let full_plot_w = (axis_x - plot_left).max(10.0);
            let candle_plot_w = (full_plot_w - RIGHT_PAD_PX).max(10.0);
            let time_axis_y = origin_y + total_h - TIME_AXIS_H;

            let (price_top, price_bottom, vol_pane_top, vol_pane_bottom) = match config.volume_mode
            {
                VolumeMode::Below => {
                    let chart_area_h = time_axis_y - origin_y;
                    let price_h = (chart_area_h * 0.78).round();
                    let sep_y = origin_y + price_h;
                    (
                        origin_y + PLOT_TOP_PAD,
                        sep_y - PLOT_BOTTOM_PAD,
                        sep_y + 8.0,
                        time_axis_y - 2.0,
                    )
                }
                VolumeMode::Overlay => {
                    let chart_area_h = time_axis_y - origin_y;
                    let vol_h = (chart_area_h * 0.22).round();
                    (
                        origin_y + PLOT_TOP_PAD,
                        time_axis_y - PLOT_BOTTOM_PAD,
                        time_axis_y - vol_h,
                        time_axis_y,
                    )
                }
                VolumeMode::Off => (
                    origin_y + PLOT_TOP_PAD,
                    time_axis_y - PLOT_BOTTOM_PAD,
                    0.0,
                    0.0,
                ),
            };

            let price_h = (price_bottom - price_top).max(20.0);
            let vol_h = (vol_pane_bottom - vol_pane_top).max(0.0);

            // Compute visible high/low/max_volume in one linear pass.
            let mut raw_high = f64::NEG_INFINITY;
            let mut raw_low = f64::INFINITY;
            let mut max_vol = 0.0_f64;
            for c in slice {
                if c.high > raw_high {
                    raw_high = c.high;
                }
                if c.low < raw_low {
                    raw_low = c.low;
                }
                if c.volume > max_vol {
                    max_vol = c.volume;
                }
            }
            if !raw_high.is_finite() || !raw_low.is_finite() {
                return;
            }
            let raw_range = (raw_high - raw_low).max(raw_high.abs() * 0.001).max(1e-6);
            // Add 6% breathing room above/below so wicks never clip against edges.
            let min_price = raw_low - raw_range * 0.06;
            let max_price = raw_high + raw_range * 0.06;
            let price_range = (max_price - min_price).max(1e-6);
            let max_vol = max_vol.max(1e-9);

            let price_to_y = |p: f64| -> f32 {
                let ratio = ((max_price - p) / price_range).clamp(-0.05, 1.05) as f32;
                price_top + ratio * price_h
            };

            let grid_color = theme.border.opacity(0.45);
            let axis_border = theme.border.opacity(0.75);

            // Vertical separator between plot and right price axis.
            window.paint_quad(fill(
                Bounds::new(
                    point(px(axis_x), px(origin_y)),
                    size(px(1.), px(time_axis_y - origin_y)),
                ),
                axis_border,
            ));
            // Horizontal separator above bottom time axis.
            window.paint_quad(fill(
                Bounds::new(
                    point(px(plot_left), px(time_axis_y)),
                    size(px(total_w), px(1.)),
                ),
                axis_border,
            ));
            // Optional separator between price and below-volume pane.
            if config.volume_mode == VolumeMode::Below {
                window.paint_quad(fill(
                    Bounds::new(
                        point(px(plot_left), px(vol_pane_top - 8.0)),
                        size(px(full_plot_w), px(1.)),
                    ),
                    axis_border.opacity(0.6),
                ));
            }

            // Nice horizontal price gridlines + labels on right axis.
            let step = nice_price_step(price_range, 6);
            let first_tick = (min_price / step).ceil() * step;
            let mut tick = first_tick;
            let mut guard = 0usize;
            while tick <= max_price && guard < 16 {
                let y = price_to_y(tick).round();
                if y >= price_top - 2.0 && y <= price_bottom + 2.0 {
                    window.paint_quad(fill(
                        Bounds::new(point(px(plot_left), px(y)), size(px(full_plot_w), px(1.))),
                        grid_color,
                    ));
                    let label = format_price(tick);
                    let font_size = px(10.);
                    let mut font = window.text_style().font();
                    font.weight = FontWeight::NORMAL;
                    let run = TextRun {
                        len: label.len(),
                        font,
                        color: theme.muted,
                        background_color: None,
                        underline: None,
                        strikethrough: None,
                    };
                    let shaped = window.text_system().shape_line(
                        SharedString::from(label),
                        font_size,
                        &[run],
                        None,
                    );
                    let _ = shaped.paint(
                        point(px(axis_x + 8.0), px(y - 6.0)),
                        font_size * 1.25,
                        gpui::TextAlign::Left,
                        None,
                        window,
                        cx,
                    );
                }
                tick += step;
                guard += 1;
            }

            let visible_len = slice.len();
            let slots = config.target_visible_bars.max(visible_len).max(1);
            let slot_offset = slots.saturating_sub(visible_len);
            let bar_step = candle_plot_w / slots as f32;
            let body_w = (bar_step * 0.72).clamp(1.5, 28.0);
            let vol_alpha = match config.volume_mode {
                VolumeMode::Overlay => 0.26,
                VolumeMode::Below => 0.70,
                VolumeMode::Off => 0.0,
            };

            let first_day = slice.first().map(|c| c.open_time.date_naive());
            let multi_day = slice
                .iter()
                .any(|c| Some(c.open_time.date_naive()) != first_day);

            // Adaptive time axis ticks ensuring labels never collide (~110px minimum spacing).
            let label_stride = ((110.0 / bar_step).ceil() as usize).max(1);

            for (i, candle) in slice.iter().enumerate() {
                let cx_pos = plot_left + ((slot_offset + i) as f32 + 0.5) * bar_step;
                let is_up = candle.close >= candle.open;
                let base_color = if is_up { theme.success } else { theme.danger };

                // Aligned volume bar directly beneath the candle wick.
                if config.volume_mode != VolumeMode::Off && vol_h > 2.0 && candle.volume > 0.0 {
                    let v_ratio = (candle.volume / max_vol).clamp(0.0, 1.0) as f32;
                    let bar_h = (v_ratio * vol_h).max(1.0);
                    let v_left = cx_pos - body_w / 2.0;
                    let v_top = vol_pane_bottom - bar_h;
                    window.paint_quad(fill(
                        Bounds::new(
                            point(px(v_left.round()), px(v_top.round())),
                            size(px(body_w.round().max(1.0)), px(bar_h.round().max(1.0))),
                        ),
                        base_color.opacity(vol_alpha),
                    ));
                }

                // Vertical time gridlines + bottom labels.
                if i % label_stride == 0 {
                    window.paint_quad(fill(
                        Bounds::new(
                            point(px(cx_pos.round()), px(origin_y)),
                            size(px(1.), px(time_axis_y - origin_y)),
                        ),
                        grid_color.opacity(0.45),
                    ));
                    let t_label = format_bar_time(candle, &config.timeframe, multi_day);
                    let font_size = px(10.);
                    let mut font = window.text_style().font();
                    font.weight = FontWeight::NORMAL;
                    let run = TextRun {
                        len: t_label.len(),
                        font,
                        color: theme.muted,
                        background_color: None,
                        underline: None,
                        strikethrough: None,
                    };
                    let shaped = window.text_system().shape_line(
                        SharedString::from(t_label),
                        font_size,
                        &[run],
                        None,
                    );
                    let tw = shaped.width.as_f32();
                    let tx = (cx_pos - tw / 2.0).clamp(plot_left + 2.0, axis_x - tw - 2.0);
                    let _ = shaped.paint(
                        point(px(tx), px(time_axis_y + 5.0)),
                        font_size * 1.25,
                        gpui::TextAlign::Left,
                        None,
                        window,
                        cx,
                    );
                }

                if config.mode == ChartMode::Candlestick {
                    // Wick (1px centered exactly on cx_pos).
                    let high_y = price_to_y(candle.high);
                    let low_y = price_to_y(candle.low);
                    let wick_h = (low_y - high_y).max(1.0);
                    let wick_x = cx_pos.round();
                    window.paint_quad(fill(
                        Bounds::new(point(px(wick_x), px(high_y)), size(px(1.), px(wick_h))),
                        base_color,
                    ));

                    // Candle body (at least 1px tall for doji candles).
                    let open_y = price_to_y(candle.open);
                    let close_y = price_to_y(candle.close);
                    let body_top = open_y.min(close_y);
                    let body_h = (open_y - close_y).abs().max(1.5);
                    let body_x = cx_pos - body_w / 2.0;
                    window.paint_quad(fill(
                        Bounds::new(
                            point(px(body_x.round()), px(body_top)),
                            size(px(body_w.round().max(1.5)), px(body_h)),
                        ),
                        base_color,
                    ));
                }
            }

            // Line mode: smooth connected line path + subtle area fill under close curve.
            let last_candle = &slice[visible_len - 1];
            let last_is_up = last_candle.close >= slice[0].open;
            let last_color = if last_is_up {
                theme.success
            } else {
                theme.danger
            };

            if config.mode == ChartMode::Line && visible_len > 1 {
                let mut stroke = PathBuilder::stroke(px(2.0));
                let mut area = PathBuilder::fill();
                for (i, candle) in slice.iter().enumerate() {
                    let x = plot_left + ((slot_offset + i) as f32 + 0.5) * bar_step;
                    let y = price_to_y(candle.close);
                    if i == 0 {
                        stroke.move_to(point(px(x), px(y)));
                        area.move_to(point(px(x), px(price_bottom)));
                        area.line_to(point(px(x), px(y)));
                    } else {
                        stroke.line_to(point(px(x), px(y)));
                        area.line_to(point(px(x), px(y)));
                    }
                    if i == visible_len - 1 {
                        area.line_to(point(px(x), px(price_bottom)));
                        area.close();
                    }
                }
                if let Ok(path) = area.build() {
                    window.paint_path(path, last_color.opacity(0.08));
                }
                if let Ok(path) = stroke.build() {
                    window.paint_path(path, last_color);
                }
            }

            // Dashed current-price reference line + right axis badge.
            let last_y = price_to_y(last_candle.close).round();
            paint_dashed_hline(
                window,
                plot_left,
                axis_x,
                last_y,
                last_color.opacity(0.65),
                4.0,
                4.0,
            );
            paint_axis_pill_cx(
                window,
                cx,
                format_price(last_candle.close),
                axis_x + 4.0,
                last_y,
                last_color,
                white(),
                PRICE_AXIS_W - 10.0,
                false,
            );

            // Live TradingView crosshair snapped to hovered candle + exact cursor Y price.
            if let Some(pos) = config.hover_pos {
                let px_x = pos.x.as_f32();
                let px_y = pos.y.as_f32();
                if px_x >= plot_left && px_x <= axis_x && px_y >= origin_y && px_y <= time_axis_y {
                    let cross_color = theme.muted.opacity(0.75);
                    if let Some(idx) =
                        bar_index_at_x(px_x - plot_left, candle_plot_w, visible_len, slots)
                    {
                        let snap_x =
                            (plot_left + ((slot_offset + idx) as f32 + 0.5) * bar_step).round();
                        paint_dashed_vline(
                            window,
                            snap_x,
                            origin_y,
                            time_axis_y,
                            cross_color,
                            4.0,
                            4.0,
                        );
                        let t_pill = format_crosshair_time(&slice[idx], &config.timeframe);
                        paint_axis_pill_cx(
                            window,
                            cx,
                            t_pill,
                            snap_x,
                            time_axis_y + TIME_AXIS_H / 2.0,
                            theme.text,
                            theme.surface,
                            64.0,
                            true,
                        );
                    }
                    if px_y >= price_top && px_y <= price_bottom {
                        paint_dashed_hline(
                            window,
                            plot_left,
                            axis_x,
                            px_y.round(),
                            cross_color,
                            4.0,
                            4.0,
                        );
                        let hover_ratio = ((px_y - price_top) / price_h).clamp(0.0, 1.0) as f64;
                        let hover_price = max_price - hover_ratio * price_range;
                        paint_axis_pill_cx(
                            window,
                            cx,
                            format_price(hover_price),
                            axis_x + 4.0,
                            px_y.round(),
                            theme.text,
                            theme.surface,
                            PRICE_AXIS_W - 10.0,
                            false,
                        );
                    }
                }
            }
        },
    )
    .size_full();

    gpui::div()
        .w_full()
        .h(px(height_px))
        .child(canvas_el)
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn paint_axis_pill_cx(
    window: &mut Window,
    cx: &mut gpui::App,
    text: String,
    x: f32,
    y: f32,
    bg: Hsla,
    fg: Hsla,
    min_w: f32,
    center_x: bool,
) {
    let font_size_px = 10.0;
    let font_size = px(font_size_px);
    let mut font = window.text_style().font();
    font.weight = FontWeight::SEMIBOLD;
    let run = TextRun {
        len: text.len(),
        font,
        color: fg,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let shaped = window
        .text_system()
        .shape_line(SharedString::from(text), font_size, &[run], None);
    let text_w = shaped.width.as_f32();
    let pad_x = 6.0;
    let pill_w = (text_w + pad_x * 2.0).max(min_w);
    let pill_h = 18.0;
    let pill_x = if center_x { x - pill_w / 2.0 } else { x };
    let pill_y = y - pill_h / 2.0;

    window.paint_quad(gpui::quad(
        Bounds::new(point(px(pill_x), px(pill_y)), size(px(pill_w), px(pill_h))),
        px(4.),
        bg,
        gpui::Edges::all(px(0.)),
        gpui::transparent_black(),
        gpui::BorderStyle::default(),
    ));
    let _ = shaped.paint(
        point(px(pill_x + (pill_w - text_w) / 2.0), px(pill_y + 2.5)),
        font_size * 1.25,
        gpui::TextAlign::Left,
        None,
        window,
        cx,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{DateTime, Utc};

    fn sample(ts: &str) -> MarketCandleDto {
        MarketCandleDto {
            open_time: DateTime::parse_from_rfc3339(ts)
                .expect("valid ts")
                .with_timezone(&Utc),
            open: 100.0,
            high: 105.0,
            low: 95.0,
            close: 102.0,
            volume: 10.0,
        }
    }

    #[test]
    fn nice_price_step_returns_clean_intervals() {
        let s1 = nice_price_step(2600.0, 6);
        assert!((s1 - 500.0).abs() < 1e-6, "got {s1}");
        let s2 = nice_price_step(0.08, 4);
        assert!((s2 - 0.02).abs() < 1e-6, "got {s2}");
    }

    #[test]
    fn format_price_adapts_precision() {
        assert_eq!(format_price(49334.52), "49334.52");
        assert_eq!(format_price(12.34567), "12.3457");
        assert_eq!(format_price(0.123456), "0.12346");
        assert_eq!(format_price(0.00123456), "0.001235");
    }

    #[test]
    fn bar_index_at_x_maps_and_bounds() {
        assert_eq!(bar_index_at_x(-1.0, 100.0, 10, 10), None);
        assert_eq!(bar_index_at_x(0.0, 100.0, 10, 10), Some(0));
        assert_eq!(bar_index_at_x(25.0, 100.0, 10, 10), Some(2));
        assert_eq!(bar_index_at_x(99.9, 100.0, 10, 10), Some(9));
        assert_eq!(bar_index_at_x(105.0, 100.0, 10, 10), None);
        // Right-aligned sparse history: 5 bars inside 10 slots occupy x >= 50.
        assert_eq!(bar_index_at_x(20.0, 100.0, 5, 10), None);
        assert_eq!(bar_index_at_x(55.0, 100.0, 5, 10), Some(0));
        assert_eq!(bar_index_at_x(95.0, 100.0, 5, 10), Some(4));
    }

    #[test]
    fn format_bar_time_handles_monthly_daily_and_intraday() {
        let c = sample("2026-12-27T06:15:00Z");
        assert_eq!(format_bar_time(&c, "1M", true), "2026-12");
        assert_eq!(format_bar_time(&c, "1d", true), "12/27");
        assert_eq!(format_bar_time(&c, "15m", true), "12/27 06:15");
        assert_eq!(format_bar_time(&c, "15m", false), "06:15");
    }
}
