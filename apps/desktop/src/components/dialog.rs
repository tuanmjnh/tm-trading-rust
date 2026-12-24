use std::rc::Rc;

use gpui::{
    App, ClickEvent, MouseButton, MouseDownEvent, SharedString, Window, deferred, div, prelude::*,
    px, relative,
};

use super::icons::Icon;
use super::overlay;
use super::theme::{OVERLAY, Theme};
use super::widgets::{button, danger_button, icon_button, secondary_button};
use crate::i18n::t;
use crate::services::settings::Language;

#[derive(Clone)]
pub struct DialogSpec {
    pub title: SharedString,
    pub body: SharedString,
    pub confirm_label: SharedString,
    pub cancel_label: SharedString,
    pub destructive: bool,
}

/// Full-window modal layer. The backdrop click and the cancel button call
/// `on_close`; `Escape` is bound by the app shell.
#[allow(clippy::too_many_arguments)]
pub fn overlay(
    theme: &Theme,
    lang: Language,
    spec: DialogSpec,
    busy: bool,
    error: Option<SharedString>,
    on_close: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_backdrop: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    on_confirm: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let theme = *theme;
    let spec_for_confirm = spec.clone();
    let on_close = Rc::new(on_close);
    let close_for_header = {
        let on_close = on_close.clone();
        move |event: &ClickEvent, window: &mut Window, cx: &mut App| on_close(event, window, cx)
    };
    let close_for_cancel =
        move |event: &ClickEvent, window: &mut Window, cx: &mut App| on_close(event, window, cx);

    let confirm_label = if busy {
        SharedString::from(t(lang, "common.working"))
    } else {
        spec_for_confirm.confirm_label.clone()
    };
    let confirm_btn = if spec_for_confirm.destructive {
        danger_button("dialog-confirm", confirm_label, &theme)
    } else {
        button("dialog-confirm", confirm_label, &theme)
    }
    .when(!busy, |s| s.on_click(on_confirm))
    .when(busy, |s| s.opacity(0.6));

    deferred(
        div()
            .id("app-dialog-backdrop")
            .role(gpui::Role::Dialog)
            .aria_label(spec.title.clone())
            .absolute()
            .inset_0()
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .bg(theme.scrim)
            .on_mouse_down(MouseButton::Left, on_backdrop)
            .child(
                div()
                    .id("app-dialog-card")
                    .w(px(440.))
                    .max_w(relative(0.92))
                    .rounded(theme.r(14.))
                    .bg(Theme::opaque(theme.surface))
                    .border_1()
                    .border_color(theme.border_strong)
                    .when(theme.shadows_enabled, |s| s.shadow_lg())
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(overlay::header(
                        spec.title.clone(),
                        None,
                        &theme,
                        icon_button("dialog-close", Icon::X, t(lang, "common.close"), &theme)
                            .on_click(close_for_header),
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(OVERLAY.content_gap))
                            .px(px(OVERLAY.panel_px))
                            .py(px(OVERLAY.body_py))
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .line_height(px(18.))
                                    .text_color(theme.muted)
                                    .child(spec.body.clone()),
                            )
                            .when_some(error, |this, error| {
                                this.child(
                                    div()
                                        .p(px(8.))
                                        .rounded(theme.r(8.))
                                        .bg(theme.danger_bg())
                                        .text_color(theme.danger)
                                        .text_size(px(11.))
                                        .child(error),
                                )
                            }),
                    )
                    .child(overlay::footer(
                        &theme,
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                secondary_button(
                                    "dialog-cancel",
                                    spec.cancel_label.clone(),
                                    &theme,
                                )
                                .when(!busy, |s| s.on_click(close_for_cancel)),
                            )
                            .child(confirm_btn)
                            .into_any_element(),
                    )),
            ),
    )
    .with_priority(1000)
}
