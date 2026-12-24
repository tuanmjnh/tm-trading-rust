use gpui::{Div, div, prelude::*, px};

use super::theme::Theme;

/// Floating panel container. Insert it as a child of its trigger wrapped in
/// `deferred(anchored().anchor(Anchor::TopLeft).offset(point(px(0.), px(6.))).snap_to_window_with_margin(px(8.)).child(panel))`,
/// and add `.on_mouse_down_out(...)` to close it when clicking elsewhere.
pub fn panel(theme: &Theme) -> Div {
    div()
        .w(px(300.))
        .p(px(14.))
        .rounded(theme.r(12.))
        .bg(theme.surface)
        .border_1()
        .border_color(theme.border_strong)
        .shadow_lg()
        .flex()
        .flex_col()
        .gap(px(8.))
}
