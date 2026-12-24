//! Application bottom status bar showing live status and connection hint.

use gpui::{IntoElement, SharedString, div, prelude::*, px};

use crate::components::theme::Theme;
use crate::components::widgets;

pub fn render(
    height: f32,
    status_line: impl Into<SharedString>,
    storage_hint: impl Into<SharedString>,
    theme: &Theme,
) -> impl IntoElement {
    let hint = storage_hint.into();
    div()
        .h(px(height))
        .flex_none()
        .px(px(16.))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(16.))
        .bg(theme.panel)
        .border_t_1()
        .border_color(theme.border)
        .text_size(px(10.))
        .text_color(theme.muted)
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .truncate()
                .child(status_line.into()),
        )
        .child(
            div()
                .flex_none()
                .max_w(px(420.))
                .truncate()
                .child(widgets::truncate(&hint, 72)),
        )
}
