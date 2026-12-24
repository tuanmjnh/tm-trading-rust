//! Reusable grouped sidebar navigation menu supporting Expanded and Rail (icon-only) modes.
//!
//! In **Expanded** mode, items are grouped under subtle headings inside a scrollable container.
//! In **Rail** mode, each group renders as a single centered icon button:
//! - Single-item groups navigate directly on click.
//! - Multi-item groups toggle a solid popover submenu flush against the rail's right edge.
//!   Clicking outside or pressing `Escape` dismisses the popover cleanly.
#![allow(clippy::type_complexity)]

use std::rc::Rc;

use gpui::{
    App, ClickEvent, FontWeight, IntoElement, Role, ScrollHandle, SharedString, Window, anchored,
    deferred, div, point, prelude::*, px,
};

use super::icons::{Icon, icon};
use super::kbd;
use super::theme::{Spacing, Theme};
use super::tooltip;
use super::widgets;

pub struct SidebarItem {
    pub label: SharedString,
    pub icon: Icon,
    pub active: bool,
    pub shortcut: Option<&'static str>,
    pub on_click: Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>,
}

pub struct SidebarGroup {
    pub title: SharedString,
    pub icon: Icon,
    pub active: bool,
    pub items: Vec<SidebarItem>,
}

pub struct SidebarMenuProps {
    pub groups: Vec<SidebarGroup>,
    pub rail: bool,
    pub open_popover_group: Option<usize>,
    pub scroll_handle: ScrollHandle,
    pub on_toggle_group: Rc<dyn Fn(usize, &mut Window, &mut App)>,
    pub on_dismiss_popover: Rc<dyn Fn(&mut Window, &mut App)>,
}

