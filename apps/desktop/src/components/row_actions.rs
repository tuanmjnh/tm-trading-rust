//! Compact trailing action bar for rows and cards.

use gpui::{AnyElement, IntoElement, div, prelude::*, px};

use super::theme::Spacing;

/// Horizontal container for icon/action buttons aligned to the end of a row or card.
pub fn bar(actions: impl IntoIterator<Item = AnyElement>) -> impl IntoElement {
    div()
        .flex_none()
        .flex()
        .items_center()
        .justify_end()
        .gap(px(Spacing::XS))
        .children(actions)
}
