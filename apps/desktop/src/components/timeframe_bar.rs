//! Reusable timeframe & pill selector components shared across Chart, Market, and Signals.

use gpui::{ClickEvent, ElementId, FontWeight, Role, SharedString, div, prelude::*, px, white};

use super::theme::Theme;

/// Full list of supported canonical candle timeframes.
/// Note uppercase `M` denotes month (distinct from lowercase `m` minute).
pub const ALL_TIMEFRAMES: [&str; 9] = ["1m", "5m", "15m", "30m", "1h", "4h", "1d", "1w", "1M"];

/// Full list of chart quick-bar items including TradingView-style range presets (`6M`, `1Y`).
pub const CHART_BAR_ITEMS: [&str; 11] = [
    "1m", "5m", "15m", "30m", "1h", "4h", "1d", "1w", "1M", "6M", "1Y",
];

/// Returns the `(candle_timeframe, bar_limit)` backing a range preset, if any.
pub fn range_preset(item: &str) -> Option<(&'static str, u32)> {
    match item {
        "6M" => Some(("1d", 180)),
        "1Y" => Some(("1d", 365)),
        _ => None,
    }
}

/// Default quick-bar timeframes shown before user customization.
pub fn default_favorites() -> Vec<String> {
    ["15m", "1h", "4h", "1d", "1w", "1M", "6M", "1Y"]
        .into_iter()
        .map(str::to_owned)
        .collect()
}

/// Compact pill button used for timeframe, limit, mode, and filter selectors.
///
/// When `accent_fill` is true and `active` is true, renders with solid accent background
/// and white text (matching the active timeframe highlight).
pub fn pill(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    active: bool,
    accent_fill: bool,
    theme: &Theme,
    on_click: impl Fn(&ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> gpui::AnyElement {
    let theme = *theme;
    let bg = if active {
        if accent_fill {
            theme.accent
        } else {
            theme.surface_hover
        }
    } else {
        theme.surface
    };
    let text_color = if active {
        if accent_fill { white() } else { theme.text }
    } else {
        theme.muted
    };
    let border_color = if active { theme.accent } else { theme.border };
    div()
        .id(id)
        .role(Role::Button)
        .flex_none()
        .px(px(7.))
        .py(px(3.))
        .rounded(theme.r(5.))
        .border_1()
        .border_color(border_color)
        .bg(bg)
        .text_size(px(11.))
        .font_weight(if active {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::NORMAL
        })
        .text_color(text_color)
        .cursor_pointer()
        .hover(move |style| {
            if active && accent_fill {
                style
            } else {
                style.bg(theme.surface_hover)
            }
        })
        .on_click(on_click)
        .child(label.into())
        .into_any_element()
}
