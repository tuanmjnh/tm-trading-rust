//! Clickable breadcrumb trail placed above page titles to reflect navigation hierarchy.
#![allow(clippy::type_complexity, clippy::collapsible_if)]

use std::rc::Rc;

use gpui::{
    App, ClickEvent, FontWeight, IntoElement, Role, SharedString, Window, div, prelude::*, px,
};

use super::icons::{Icon, icon};
use super::theme::{Spacing, Theme};

pub struct BreadcrumbItem {
    pub label: SharedString,
    pub on_click: Option<Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>>,
}

impl BreadcrumbItem {
    pub fn label(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            on_click: None,
        }
    }

    pub fn link(
        label: impl Into<SharedString>,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            label: label.into(),
            on_click: Some(Rc::new(on_click)),
        }
    }
}

/// Render a horizontal breadcrumb trail separated by `ChevronRight`.
pub fn render(
    id_prefix: &'static str,
    items: Vec<BreadcrumbItem>,
    theme: &Theme,
) -> impl IntoElement {
    let theme = *theme;
    let last = items.len().saturating_sub(1);
    let mut row = div()
        .w_full()
        .flex()
        .items_center()
        .flex_wrap()
        .gap(px(Spacing::XS));

    for (idx, item) in items.into_iter().enumerate() {
        let is_last = idx == last;
        if idx > 0 {
            row = row.child(icon(Icon::ChevronRight, 12., theme.muted.opacity(0.65)));
        }
        let mut el = div()
            .id((id_prefix, idx))
            .text_size(px(11.))
            .font_weight(if is_last {
                FontWeight::MEDIUM
            } else {
                FontWeight::NORMAL
            })
            .text_color(if is_last { theme.text } else { theme.muted })
            .child(item.label);
        if let Some(cb) = item.on_click {
            if !is_last {
                el = el
                    .role(Role::Button)
                    .cursor_pointer()
                    .hover(move |s| s.text_color(theme.accent))
                    .on_click(move |ev, window, cx| cb(ev, window, cx));
            }
        }
        row = row.child(el);
    }
    row
}
