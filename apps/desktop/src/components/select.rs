//! Controlled select / combobox with a searchable-looking trigger and dropdown list.

use std::rc::Rc;

use gpui::{
    Anchor, App, ClickEvent, FontWeight, IntoElement, SharedString, Window, anchored, deferred,
    div, point, prelude::*, px,
};

use super::icons::{Icon, icon};
use super::theme::Theme;

#[derive(Clone)]
pub struct SelectOption {
    pub id: SharedString,
    pub label: SharedString,
}

impl SelectOption {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
        }
    }
}

pub type SelectHandler = Rc<dyn Fn(SharedString, &ClickEvent, &mut Window, &mut App)>;

/// Render a select field. The caller owns the open state and selected option id.
#[allow(clippy::too_many_arguments)]
pub fn render(
    id: impl Into<gpui::ElementId>,
    selected_label: Option<SharedString>,
    placeholder: impl Into<SharedString>,
    open: bool,
    options: &[SelectOption],
    theme: &Theme,
    on_toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_select: SelectHandler,
) -> impl IntoElement {
    let theme = *theme;
    let current = selected_label.unwrap_or_else(|| placeholder.into());
    let mut menu = div()
        .id("select-menu")
        .role(gpui::Role::Menu)
        .w(px(220.))
        .max_h(px(200.))
        .overflow_y_scroll()
        .p(px(6.))
        .rounded(theme.r(10.))
        .bg(theme.surface)
        .border_1()
        .border_color(theme.border_strong)
        .when(theme.shadows_enabled, |s| s.shadow_lg())
        .flex()
        .flex_col()
        .gap(px(2.));
    for (index, option) in options.iter().enumerate() {
        let option_id = option.id.clone();
        let on_select = on_select.clone();
        menu = menu.child(
            div()
                .id(("select-option", index))
                .role(gpui::Role::MenuItem)
                .h(px(30.))
                .px(px(10.))
                .rounded(theme.r(6.))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .cursor_pointer()
                .text_size(px(12.))
                .text_color(theme.text)
                .hover(move |style| style.bg(theme.surface_hover))
                .on_click(move |event, window, cx| {
                    on_select(option_id.clone(), event, window, cx);
                })
                .child(option.label.clone()),
        );
    }

    div()
        .id(id)
        .role(gpui::Role::Button)
        .relative()
        .w_full()
        .min_w(px(180.))
        .h(px(34.))
        .px(px(10.))
        .rounded(theme.r(8.))
        .bg(theme.input_bg)
        .border_1()
        .border_color(if open {
            theme.accent
        } else {
            theme.border_strong
        })
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.))
        .cursor_pointer()
        .on_click(on_toggle)
        .child(
            div()
                .min_w(px(0.))
                .flex_1()
                .text_size(px(12.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.text)
                .child(current),
        )
        .child(icon(Icon::ChevronDown, 14., theme.muted))
        .when(open, |el| {
            el.child(
                deferred(
                    anchored()
                        .anchor(Anchor::TopLeft)
                        .offset(point(px(0.), px(4.)))
                        .snap_to_window_with_margin(px(8.))
                        .child(menu),
                )
                .priority(20),
            )
        })
}
