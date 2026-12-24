//! Hierarchical tree menu with expand/collapse, active selection, right-click
//! context menu callback, and drag-and-drop reordering / reparenting.
#![allow(clippy::type_complexity)]

use std::collections::HashSet;
use std::rc::Rc;

use gpui::{
    App, ClickEvent, Context, FontWeight, IntoElement, MouseButton, Pixels, Point, Render, Role,
    SharedString, Window, div, prelude::*, px,
};

use super::icons::{Icon, icon};
use super::theme::{Spacing, Theme};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeNode {
    pub id: String,
    pub label: String,
    pub icon: Option<Icon>,
    pub children: Vec<TreeNode>,
}

impl TreeNode {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            children: Vec::new(),
        }
    }

    pub fn icon(mut self, icon_value: Icon) -> Self {
        self.icon = Some(icon_value);
        self
    }

    pub fn children(mut self, children: Vec<TreeNode>) -> Self {
        self.children = children;
        self
    }
}

#[derive(Clone)]
pub struct TreeDragPayload {
    pub id: String,
    pub label: String,
}

struct TreeDragPreview {
    label: String,
    theme: Theme,
}

impl Render for TreeDragPreview {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        div()
            .px(px(10.))
            .py(px(5.))
            .rounded(theme.r(6.))
            .bg(theme.surface)
            .border_1()
            .border_color(theme.accent)
            .shadow_lg()
            .flex()
            .items_center()
            .gap(px(6.))
            .child(icon(Icon::GripVertical, 12., theme.accent))
            .child(
                div()
                    .text_size(px(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.text)
                    .child(self.label.clone()),
            )
    }
}

fn contains_id(node: &TreeNode, target_id: &str) -> bool {
    node.id == target_id || node.children.iter().any(|c| contains_id(c, target_id))
}

fn remove_node(nodes: &mut Vec<TreeNode>, target_id: &str) -> Option<TreeNode> {
    if let Some(pos) = nodes.iter().position(|n| n.id == target_id) {
        return Some(nodes.remove(pos));
    }
    for node in nodes.iter_mut() {
        if let Some(found) = remove_node(&mut node.children, target_id) {
            return Some(found);
        }
    }
    None
}

fn insert_relative(
    nodes: &mut Vec<TreeNode>,
    target_id: &str,
    moving: TreeNode,
) -> Option<TreeNode> {
    if let Some(pos) = nodes.iter().position(|n| n.id == target_id) {
        nodes.insert(pos, moving);
        return None;
    }
    let mut pending = Some(moving);
    for node in nodes.iter_mut() {
        if let Some(m) = pending.take() {
            pending = insert_relative(&mut node.children, target_id, m);
        }
        pending.as_ref()?;
    }
    pending
}

fn insert_as_child(nodes: &mut [TreeNode], target_id: &str, moving: TreeNode) -> Option<TreeNode> {
    let mut pending = Some(moving);
    for node in nodes.iter_mut() {
        if node.id == target_id {
            if let Some(m) = pending.take() {
                node.children.push(m);
            }
            return None;
        }
        if let Some(m) = pending.take() {
            pending = insert_as_child(&mut node.children, target_id, m);
        }
        pending.as_ref()?;
    }
    pending
}

fn node_contains_descendant(nodes: &[TreeNode], root_id: &str, target_id: &str) -> bool {
    for node in nodes {
        if node.id == root_id {
            return contains_id(node, target_id);
        }
        if node_contains_descendant(&node.children, root_id, target_id) {
            return true;
        }
    }
    false
}

/// Move `dragged_id` either directly before `target_id` (reorder) or as a
/// child of `target_id` (reparent). Refuses no-ops and cycles (dropping a node
/// into itself or one of its own descendants) without mutating the tree.
pub fn move_node(
    roots: &mut Vec<TreeNode>,
    dragged_id: &str,
    target_id: &str,
    as_child: bool,
) -> bool {
    if dragged_id == target_id || node_contains_descendant(roots, dragged_id, target_id) {
        return false;
    }
    let Some(moving) = remove_node(roots, dragged_id) else {
        return false;
    };
    let leftover = if as_child {
        insert_as_child(roots, target_id, moving)
    } else {
        insert_relative(roots, target_id, moving)
    };
    if let Some(m) = leftover {
        roots.push(m);
        return false;
    }
    true
}

#[derive(Default)]
pub struct TreeMenuCallbacks {
    pub on_select: Option<Rc<dyn Fn(String, &mut Window, &mut App)>>,
    pub on_toggle_expand: Option<Rc<dyn Fn(String, &mut Window, &mut App)>>,
    /// Called with `(dragged_id, target_id)` on drop.
    pub on_move: Option<Rc<dyn Fn(String, String, &mut Window, &mut App)>>,
    /// Called with `(node_id, cursor_position)` on right-click.
    pub on_context_menu: Option<Rc<dyn Fn(String, Point<Pixels>, &mut Window, &mut App)>>,
}

/// Render a recursive tree menu with optional drag-and-drop reorder.
#[allow(clippy::too_many_arguments)]
pub fn render(
    id_prefix: &'static str,
    nodes: &[TreeNode],
    expanded: &HashSet<String>,
    selected_id: Option<&str>,
    draggable: bool,
    theme: &Theme,
    callbacks: TreeMenuCallbacks,
) -> impl IntoElement {
    let mut counter = 0usize;
    let mut root = div().w_full().flex().flex_col().gap(px(2.));
    for node in nodes {
        root = root.child(render_node(
            id_prefix,
            node,
            0,
            expanded,
            selected_id,
            draggable,
            theme,
            &callbacks,
            &mut counter,
        ));
    }
    root
}

