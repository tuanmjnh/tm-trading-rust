//! Loading spinner adapter over the gpui-kit `Spinner` element.

use gpui::{Hsla, IntoElement};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{Sizable as _, Size};

/// Spinning loader icon tinted with `color`.
pub fn spinner(color: Hsla) -> impl IntoElement {
    Spinner::new().color(color).with_size(Size::Small)
}
