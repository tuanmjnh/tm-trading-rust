//! Reusable square checkbox component styled with semantic `Theme` tokens.

use gpui::{ClickEvent, Div, ElementId, Role, SharedString, Stateful, div, prelude::*, px};

use super::icons::{Icon, icon};
use super::theme::Theme;

/// Renders a clickable square checkbox with an optional label.
pub fn render(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    checked: bool,
    theme: &Theme,
) -> Stateful<Div> {
    let label: SharedString = label.into();
    let box_bg = if checked {
        theme.accent
    } else {
        theme.input_bg
    };
    let box_border = if checked {
        theme.accent
    } else {
        theme.border_strong
    };

    div()
        .id(id)
        .role(Role::CheckBox)
        .aria_label(label.clone())
        .cursor_pointer()
        .flex()
        .items_center()
        .gap(px(8.))
        .py(px(2.))
        .child(
            div()
                .size(px(15.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded(theme.r(3.))
                .bg(box_bg)
                .border_1()
                .border_color(box_border)
                .when(checked, |el| {
                    el.child(icon(Icon::Check, 11., theme.on_accent))
                }),
        )
        .child(
            div()
                .text_size(px(11.))
                .text_color(if checked { theme.text } else { theme.muted })
                .child(label),
        )
}

/// Convenience helper for handling checkbox click events cleanly.
pub fn noop(_: &ClickEvent) {}