/// Render the grouped navigation menu in either Expanded or Rail mode.
pub fn render(props: SidebarMenuProps, theme: &Theme) -> impl IntoElement {
    let theme = *theme;
    if props.rail {
        let on_toggle_group = props.on_toggle_group;
        let on_dismiss = props.on_dismiss_popover;
        let mut solid_surface = theme.surface;
        solid_surface.a = 1.0;

        div()
            .flex_1()
            .min_h(px(0.))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(6.))
            .p(px(Spacing::SM))
            .children(props.groups.into_iter().enumerate().map(|(g_idx, group)| {
                let group_active = group.active;
                let group_title = group.title;
                let is_single = group.items.len() == 1;
                let popover_open = !is_single && props.open_popover_group == Some(g_idx);
                let toggle_cb = on_toggle_group.clone();
                let dismiss_cb = on_dismiss.clone();

                let mut trigger = div()
                    .id(("nav-rail-group", g_idx))
                    .role(Role::Button)
                    .aria_label(group_title.clone())
                    .aria_selected(group_active || popover_open)
                    .size(px(40.))
                    .rounded(theme.r(8.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .border_1()
                    .when(group_active || popover_open, |style| {
                        style
                            .bg(theme.accent_bg())
                            .border_color(theme.accent.opacity(0.45))
                    })
                    .when(!group_active && !popover_open, |style| {
                        style
                            .border_color(gpui::transparent_black())
                            .hover(move |style| style.bg(theme.surface_hover))
                    })
                    .child(icon(
                        group.icon,
                        16.,
                        if group_active || popover_open {
                            theme.accent
                        } else {
                            theme.muted
                        },
                    ));

                if is_single {
                    let single_click = group.items[0].on_click.clone();
                    trigger = trigger.on_click(move |ev, window, cx| {
                        single_click(ev, window, cx);
                    });
                } else {
                    trigger = trigger.on_click(move |_ev, window, cx| {
                        toggle_cb(g_idx, window, cx);
                    });
                }

                let trigger_el = if popover_open {
                    trigger.into_any_element()
                } else {
                    let tip = if is_single {
                        match group.items[0].shortcut {
                            Some(shortcut) => format!("{} · {}", group.items[0].label, shortcut),
                            None => group.items[0].label.to_string(),
                        }
                    } else {
                        group_title.to_string()
                    };
                    tooltip::attach(trigger, tip).into_any_element()
                };

                let mut wrapper = div()
                    .relative()
                    .w_full()
                    .flex()
                    .justify_center()
                    .child(trigger_el);

                if popover_open {
                    let popover_top = super::titlebar::HEIGHT + Spacing::SM + (g_idx as f32) * 46.;
                    wrapper = wrapper.child(
                        deferred(
                            anchored()
                                .position(point(px(64.), px(popover_top)))
                                .snap_to_window_with_margin(px(8.))
                                .child(
                                    div()
                                        .id(("nav-rail-popover", g_idx))
                                        .occlude()
                                        .w(px(220.))
                                        .p(px(6.))
                                        .rounded(theme.r(10.))
                                        // Force alpha = 1.0 (`opacity(1.0)` only multiplies alpha).
                                        .bg(solid_surface)
                                        .border_1()
                                        .border_color(theme.border_strong)
                                        .when(theme.shadows_enabled, |s| s.shadow_lg())
                                        .on_mouse_down_out(move |_ev, window, cx| {
                                            dismiss_cb(window, cx);
                                        })
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.))
                                        .child(
                                            div()
                                                .px(px(10.))
                                                .py(px(6.))
                                                .text_size(px(11.))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme.muted)
                                                .border_b_1()
                                                .border_color(theme.border)
                                                .mb(px(2.))
                                                .child(group_title),
                                        )
                                        .children(group.items.into_iter().enumerate().map(
                                            |(i_idx, item)| {
                                                let active = item.active;
                                                let click_cb = item.on_click;
                                                div()
                                                    .id(("nav-rail-sub", g_idx * 100 + i_idx))
                                                    .role(Role::Button)
                                                    .aria_selected(active)
                                                    .w_full()
                                                    .h(px(32.))
                                                    .px(px(10.))
                                                    .rounded(theme.r(6.))
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(8.))
                                                    .cursor_pointer()
                                                    .text_size(px(12.))
                                                    .when(active, |s| {
                                                        s.bg(theme.accent_bg())
                                                            .text_color(theme.accent)
                                                            .font_weight(FontWeight::MEDIUM)
                                                    })
                                                    .when(!active, |s| {
                                                        s.text_color(theme.text).hover(move |h| {
                                                            h.bg(theme.surface_hover)
                                                        })
                                                    })
                                                    .child(icon(
                                                        item.icon,
                                                        14.,
                                                        if active {
                                                            theme.accent
                                                        } else {
                                                            theme.muted
                                                        },
                                                    ))
                                                    .child(
                                                        div()
                                                            .flex_1()
                                                            .min_w(px(0.))
                                                            .child(item.label),
                                                    )
                                                    .when_some(
                                                        item.shortcut.filter(|s| !s.is_empty()),
                                                        |el, shortcut| {
                                                            el.child(kbd::badge(shortcut, &theme))
                                                        },
                                                    )
                                                    .on_click(move |ev, window, cx| {
                                                        click_cb(ev, window, cx);
                                                    })
                                            },
                                        )),
                                ),
                        )
                        .with_priority(900),
                    );
                }

                wrapper
            }))
            .into_any_element()
    } else {
        let scroll = props.scroll_handle;
        div()
            .relative()
            .flex_1()
            .min_h(px(0.))
            .w_full()
            .child(
                div()
                    .id("sidebar-nav-scroll")
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&scroll)
                    .flex()
                    .flex_col()
                    .gap(px(14.))
                    .p(px(Spacing::MD))
                    .children(props.groups.into_iter().enumerate().map(|(g_idx, group)| {
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(3.))
                            .child(
                                div()
                                    .px(px(10.))
                                    .pb(px(2.))
                                    .text_size(px(11.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.muted.opacity(0.85))
                                    .child(group.title),
                            )
                            .children(group.items.into_iter().enumerate().map(|(i_idx, item)| {
                                let active = item.active;
                                let click_cb = item.on_click;
                                div()
                                    .id(("nav-item", g_idx * 100 + i_idx))
                                    .role(Role::Button)
                                    .aria_label(item.label.clone())
                                    .aria_selected(active)
                                    .flex()
                                    .items_center()
                                    .gap(px(10.))
                                    .px(px(10.))
                                    .h(px(34.))
                                    .w_full()
                                    .rounded(theme.r(8.))
                                    .border_1()
                                    .cursor_pointer()
                                    .text_size(px(12.))
                                    .when(active, |style| {
                                        style
                                            .bg(theme.accent_soft())
                                            .border_color(theme.border_strong)
                                            .text_color(theme.text)
                                            .font_weight(FontWeight::MEDIUM)
                                    })
                                    .when(!active, |style| {
                                        style
                                            .border_color(gpui::transparent_black())
                                            .text_color(theme.muted)
                                            .hover(move |style| {
                                                style.bg(theme.surface_hover).text_color(theme.text)
                                            })
                                    })
                                    .child(div().flex_none().child(icon(
                                        item.icon,
                                        15.,
                                        if active { theme.accent } else { theme.muted },
                                    )))
                                    .child(
                                        div().flex_1().min_w(px(0.)).truncate().child(item.label),
                                    )
                                    .on_click(move |ev, window, cx| {
                                        click_cb(ev, window, cx);
                                    })
                            }))
                    })),
            )
            .child(widgets::scrollbar_overlay(
                "sidebar-scrollbar",
                scroll,
                theme,
            ))
            .into_any_element()
    }
}
