//! Desktop-first hybrid list/grid component inspired by `tm-ui/src/gridlist/GridList.vue`.
//!
//! Renders column-aligned card rows in `ViewMode::List` and a multi-column card
//! grid in `ViewMode::Grid` (no HTML-style `<table>`). Supports sortable headers,
//! row selection + select-all/indeterminate, drag-and-drop reordering, right-click
//! context menu callback, loading skeletons, empty state, and per-row actions.
#![allow(clippy::type_complexity)]

use std::rc::Rc;

use gpui::{
    AnyElement, App, ClickEvent, Context, FontWeight, IntoElement, MouseButton, Pixels, Point,
    Render, Role, SharedString, Window, div, prelude::*, px,
};

use super::empty_state;
use super::icons::{Icon, icon};
use super::theme::{Spacing, Theme};
use super::view_mode_toggle::ViewMode;
use super::widgets;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum SortDirection {
    #[default]
    None,
    Asc,
    Desc,
}

impl SortDirection {
    pub fn next(self) -> Self {
        match self {
            SortDirection::None => SortDirection::Asc,
            SortDirection::Asc => SortDirection::Desc,
            SortDirection::Desc => SortDirection::None,
        }
    }
}

#[derive(Clone)]
pub struct GridDragPayload {
    pub id: SharedString,
    pub label: SharedString,
}

struct GridDragPreview {
    label: SharedString,
    theme: Theme,
}

impl Render for GridDragPreview {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        div()
            .px(px(12.))
            .py(px(6.))
            .rounded(theme.r(8.))
            .bg(theme.surface)
            .border_1()
            .border_color(theme.accent)
            .shadow_lg()
            .flex()
            .items_center()
            .gap(px(6.))
            .child(icon(Icon::GripVertical, 13., theme.accent))
            .child(
                div()
                    .text_size(px(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.text)
                    .child(self.label.clone()),
            )
    }
}

#[derive(Clone)]
pub struct GridColumn {
    pub key: &'static str,
    pub label: SharedString,
    /// Optional fixed width in px; `None` makes the column flexible (`flex_1`).
    pub width: Option<f32>,
    pub sortable: bool,
    pub sort: SortDirection,
}

impl GridColumn {
    pub fn new(key: &'static str, label: impl Into<SharedString>) -> Self {
        Self {
            key,
            label: label.into(),
            width: None,
            sortable: false,
            sort: SortDirection::None,
        }
    }

    pub fn width(mut self, px_width: f32) -> Self {
        self.width = Some(px_width);
        self
    }

    pub fn sortable(mut self, sort: SortDirection) -> Self {
        self.sortable = true;
        self.sort = sort;
        self
    }
}

pub struct GridListItem {
    pub id: SharedString,
    /// Human-readable label shown in the floating drag preview.
    pub drag_label: SharedString,
    pub selected: bool,
    /// Cells aligned with `columns` in `ViewMode::List`.
    pub cells: Vec<AnyElement>,
    /// Card body used in `ViewMode::Grid`.
    pub card: AnyElement,
    /// Optional trailing action elements rendered on the right of a row or bottom of a card.
    pub actions: Option<AnyElement>,
}

pub struct GridListProps {
    pub id_prefix: &'static str,
    pub view_mode: ViewMode,
    pub columns: Vec<GridColumn>,
    pub items: Vec<GridListItem>,
    pub loading: bool,
    pub skeleton_count: usize,
    pub selectable: bool,
    pub draggable: bool,
    pub empty_title: SharedString,
    pub empty_description: SharedString,
    pub grid_columns: usize,
}

impl GridListProps {
    pub fn new(
        id_prefix: &'static str,
        columns: Vec<GridColumn>,
        items: Vec<GridListItem>,
    ) -> Self {
        Self {
            id_prefix,
            view_mode: ViewMode::List,
            columns,
            items,
            loading: false,
            skeleton_count: 4,
            selectable: false,
            draggable: false,
            empty_title: "No items".into(),
            empty_description: "Nothing to display yet.".into(),
            grid_columns: 2,
        }
    }
}

