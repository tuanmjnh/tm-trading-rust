//! Reusable form row helpers (switch row, segmented option button, slider row).

use gpui::{App, ElementId, FontWeight, IntoElement, SharedString, Window, div, prelude::*, px};
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};

use super::theme::{Spacing, Theme};
use super::widgets;

/// Two-column row pairing a title + description with a switch control.
pub fn setting_switch_row(
    title: impl Into<SharedString>,
    description: impl Into<SharedString>,
    control: impl IntoElement,
    theme: &Theme,
) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(Spacing::MD))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .min_w(px(0.))
                .flex_1()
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
                        .text_color(theme.muted)
                        .child(description.into()),
                ),
        )
        .child(control)
}

/// Compact selectable button for segmented controls, built on gpui-kit `Button`.
pub fn segment_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    active: bool,
    _theme: &Theme,
) -> Button {
    let button = Button::new(id).small().label(label).aria_selected(active);
    if active {
        button.primary()
    } else {
        button.outline()
    }
}

/// Label + live value readout above a full-width draggable `widgets::slider`.
#[allow(clippy::too_many_arguments)]
pub fn setting_slider_row(
    id: &'static str,
    label: impl Into<SharedString>,
    value_label: impl Into<SharedString>,
    value: f64,
    min: f64,
    max: f64,
    step: f64,
    theme: &Theme,
    on_change: impl Fn(f64, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(4.))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(theme.muted)
                        .child(label.into()),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.text)
                        .child(value_label.into()),
                ),
        )
        .child(widgets::slider(id, value, min, max, step, theme, on_change))
}
