//! Compact keycap badge for keyboard shortcuts (e.g. `Ctrl+K`, `Ctrl+1`, `Esc`).

use gpui::{IntoElement, SharedString};
use gpui_kit::component::kbd::Kbd;

use super::theme::Theme;

/// Render a keyboard shortcut badge through the gpui-kit `Kbd` element.
pub fn badge(label: impl Into<SharedString>, _theme: &Theme) -> impl IntoElement {
    Kbd::label(label)
}
