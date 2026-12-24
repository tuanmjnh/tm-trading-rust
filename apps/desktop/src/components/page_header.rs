//! Standardized page header (title, optional subtitle, trailing action bar).

use gpui::{AnyElement, FontWeight, IntoElement, SharedString, div, prelude::*, px};

use super::theme::{Spacing, Theme};

/// Consistent header bar placed at the top of desktop views.
pub fn render(
    title: impl Into<SharedString>,
    subtitle: Option<SharedString>,
    theme: &Theme,
    actions: Option<AnyElement>,
) -> impl IntoElement {
    let title: SharedString = title.into();
    div()
        .w_full()
        .flex()
        .items_start()
        .justify_between()
        .gap(px(Spacing::LG))
        .pb(px(Spacing::MD))
        .border_b_1()
        .border_color(theme.border)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .min_w(px(0.))
                .flex_1()
                .child(
                    div()
                        .truncate()
                        .text_size(px(20.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(theme.text)
                        .child(title),
                )
                .when_some(subtitle, |this, subtitle| {
                    this.child(
                        div()
                            .truncate()
                            .text_size(px(12.))
                            .text_color(theme.muted)
                            .child(subtitle),
                    )
                }),
        )
        .when_some(actions, |this, actions_el| {
            this.child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_end()
                    .gap(px(Spacing::SM))
                    .child(actions_el),
            )
        })
}
