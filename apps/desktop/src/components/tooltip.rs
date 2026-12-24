//! Hover tooltip attachment through the gpui-kit `Tooltip` content view.

use gpui::{Div, SharedString, Stateful, prelude::*};
use gpui_kit::component::tooltip::Tooltip;

/// Attach a hover/focus tooltip to a stateful element.
pub fn attach(element: Stateful<Div>, text: impl Into<SharedString>) -> Stateful<Div> {
    let text: SharedString = text.into();
    element.tooltip(move |window, cx| Tooltip::new(text.clone()).build(window, cx))
}