#[derive(Default)]
pub struct GridListCallbacks {
    pub on_sort: Option<Rc<dyn Fn(&'static str, &mut Window, &mut App)>>,
    pub on_toggle_all: Option<Rc<dyn Fn(bool, &mut Window, &mut App)>>,
    pub on_toggle_item: Option<Rc<dyn Fn(SharedString, &mut Window, &mut App)>>,
    /// Called with `(dragged_id, target_id)` when an item is dropped onto another item.
    pub on_reorder: Option<Rc<dyn Fn(SharedString, SharedString, &mut Window, &mut App)>>,
    /// Called with `(item_id, cursor_position)` on right-click.
    pub on_context_menu: Option<Rc<dyn Fn(SharedString, Point<Pixels>, &mut Window, &mut App)>>,
}

/// Move the element matching `dragged_id` to the index of `target_id`.
pub fn reorder_by_id<T>(
    items: &mut Vec<T>,
    dragged_id: &str,
    target_id: &str,
    id_of: impl Fn(&T) -> &str,
) -> bool {
    if dragged_id == target_id {
        return false;
    }
    let Some(from) = items.iter().position(|it| id_of(it) == dragged_id) else {
        return false;
    };
    let Some(to) = items.iter().position(|it| id_of(it) == target_id) else {
        return false;
    };
    let moved = items.remove(from);
    items.insert(to, moved);
    true
}

/// Render a hybrid `GridList`.
pub fn render(
    props: GridListProps,
    theme: &Theme,
    callbacks: GridListCallbacks,
) -> impl IntoElement {
    let theme = *theme;
    let total = props.items.len();
    let selected_count = props.items.iter().filter(|item| item.selected).count();
    let all_selected = total > 0 && selected_count == total;
    let indeterminate = selected_count > 0 && selected_count < total;
    let has_actions = props.items.iter().any(|item| item.actions.is_some());

    let mut root = div().w_full().flex().flex_col().gap(px(Spacing::SM));

    if props.loading && total == 0 {
        if props.view_mode == ViewMode::List {
            for i in 0..props.skeleton_count {
                root = root.child(
                    div()
                        .id((props.id_prefix, i))
                        .w_full()
                        .h(px(52.))
                        .rounded(theme.r(10.))
                        .border_1()
                        .border_color(theme.border)
                        .bg(theme.surface_hover.opacity(0.6)),
                );
            }
        } else {
            let cols = props.grid_columns.max(1);
            let mut row = div().w_full().flex().gap(px(Spacing::MD));
            for i in 0..props.skeleton_count {
                if i > 0 && i % cols == 0 {
                    root = root.child(row);
                    row = div().w_full().flex().gap(px(Spacing::MD));
                }
                row = row.child(
                    div()
                        .id((props.id_prefix, i))
                        .flex_1()
                        .min_w(px(0.))
                        .h(px(124.))
                        .rounded(theme.r(10.))
                        .border_1()
                        .border_color(theme.border)
                        .bg(theme.surface_hover.opacity(0.6)),
                );
            }
            root = root.child(row);
        }
        return root;
    }

    if total == 0 {
        return root.child(empty_state::view(
            Icon::Package,
            props.empty_title,
            props.empty_description,
            None,
            &theme,
        ));
    }

    match props.view_mode {
        ViewMode::List => {
            let mut header = div()
                .w_full()
                .flex()
                .items_center()
                .gap(px(Spacing::SM))
                .px(px(Spacing::MD))
                .py(px(Spacing::SM))
                .border_b_1()
                .border_color(theme.border);

            if props.draggable {
                header = header.child(div().w(px(18.)).flex_none());
            }

            if props.selectable {
                let toggle_all_cb = callbacks.on_toggle_all.clone();
                header = header.child(
                    widgets::checkbox(
                        (props.id_prefix, 9_999usize),
                        all_selected,
                        indeterminate,
                        "Select all",
                        &theme,
                    )
                    .on_click(move |_checked: &bool, window, cx| {
                        if let Some(cb) = &toggle_all_cb {
                            cb(!all_selected, window, cx);
                        }
                    }),
                );
            }

            for (col_idx, col) in props.columns.iter().enumerate() {
                let key = col.key;
                let sort_icon = match col.sort {
                    SortDirection::Asc => Icon::ArrowUp,
                    SortDirection::Desc => Icon::ArrowDown,
                    SortDirection::None => Icon::ArrowUpDown,
                };
                let sort_color = if col.sort == SortDirection::None {
                    theme.muted.opacity(0.6)
                } else {
                    theme.accent
                };
                let mut cell = div()
                    .id((props.id_prefix, 10_000 + col_idx))
                    .min_w(px(0.))
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .text_size(px(11.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.muted);
                cell = match col.width {
                    Some(w) => cell.w(px(w)).flex_none(),
                    None => cell.flex_1(),
                };
                if col.sortable {
                    let on_sort_cb = callbacks.on_sort.clone();
                    cell = cell
                        .role(Role::Button)
                        .cursor_pointer()
                        .hover(move |s| s.text_color(theme.text))
                        .on_click(move |_ev: &ClickEvent, window, cx| {
                            if let Some(cb) = &on_sort_cb {
                                cb(key, window, cx);
                            }
                        })
                        .child(col.label.clone())
                        .child(icon(sort_icon, 12., sort_color));
                } else {
                    cell = cell.child(col.label.clone());
                }
                header = header.child(cell);
            }

            if has_actions {
                header = header.child(div().w(px(88.)).flex_none());
            }
            root = root.child(header);

            for (idx, item) in props.items.into_iter().enumerate() {
                let selected = item.selected;
                let item_id = item.id.clone();
                let drag_label = item.drag_label.clone();
                let mut row = div()
                    .id((props.id_prefix, idx))
                    .w_full()
                    .flex()
                    .items_center()
                    .gap(px(Spacing::SM))
                    .px(px(Spacing::MD))
                    .py(px(10.))
                    .rounded(theme.r(10.))
                    .border_1()
                    .border_color(if selected { theme.accent } else { theme.border })
                    .bg(if selected {
                        theme.accent_soft()
                    } else {
                        theme.surface
                    })
                    .hover(move |s| {
                        s.bg(if selected {
                            theme.accent_bg()
                        } else {
                            theme.surface_hover
                        })
                    });

                if let Some(ctx_cb) = callbacks.on_context_menu.clone() {
                    let ctx_id = item_id.clone();
                    row = row.on_mouse_down(MouseButton::Right, move |ev, window, cx| {
                        cx.stop_propagation();
                        ctx_cb(ctx_id.clone(), ev.position, window, cx);
                    });
                }

                if props.draggable {
                    let target_id = item_id.clone();
                    let reorder_cb = callbacks.on_reorder.clone();
                    row = row
                        .drag_over::<GridDragPayload>(move |style, _, _, _| {
                            style.border_color(theme.accent).bg(theme.accent_soft())
                        })
                        .on_drop(move |payload: &GridDragPayload, window, cx| {
                            if let Some(cb) = &reorder_cb {
                                cb(payload.id.clone(), target_id.clone(), window, cx);
                            }
                        });

                    let payload = GridDragPayload {
                        id: item_id.clone(),
                        label: drag_label,
                    };
                    row = row.child(
                        div()
                            .id((props.id_prefix, 30_000 + idx))
                            .w(px(18.))
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .on_drag(payload, move |payload, _pos, _w, cx| {
                                cx.new(|_| GridDragPreview {
                                    label: payload.label.clone(),
                                    theme,
                                })
                            })
                            .child(icon(Icon::GripVertical, 14., theme.muted)),
                    );
                }

                if props.selectable {
                    let toggle_cb = callbacks.on_toggle_item.clone();
                    let toggle_id = item_id.clone();
                    row = row.child(
                        widgets::checkbox(
                            (props.id_prefix, 20_000 + idx),
                            selected,
                            false,
                            "Select row",
                            &theme,
                        )
                        .on_click(move |_checked: &bool, window, cx| {
                            if let Some(cb) = &toggle_cb {
                                cb(toggle_id.clone(), window, cx);
                            }
                        }),
                    );
                }

                for (col_idx, cell_el) in item.cells.into_iter().enumerate() {
                    let width = props.columns.get(col_idx).and_then(|c| c.width);
                    let mut cell = div().min_w(px(0.)).flex().items_center();
                    cell = match width {
                        Some(w) => cell.w(px(w)).flex_none(),
                        None => cell.flex_1(),
                    };
                    row = row.child(cell.child(cell_el));
                }

                if has_actions {
                    row = row.child(
                        div()
                            .w(px(88.))
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap(px(4.))
                            .children(item.actions),
                    );
                }

                root = root.child(row);
            }
        }
        ViewMode::Grid => {
            let cols = props.grid_columns.max(1);
            let mut row = div().w_full().flex().gap(px(Spacing::MD));
            for (idx, item) in props.items.into_iter().enumerate() {
                if idx > 0 && idx % cols == 0 {
                    root = root.child(row);
                    row = div().w_full().flex().gap(px(Spacing::MD));
                }
                let selected = item.selected;
                let item_id = item.id.clone();
                let drag_label = item.drag_label.clone();
                let mut card = div()
                    .id((props.id_prefix, idx))
                    .flex_1()
                    .min_w(px(0.))
                    .p(px(Spacing::MD))
                    .rounded(theme.r(10.))
                    .border_1()
                    .border_color(if selected { theme.accent } else { theme.border })
                    .bg(if selected {
                        theme.accent_soft()
                    } else {
                        theme.surface
                    })
                    .when(theme.shadows_enabled, |s| s.shadow_sm())
                    .flex()
                    .flex_col()
                    .gap(px(Spacing::SM));

                if let Some(ctx_cb) = callbacks.on_context_menu.clone() {
                    let ctx_id = item_id.clone();
                    card = card.on_mouse_down(MouseButton::Right, move |ev, window, cx| {
                        cx.stop_propagation();
                        ctx_cb(ctx_id.clone(), ev.position, window, cx);
                    });
                }

                if props.draggable {
                    let target_id = item_id.clone();
                    let reorder_cb = callbacks.on_reorder.clone();
                    card = card
                        .drag_over::<GridDragPayload>(move |style, _, _, _| {
                            style.border_color(theme.accent).bg(theme.accent_soft())
                        })
                        .on_drop(move |payload: &GridDragPayload, window, cx| {
                            if let Some(cb) = &reorder_cb {
                                cb(payload.id.clone(), target_id.clone(), window, cx);
                            }
                        });
                }

                if props.selectable || props.draggable {
                    let mut top_bar = div().flex().items_center().justify_between().gap(px(6.));
                    if props.selectable {
                        let toggle_cb = callbacks.on_toggle_item.clone();
                        let toggle_id = item_id.clone();
                        top_bar = top_bar.child(
                            widgets::checkbox(
                                (props.id_prefix, 20_000 + idx),
                                selected,
                                false,
                                "Select item",
                                &theme,
                            )
                            .on_click(
                                move |_checked: &bool, window, cx| {
                                    if let Some(cb) = &toggle_cb {
                                        cb(toggle_id.clone(), window, cx);
                                    }
                                },
                            ),
                        );
                    } else {
                        top_bar = top_bar.child(div());
                    }
                    if props.draggable {
                        let payload = GridDragPayload {
                            id: item_id,
                            label: drag_label,
                        };
                        top_bar = top_bar.child(
                            div()
                                .id((props.id_prefix, 30_000 + idx))
                                .cursor_pointer()
                                .on_drag(payload, move |payload, _pos, _w, cx| {
                                    cx.new(|_| GridDragPreview {
                                        label: payload.label.clone(),
                                        theme,
                                    })
                                })
                                .child(icon(Icon::GripVertical, 14., theme.muted)),
                        );
                    }
                    card = card.child(top_bar);
                }

                card = card.child(item.card);

                if let Some(actions) = item.actions {
                    card = card.child(
                        div()
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap(px(4.))
                            .pt(px(Spacing::XS))
                            .border_t_1()
                            .border_color(theme.border)
                            .child(actions),
                    );
                }

                row = row.child(card);
            }
            let remainder = total % cols;
            if remainder != 0 {
                for _ in remainder..cols {
                    row = row.child(div().flex_1().min_w(px(0.)));
                }
            }
            root = root.child(row);
        }
    }

    root
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sort_direction_cycles_none_asc_desc() {
        assert_eq!(SortDirection::None.next(), SortDirection::Asc);
        assert_eq!(SortDirection::Asc.next(), SortDirection::Desc);
        assert_eq!(SortDirection::Desc.next(), SortDirection::None);
    }

    #[test]
    fn reorder_by_id_moves_item_to_target_position() {
        let mut items = vec!["a", "b", "c", "d"];
        assert!(reorder_by_id(&mut items, "a", "c", |s| s));
        assert_eq!(items, vec!["b", "c", "a", "d"]);
        assert!(reorder_by_id(&mut items, "d", "b", |s| s));
        assert_eq!(items, vec!["d", "b", "c", "a"]);
        assert!(!reorder_by_id(&mut items, "b", "b", |s| s));
    }
}
