//! Initials avatar badge for account menus, headers, and identity cards.

use gpui::{FontWeight, IntoElement, SharedString, div, prelude::*, px};

use super::theme::Theme;

/// Render a rounded initials avatar tinted with the active accent color.
pub fn initials(text: impl Into<SharedString>, size_px: f32, theme: &Theme) -> impl IntoElement {
    let font_size = (size_px * 0.38).max(9.);
    div()
        .size(px(size_px))
        .flex_none()
        .rounded(theme.r(999.))
        .bg(theme.accent)
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(font_size))
        .font_weight(FontWeight::BOLD)
        .text_color(theme.on_accent)
        .child(text.into())
}
