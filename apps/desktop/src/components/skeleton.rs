//! Loading placeholder adapter over the gpui-kit `Skeleton` element.

use gpui::{IntoElement, Styled, px, relative};
use gpui_kit::component::skeleton::Skeleton;

use super::theme::Theme;

/// Full-width shimmer line. `fraction` (0..=1) sets the visible width.
pub fn line(fraction: f32, height: f32, theme: &Theme) -> impl IntoElement {
    let fraction = if fraction.is_finite() {
        fraction.clamp(0.05, 1.0)
    } else {
        1.0
    };
    Skeleton::new()
        .w(relative(fraction))
        .h(px(height))
        .rounded(theme.r(height / 2.))
}

/// Fixed-size shimmer block, used for card or chart placeholders.
pub fn block(width: f32, height: f32, theme: &Theme) -> impl IntoElement {
    Skeleton::new()
        .w(px(width))
        .h(px(height))
        .rounded(theme.r(6.))
}
