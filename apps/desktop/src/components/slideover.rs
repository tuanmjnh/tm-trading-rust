use gpui::{
    AnyElement, App, ClickEvent, MouseButton, MouseDownEvent, ScrollHandle, SharedString, Window,
    deferred, div, prelude::*, px, relative,
};

use super::icons::Icon;
use super::overlay;
use super::theme::Theme;
use super::titlebar;
use super::widgets::icon_button;
use crate::i18n::t;
use crate::services::settings::Language;

/// Right-hand floating panel with a scrim below the titlebar. Backdrop click and
/// the header close button call `on_close`; `Escape` is handled by the app shell.
/// Header and optional footer stay fixed while the body scrolls with consistent
/// top and bottom padding from `theme::OVERLAY`.
#[allow(clippy::too_many_arguments)]
pub fn panel(
    theme: &Theme,
    lang: Language,
    title: impl Into<SharedString>,
    subtitle: impl Into<SharedString>,
    on_close: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_backdrop: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    body: impl IntoElement,
    footer: Option<AnyElement>,
    scroll_handle: ScrollHandle,
) -> impl IntoElement {
    let theme = *theme;
    let title: SharedString = title.into();
    let subtitle: SharedString = subtitle.into();
    let mut panel = div()
        .id("app-slideover-panel")
        .role(gpui::Role::Complementary)
        .aria_label(title.clone())
        .w(px(420.))
        .max_w(relative(0.94))
        .h_full()
        .bg(Theme::opaque(theme.panel))
        .border_1()
        .border_color(theme.border_strong)
        .when(theme.shadows_enabled, |s| s.shadow_lg())
        .flex()
        .flex_col()
        .overflow_hidden()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(overlay::header(
            title,
            Some(subtitle),
            &theme,
            icon_button("slideover-close", Icon::X, t(lang, "common.close"), &theme)
                .on_click(on_close),
        ))
        .child(overlay::scroll_body(
            "slideover-body",
            "slideover-scrollbar",
            scroll_handle,
            &theme,
            body,
        ));
    if let Some(footer_el) = footer {
        panel = panel.child(overlay::footer(&theme, footer_el));
    }
    deferred(
        div()
            .id("app-slideover-backdrop")
            .absolute()
            .top(px(titlebar::HEIGHT))
            .left_0()
            .right_0()
            .bottom_0()
            .occlude()
            .flex()
            .justify_end()
            .bg(theme.scrim)
            .on_mouse_down(MouseButton::Left, on_backdrop)
            .child(panel),
    )
    .with_priority(500)
}
