//! Multi-column equal-width bento grid container for overview/resource cards.

use gpui::{AnyElement, IntoElement, div, prelude::*, px};

use super::theme::Spacing;

/// Arranges cards into rows of `columns` equal-width flex items, padding the
/// last incomplete row with empty flex spacers so cards never stretch unevenly.
pub fn render(columns: usize, items: Vec<AnyElement>) -> impl IntoElement {
    let cols = columns.max(1);
    let total = items.len();
    let mut root = div().w_full().flex().flex_col().gap(px(Spacing::MD));
    if total == 0 {
        return root;
    }
    let mut row = div().w_full().flex().gap(px(Spacing::MD));
    for (idx, item) in items.into_iter().enumerate() {
        if idx > 0 && idx % cols == 0 {
            root = root.child(row);
            row = div().w_full().flex().gap(px(Spacing::MD));
        }
        row = row.child(div().flex_1().min_w(px(0.)).child(item));
    }
    let remainder = total % cols;
    if remainder != 0 {
        for _ in remainder..cols {
            row = row.child(div().flex_1().min_w(px(0.)));
        }
    }
    root.child(row)
}
