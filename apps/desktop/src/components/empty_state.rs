//! Reusable empty and error state placeholders for lists and views.

use gpui::{AnyElement, FontWeight, IntoElement, SharedString, div, prelude::*, px};

use super::icons::{Icon, icon};
use super::theme::{Spacing, Theme};

/// Centered empty/error state with icon badge, title, description, and optional action.
pub fn view(
    icon_value: Icon,
    title: impl Into<SharedString>,
    description: impl Into<SharedString>,
    action: Option<AnyElement>,
    theme: &Theme,
) -> impl IntoElement {
    let title: SharedString = title.into();
    let description: SharedString = description.into();
    div()
        .w_full()
        .py(px(Spacing::XXL))
        .px(px(Spacing::LG))
        .rounded(theme.r(10.))
        .border_1()
        .border_color(theme.border)
        .bg(theme.surface)
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(Spacing::SM))
        .child(
            div()
                .size(px(40.))
                .rounded(theme.r(999.))
                .bg(theme.surface_hover)
                .flex()
                .items_center()
                .justify_center()
                .child(icon(icon_value, 18., theme.muted)),
        )
        .child(
            div()
                .text_size(px(13.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.text)
                .child(title),
        )
        .child(
            div()
                .max_w(px(360.))
                .text_size(px(12.))
                .line_height(px(17.))
                .text_color(theme.muted)
                .child(description),
        )
        .when_some(action, |this, action_el| {
            this.child(div().pt(px(Spacing::XS)).child(action_el))
        })
}
