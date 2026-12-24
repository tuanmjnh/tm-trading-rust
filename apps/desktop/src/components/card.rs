use gpui::{Div, FontWeight, SharedString, div, prelude::*, px};

use super::theme::Theme;

pub fn metric(
    title: impl Into<SharedString>,
    value: impl Into<SharedString>,
    detail: impl Into<SharedString>,
    theme: &Theme,
) -> Div {
    div()
        .flex_1()
        .min_w(px(150.))
        .p(px(16.))
        .rounded(theme.r(12.))
        .bg(theme.surface)
        .border_1()
        .border_color(theme.border)
        .shadow_2xs()
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(
            div()
                .text_size(px(11.))
                .text_color(theme.muted)
                .child(title.into()),
        )
        .child(
            div()
                .text_size(px(22.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.text)
                .child(value.into()),
        )
        .child(
            div()
                .text_size(px(10.))
                .text_color(theme.muted)
                .child(detail.into()),
        )
}

pub fn status_row(
    name: impl Into<SharedString>,
    status: impl Into<SharedString>,
    theme: &Theme,
) -> Div {
    div()
        .w_full()
        .px(px(12.))
        .py(px(8.))
        .rounded(theme.r(8.))
        .bg(theme.surface)
        .border_1()
        .border_color(theme.border)
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.))
        .child(
            div()
                .flex_shrink_0()
                .text_size(px(12.))
                .text_color(theme.text)
                .child(name.into()),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .text_right()
                .truncate()
                .text_size(px(11.))
                .text_color(theme.muted)
                .child(status.into()),
        )
}

pub fn info_panel(
    title: impl Into<SharedString>,
    description: impl Into<SharedString>,
    theme: &Theme,
) -> Div {
    div()
        .w_full()
        .flex_1()
        .p(px(16.))
        .rounded(theme.r(12.))
        .bg(theme.surface)
        .border_1()
        .border_color(theme.border)
        .shadow_2xs()
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(
            div()
                .text_size(px(13.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.text)
                .child(title.into()),
        )
        .child(
            div()
                .text_size(px(11.))
                .line_height(px(17.))
                .text_color(theme.muted)
                .child(description.into()),
        )
}