#[allow(clippy::too_many_arguments)]
fn render_node(
    id_prefix: &'static str,
    node: &TreeNode,
    depth: usize,
    expanded: &HashSet<String>,
    selected_id: Option<&str>,
    draggable: bool,
    theme: &Theme,
    callbacks: &TreeMenuCallbacks,
    counter: &mut usize,
) -> gpui::AnyElement {
    let theme_val = *theme;
    let idx = *counter;
    *counter += 1;

    let has_children = !node.children.is_empty();
    let is_expanded = expanded.contains(&node.id);
    let is_selected = selected_id == Some(node.id.as_str());
    let indent = (depth as f32) * 18. + 8.;

    let node_id = node.id.clone();
    let node_label = node.label.clone();

    let mut row = div()
        .id((id_prefix, idx))
        .role(Role::Button)
        .aria_selected(is_selected)
        .w_full()
        .flex()
        .items_center()
        .gap(px(Spacing::XS))
        .pl(px(indent))
        .pr(px(Spacing::SM))
        .py(px(6.))
        .rounded(theme_val.r(6.))
        .border_1()
        .border_color(if is_selected {
            theme_val.accent
        } else {
            gpui::transparent_black()
        })
        .bg(if is_selected {
            theme_val.accent_soft()
        } else {
            gpui::transparent_black()
        })
        .cursor_pointer()
        .hover(move |s| {
            if is_selected {
                s.bg(theme_val.accent_bg())
            } else {
                s.bg(theme_val.surface_hover)
            }
        });

    if let Some(select_cb) = callbacks.on_select.clone() {
        let sel_id = node_id.clone();
        row = row.on_click(move |_ev: &ClickEvent, window, cx| {
            select_cb(sel_id.clone(), window, cx);
        });
    }

    if let Some(ctx_cb) = callbacks.on_context_menu.clone() {
        let ctx_id = node_id.clone();
        row = row.on_mouse_down(MouseButton::Right, move |ev, window, cx| {
            cx.stop_propagation();
            ctx_cb(ctx_id.clone(), ev.position, window, cx);
        });
    }

    if draggable {
        let target_id = node_id.clone();
        let move_cb = callbacks.on_move.clone();
        row = row
            .drag_over::<TreeDragPayload>(move |style, _, _, _| {
                style
                    .border_color(theme_val.accent)
                    .bg(theme_val.accent_soft())
            })
            .on_drop(move |payload: &TreeDragPayload, window, cx| {
                if let Some(cb) = &move_cb {
                    cb(payload.id.clone(), target_id.clone(), window, cx);
                }
            });

        let payload = TreeDragPayload {
            id: node_id.clone(),
            label: node_label.clone(),
        };
        row = row.child(
            div()
                .id((id_prefix, 40_000 + idx))
                .w(px(14.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .on_drag(payload, move |payload, _pos, _w, cx| {
                    cx.new(|_| TreeDragPreview {
                        label: payload.label.clone(),
                        theme: theme_val,
                    })
                })
                .child(icon(Icon::GripVertical, 12., theme_val.muted.opacity(0.8))),
        );
    }

    if has_children {
        let toggle_cb = callbacks.on_toggle_expand.clone();
        let toggle_id = node_id.clone();
        let chevron = if is_expanded {
            Icon::ChevronDown
        } else {
            Icon::ChevronRight
        };
        row = row.child(
            div()
                .id((id_prefix, 50_000 + idx))
                .size(px(18.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded(theme_val.r(4.))
                .hover(move |s| s.bg(theme_val.surface_hover))
                .on_click(move |_ev: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    if let Some(cb) = &toggle_cb {
                        cb(toggle_id.clone(), window, cx);
                    }
                })
                .child(icon(chevron, 13., theme_val.muted)),
        );
    } else {
        row = row.child(div().w(px(18.)).flex_none());
    }

    if let Some(icon_val) = node.icon {
        row = row.child(icon(
            icon_val,
            14.,
            if is_selected {
                theme_val.accent
            } else {
                theme_val.muted
            },
        ));
    }

    row = row.child(
        div()
            .flex_1()
            .min_w(px(0.))
            .text_size(px(12.))
            .font_weight(if is_selected {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::MEDIUM
            })
            .text_color(if is_selected {
                theme_val.text
            } else {
                theme_val.muted
            })
            .child(SharedString::from(node_label)),
    );

    let mut wrapper = div().w_full().flex().flex_col().gap(px(2.)).child(row);
    if has_children && is_expanded {
        for child in &node.children {
            wrapper = wrapper.child(render_node(
                id_prefix,
                child,
                depth + 1,
                expanded,
                selected_id,
                draggable,
                theme,
                callbacks,
                counter,
            ));
        }
    }
    wrapper.into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_tree() -> Vec<TreeNode> {
        vec![
            TreeNode::new("src", "src").children(vec![
                TreeNode::new("components", "components")
                    .children(vec![TreeNode::new("modal", "modal.rs")]),
                TreeNode::new("app", "app.rs"),
            ]),
            TreeNode::new("docs", "docs"),
        ]
    }

    #[test]
    fn move_node_reorders_and_reparents() {
        let mut tree = sample_tree();
        assert!(move_node(&mut tree, "docs", "src", false));
        assert_eq!(tree[0].id, "docs");
        assert_eq!(tree[1].id, "src");

        assert!(move_node(&mut tree, "app", "docs", true));
        assert_eq!(tree[0].children.len(), 1);
        assert_eq!(tree[0].children[0].id, "app");
    }

    #[test]
    fn move_node_rejects_self_and_descendant_cycles() {
        let mut tree = sample_tree();
        assert!(!move_node(&mut tree, "src", "src", false));
        assert!(!move_node(&mut tree, "src", "modal", true));
        assert!(contains_id(&tree[0], "modal"));
    }
}
