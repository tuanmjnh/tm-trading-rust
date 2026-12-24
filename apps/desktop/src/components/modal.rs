use std::rc::Rc;

use gpui::{
    App, ClickEvent, MouseButton, MouseDownEvent, ScrollHandle, SharedString, Window, deferred,
    div, prelude::*, px,
};

use super::icons::Icon;
use super::overlay;
use super::theme::Theme;
use super::titlebar;
use super::widgets::{icon_button, secondary_button};
use crate::i18n::t;
use crate::services::settings::Language;

/// Full-window document modal with a sticky header (title, description,
/// fullscreen toggle, close icon button), a scrollable body, and a sticky footer.
#[allow(clippy::too_many_arguments)]
pub fn overlay(
    theme: &Theme,
    lang: Language,
    title: impl Into<SharedString>,
    description: impl Into<SharedString>,
    fullscreen: bool,
    scroll_handle: ScrollHandle,
    body: impl IntoElement,
    on_toggle_fullscreen: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_close: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_backdrop: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let theme = *theme;
    let title: SharedString = title.into();
    let description: SharedString = description.into();
    let on_close = Rc::new(on_close);
    let close_for_header = {
        let on_close = on_close.clone();
        move |event: &ClickEvent, window: &mut Window, cx: &mut App| on_close(event, window, cx)
    };
    let close_for_footer =
        move |event: &ClickEvent, window: &mut Window, cx: &mut App| on_close(event, window, cx);

    let fullscreen_icon = if fullscreen { Icon::Copy } else { Icon::Square };
    let fullscreen_label = if fullscreen {
        t(lang, "doc.exit_fullscreen")
    } else {
        t(lang, "doc.fullscreen")
    };

    let mut card = div()
        .id("app-modal-window")
        .role(gpui::Role::Dialog)
        .aria_label(title.clone())
        .flex()
        .flex_col()
        .overflow_hidden()
        .bg(theme.surface)
        .border_1()
        .border_color(theme.border_strong)
        .when(theme.shadows_enabled, |s| s.shadow_lg())
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());

    card = if fullscreen {
        card.w_full().h_full().rounded(theme.r(10.))
    } else {
        card.w(px(760.))
            .max_w_full()
            .max_h_full()
            .rounded(theme.r(14.))
    };

    card = card
        .child(overlay::header(
            title,
            Some(description),
            &theme,
            div()
                .flex()
                .items_center()
                .gap(px(4.))
                .child(
                    icon_button(
                        "modal-fullscreen-toggle",
                        fullscreen_icon,
                        fullscreen_label,
                        &theme,
                    )
                    .on_click(on_toggle_fullscreen),
                )
                .child(
                    icon_button(
                        "modal-header-close",
                        Icon::X,
                        t(lang, "common.close"),
                        &theme,
                    )
                    .on_click(close_for_header),
                ),
        ))
        .child(overlay::scroll_body(
            "modal-window-body",
            "modal-scrollbar",
            scroll_handle,
            &theme,
            body,
        ))
        .child(overlay::footer(
            &theme,
            secondary_button("modal-footer-close", t(lang, "common.close"), &theme)
                .on_click(close_for_footer)
                .into_any_element(),
        ));

    deferred(
        div()
            .id("app-modal-backdrop")
            .absolute()
            .top(px(titlebar::HEIGHT))
            .left_0()
            .right_0()
            .bottom_0()
            .p(px(12.))
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .bg(theme.scrim)
            .on_mouse_down(MouseButton::Left, on_backdrop)
            .child(card),
    )
    .with_priority(1000)
}
