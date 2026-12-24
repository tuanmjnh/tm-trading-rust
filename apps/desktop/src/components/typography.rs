//! Shared typography helpers for cards, sections, and forms.

use gpui::{FontWeight, IntoElement, SharedString, div, prelude::*, px};

use super::theme::Theme;

pub fn heading(text: impl Into<SharedString>, theme: &Theme) -> impl IntoElement {
    div()
        .w_full()
        .text_size(px(13.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme.text)
        .child(text.into())
}

pub fn caption(text: impl Into<SharedString>, theme: &Theme) -> impl IntoElement {
    div()
        .w_full()
        .text_size(px(11.))
        .line_height(px(16.))
        .text_color(theme.muted)
        .child(text.into())
}

pub fn eyebrow(text: impl Into<SharedString>, theme: &Theme) -> impl IntoElement {
    div()
        .text_size(px(10.))
        .font_weight(FontWeight::BOLD)
        .text_color(theme.muted)
        .child(text.into())
}
