use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    ClickEvent, Entity, FontWeight, Hsla, Image, ImageFormat, ImageSource, MouseButton, div, img,
    prelude::*, px, white,
};

#[cfg(target_os = "windows")]
use gpui::WindowControlArea;

use crate::app::AppView;
use crate::components::icons::{Icon, icon};
use crate::components::theme::Theme;
use crate::components::tooltip;
use crate::i18n::t;
use crate::services::settings::{Language, SidebarMode};

/// Height of the shared custom titlebar.
pub const HEIGHT: f32 = 42.;

/// The application mark, drawn from the same PNG the Windows icon is built from, so the
/// in-app logo cannot drift from the executable icon.
fn brand_logo(theme: &Theme) -> impl IntoElement {
    img(ImageSource::Image(Arc::new(Image {
        format: ImageFormat::Png,
        bytes: include_bytes!("../../assets/app-icon.png").to_vec(),
        // One stable id: the decoder caches the image by id and the mark never changes
        // while the app runs.
        id: 0x544D_4943_4F4E_0001,
    })))
    .flex_none()
    .size(px(24.))
    .rounded(theme.r(6.))
}

fn titlebar_button(
    id: &'static str,
    icon_value: Icon,
    label: &'static str,
    theme: &Theme,
    on_click: impl Fn(&ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> gpui::Stateful<gpui::Div> {
    let theme = *theme;
    div()
        .id(id)
        .role(gpui::Role::Button)
        .aria_label(label)
        .size(px(32.))
        .rounded(theme.r(8.))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(move |style| style.bg(theme.surface_hover))
        .on_mouse_down(MouseButton::Left, |_event, _window, cx| {
            cx.stop_propagation()
        })
        .on_mouse_down(MouseButton::Right, |_event, _window, cx| {
            cx.stop_propagation()
        })
        .on_click(move |event, window, cx| {
            cx.stop_propagation();
            on_click(event, window, cx);
        })
        .child(icon(icon_value, 15., theme.muted))
}

type HoverHandler = Rc<dyn Fn(&bool, &mut gpui::Window, &mut gpui::App)>;

#[allow(clippy::too_many_arguments)]
fn window_control_button(
    id: &'static str,
    icon_value: Icon,
    label: &'static str,
    theme: &Theme,
    close: bool,
    icon_color: Hsla,
    on_hover: Option<HoverHandler>,
    action: impl Fn(&mut gpui::Window) + 'static,
) -> gpui::AnyElement {
    let theme = *theme;
    let hover_bg = if close {
        theme.danger
    } else {
        theme.surface_hover
    };
    let button = div()
        .id(id)
        .role(gpui::Role::Button)
        .aria_label(label)
        .w(px(46.))
        .h_full()
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(move |style| style.bg(hover_bg))
        .on_mouse_down(MouseButton::Left, |_event, _window, cx| {
            cx.stop_propagation()
        })
        .on_click(move |_event, window, cx| {
            cx.stop_propagation();
            action(window);
        })
        .child(icon(icon_value, 14., icon_color));
    match on_hover {
        Some(on_hover) => button
            .on_hover(move |hovered, window, cx| on_hover(hovered, window, cx))
            .into_any_element(),
        None => button.into_any_element(),
    }
}

/// Custom titlebar shared by Windows, macOS and Linux.
#[allow(clippy::too_many_arguments)]
pub fn render(
    app: Entity<AppView>,
    theme: &Theme,
    lang: Language,
    maximized: bool,
    close_hovered: bool,
    page_title: impl Into<gpui::SharedString>,
    sidebar_mode: SidebarMode,
) -> impl IntoElement {
    let theme = *theme;
    let title = t(lang, "title.app");
    let version = format!("v{}", env!("CARGO_PKG_VERSION"));
    let page_title = page_title.into();

    let brand_has_divider = sidebar_mode != SidebarMode::Hidden;
    let mut brand_region = div()
        .flex()
        .flex_none()
        .h_full()
        .items_center()
        .gap(px(10.))
        .when(sidebar_mode == SidebarMode::Expanded, |style| {
            style.w(px(224.)).pl(px(14.)).pr(px(10.))
        })
        .when(sidebar_mode == SidebarMode::Rail, |style| {
            style.w(px(64.)).justify_center().pl(px(0.)).pr(px(0.))
        })
        .when(sidebar_mode == SidebarMode::Hidden, |style| {
            style.pl(px(14.)).pr(px(6.))
        })
        .when(brand_has_divider, |style| {
            style.border_r_1().border_color(theme.border)
        })
        .child(brand_logo(&theme))
        .when(sidebar_mode != SidebarMode::Rail, |style| {
            style.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .child(
                        div()
                            .text_size(px(12.))
                            .line_height(px(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.text)
                            .child(title),
                    )
                    .child(
                        div()
                            .text_size(px(9.))
                            .line_height(px(10.))
                            .text_color(theme.muted.opacity(0.85))
                            .child(version),
                    ),
            )
        });

    let mut drag_region = div()
        .flex()
        .flex_1()
        .min_w(px(0.))
        .h_full()
        .items_center()
        .pl(px(10.))
        .child(
            div()
                .min_w(px(0.))
                .truncate()
                .text_size(px(13.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.text)
                .child(page_title),
        );

    #[cfg(target_os = "windows")]
    {
        brand_region = brand_region.window_control_area(WindowControlArea::Drag);
        drag_region = drag_region.window_control_area(WindowControlArea::Drag);
    }
    #[cfg(not(target_os = "windows"))]
    {
        brand_region = brand_region.on_mouse_down(MouseButton::Left, |_event, window, _cx| {
            window.start_window_move();
        });
        drag_region = drag_region.on_mouse_down(MouseButton::Left, |_event, window, _cx| {
            window.start_window_move();
        });
    }
    #[cfg(target_os = "macos")]
    {
        brand_region = brand_region.pl(px(76.));
    }

    let refresh_label = t(lang, "common.refresh");
    let bell_label = t(lang, "title.notifications");
    let settings_label = t(lang, "title.settings");

    let search_button = tooltip::attach(
        titlebar_button(
            "titlebar-refresh-btn",
            Icon::RefreshCw,
            refresh_label,
            &theme,
            {
                let app = app.clone();
                move |_event, _window, cx| {
                    app.update(cx, |this, cx| this.refresh(cx));
                }
            },
        ),
        refresh_label,
    );
    let bell_button = tooltip::attach(
        titlebar_button(
            "titlebar-notifications-btn",
            Icon::Bell,
            bell_label,
            &theme,
            {
                let app = app.clone();
                move |_event, _window, cx| {
                    app.update(cx, |this, cx| this.open_notifications_slideover(cx));
                }
            },
        ),
        bell_label,
    );
    let settings_button = tooltip::attach(
        titlebar_button(
            "titlebar-settings-btn",
            Icon::Settings,
            settings_label,
            &theme,
            {
                let app = app.clone();
                move |_event, _window, cx| {
                    app.update(cx, |this, cx| this.open_settings_slideover(cx));
                }
            },
        ),
        settings_label,
    );

    let toggle_icon = match sidebar_mode {
        SidebarMode::Expanded => Icon::PanelLeftClose,
        SidebarMode::Rail => Icon::PanelLeft,
        SidebarMode::Hidden => Icon::PanelLeftOpen,
    };
    let toggle_label = t(lang, "title.toggle_sidebar");
    let sidebar_toggle = tooltip::attach(
        titlebar_button("titlebar-sidebar-btn", toggle_icon, toggle_label, &theme, {
            let app = app.clone();
            move |_event, _window, cx| {
                app.update(cx, |this, cx| this.cycle_sidebar_mode(cx));
            }
        }),
        toggle_label,
    );

    let close_icon_color = if close_hovered { white() } else { theme.muted };
    let close_hover: HoverHandler = {
        let app = app.clone();
        Rc::new(move |hovered, _window, cx| {
            let hovered = *hovered;
            app.update(cx, |this, cx| {
                if this.close_hovered != hovered {
                    this.close_hovered = hovered;
                    cx.notify();
                }
            });
        })
    };

    let maximize_icon = if maximized { Icon::Copy } else { Icon::Square };
    let maximize_label = if maximized {
        t(lang, "title.maximize_restore")
    } else {
        t(lang, "title.maximize")
    };

    div()
        .h(px(HEIGHT))
        .w_full()
        .flex_none()
        .flex()
        .items_center()
        .justify_between()
        .bg(theme.surface)
        .border_b_1()
        .border_color(theme.border)
        .text_color(theme.text)
        .child(brand_region)
        .child(div().flex_none().child(sidebar_toggle))
        .child(drag_region)
        .child(
            div()
                .flex()
                .items_center()
                .h_full()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .h_full()
                        .px(px(6.))
                        .child(search_button)
                        .child(bell_button)
                        .child(settings_button),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .h_full()
                        .border_l_1()
                        .border_color(theme.border)
                        .child(window_control_button(
                            "window-minimize",
                            Icon::Minus,
                            t(lang, "title.minimize"),
                            &theme,
                            false,
                            theme.muted,
                            None,
                            |window| window.minimize_window(),
                        ))
                        .child({
                            #[cfg(target_os = "windows")]
                            {
                                // GPUI 0.3 `zoom_window()` only sends `SW_MAXIMIZE` on Windows.
                                // Using `WindowControlArea::Max` lets Windows handle `HTMAXBUTTON`
                                // so maximize/restore toggles natively without unsafe code.
                                div()
                                    .id("window-maximize")
                                    .role(gpui::Role::Button)
                                    .aria_label(maximize_label)
                                    .w(px(46.))
                                    .h_full()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .window_control_area(WindowControlArea::Max)
                                    .hover(move |style| style.bg(theme.surface_hover))
                                    .child(icon(maximize_icon, 14., theme.muted))
                                    .into_any_element()
                            }
                            #[cfg(not(target_os = "windows"))]
                            {
                                window_control_button(
                                    "window-maximize",
                                    maximize_icon,
                                    maximize_label,
                                    &theme,
                                    false,
                                    theme.muted,
                                    None,
                                    |window| window.zoom_window(),
                                )
                            }
                        })
                        .child(window_control_button(
                            "window-close",
                            Icon::X,
                            t(lang, "title.close"),
                            &theme,
                            true,
                            close_icon_color,
                            Some(close_hover),
                            |window| window.remove_window(),
                        )),
                ),
        )
        .into_any_element()
}
