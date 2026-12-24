//! Shared sticky-header / scrollable-body / sticky-footer building blocks
//! for modals, slideovers, and dialogs.
//!
//! All spacing comes from `theme::OVERLAY`, and `scroll_body` ALWAYS applies
//! top and bottom padding whether or not a footer is rendered.

use gpui::{AnyElement, FontWeight, IntoElement, ScrollHandle, SharedString, div, prelude::*, px};

use super::theme::{OVERLAY, Theme};
use super::widgets::scrollbar_overlay;

/// Sticky header with title, optional subtitle/description, and right-aligned actions.
pub fn header(
    title: impl Into<SharedString>,
    description: Option<SharedString>,
    theme: &Theme,
    actions: impl IntoElement,
) -> impl IntoElement {
    let title: SharedString = title.into();
    div()
        .flex_none()
        .flex()
        .items_start()
        .justify_between()
        .gap(px(OVERLAY.content_gap))
        .px(px(OVERLAY.panel_px))
        .py(px(OVERLAY.header_py))
        .border_b_1()
        .border_color(theme.border)
        .bg(Theme::opaque(theme.surface))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .min_w(px(0.))
                .flex_1()
                .child(
                    div()
                        .text_size(px(16.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.text)
                        .child(title),
                )
                .when_some(description, |this, desc| {
                    this.child(div().text_size(px(12.)).text_color(theme.muted).child(desc))
                }),
        )
        .child(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(4.))
                .child(actions),
        )
}

/// Scrollable body area that always preserves top and bottom padding from
/// `theme::OVERLAY` even when paired with a sticky footer.
pub fn scroll_body(
    body_id: &'static str,
    scrollbar_id: &'static str,
    scroll_handle: ScrollHandle,
    theme: &Theme,
    content: impl IntoElement,
) -> impl IntoElement {
    let theme = *theme;
    div()
        .relative()
        .flex()
        .flex_col()
        .flex_1()
        .min_h(px(0.))
        .w_full()
        .min_w(px(0.))
        .child(
            div()
                .id(body_id)
                .flex_1()
                .min_h(px(0.))
                .w_full()
                .min_w(px(0.))
                .flex()
                .flex_col()
                .gap(px(OVERLAY.content_gap))
                .overflow_y_scroll()
                .track_scroll(&scroll_handle)
                .px(px(OVERLAY.panel_px))
                .py(px(OVERLAY.body_py))
                .child(content),
        )
        .child(scrollbar_overlay(scrollbar_id, scroll_handle, theme))
}

/// Sticky footer aligned to the end with a top border separating it from the body.
pub fn footer(theme: &Theme, content: AnyElement) -> impl IntoElement {
    div()
        .flex_none()
        .w_full()
        .flex()
        .items_center()
        .justify_end()
        .gap(px(8.))
        .px(px(OVERLAY.panel_px))
        .py(px(OVERLAY.footer_py))
        .border_t_1()
        .border_color(theme.border)
        .bg(Theme::opaque(theme.surface))
        .child(content)
}
