//! Compact List / Grid view switcher paired with `grid_list`.

use gpui::{App, ClickEvent, IntoElement, Role, Window, div, prelude::*, px};

use super::icons::{Icon, icon};
use super::theme::Theme;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ViewMode {
    #[default]
    List,
    Grid,
}

/// Toggle button pair for switching between `ViewMode::List` and `ViewMode::Grid`.
pub fn render(
    id: &'static str,
    mode: ViewMode,
    theme: &Theme,
    on_change: impl Fn(ViewMode, &mut Window, &mut App) + Clone + 'static,
) -> impl IntoElement {
    let theme = *theme;
    let list_active = mode == ViewMode::List;
    let grid_active = mode == ViewMode::Grid;
    let on_list = on_change.clone();
    let on_grid = on_change;

    div()
        .flex()
        .items_center()
        .p(px(2.))
        .gap(px(2.))
        .rounded(theme.r(8.))
        .border_1()
        .border_color(theme.border_strong)
        .bg(theme.surface)
        .child(
            div()
                .id((id, 0usize))
                .role(Role::Button)
                .aria_label("List view")
                .aria_selected(list_active)
                .size(px(26.))
                .rounded(theme.r(6.))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .when(list_active, |s| s.bg(theme.accent))
                .when(!list_active, |s| {
                    s.hover(move |h| h.bg(theme.surface_hover))
                })
                .on_click(move |_ev: &ClickEvent, window, cx| {
                    on_list(ViewMode::List, window, cx);
                })
                .child(icon(
                    Icon::List,
                    14.,
                    if list_active {
                        theme.on_accent
                    } else {
                        theme.muted
                    },
                )),
        )
        .child(
            div()
                .id((id, 1usize))
                .role(Role::Button)
                .aria_label("Grid view")
                .aria_selected(grid_active)
                .size(px(26.))
                .rounded(theme.r(6.))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .when(grid_active, |s| s.bg(theme.accent))
                .when(!grid_active, |s| {
                    s.hover(move |h| h.bg(theme.surface_hover))
                })
                .on_click(move |_ev: &ClickEvent, window, cx| {
                    on_grid(ViewMode::Grid, window, cx);
                })
                .child(icon(
                    Icon::LayoutGrid,
                    14.,
                    if grid_active {
                        theme.on_accent
                    } else {
                        theme.muted
                    },
                )),
        )
}
