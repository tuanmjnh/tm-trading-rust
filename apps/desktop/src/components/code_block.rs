//! Read-only code block with line numbers and a copy button.

use gpui::{
    App, ClickEvent, ClipboardItem, FontWeight, IntoElement, SharedString, Window, div, prelude::*,
    px,
};

use super::icons::Icon;
use super::theme::Theme;
use super::widgets;

pub fn render(
    title: impl Into<SharedString>,
    language: impl Into<SharedString>,
    code: impl Into<SharedString>,
    theme: &Theme,
) -> impl IntoElement {
    let theme = *theme;
    let title: SharedString = title.into();
    let language: SharedString = language.into();
    let code: SharedString = code.into();
    let code_for_copy = code.clone();

    let mut lines = div().flex().flex_col().gap(px(2.));
    for (index, line) in code.lines().enumerate() {
        lines = lines.child(
            div()
                .flex()
                .items_start()
                .gap(px(10.))
                .child(
                    div()
                        .w(px(26.))
                        .flex_none()
                        .text_size(px(11.))
                        .text_color(theme.muted.opacity(0.7))
                        .child(format!("{}", index + 1)),
                )
                .child(
                    div()
                        .min_w(px(0.))
                        .flex_1()
                        .font_family("monospace")
                        .text_size(px(11.))
                        .line_height(px(16.))
                        .text_color(theme.text)
                        .child(line.to_string()),
                ),
        );
    }

    div()
        .w_full()
        .rounded(theme.r(10.))
        .border_1()
        .border_color(theme.border)
        .bg(theme.input_bg)
        .overflow_hidden()
        .flex()
        .flex_col()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .px(px(10.))
                .py(px(6.))
                .bg(theme.surface_hover)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            div()
                                .text_size(px(11.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.text)
                                .child(title),
                        )
                        .child(
                            div()
                                .px(px(6.))
                                .py(px(1.))
                                .rounded(theme.r(4.))
                                .bg(theme.surface)
                                .text_size(px(10.))
                                .text_color(theme.muted)
                                .child(language),
                        ),
                )
                .child(
                    widgets::icon_button("code-block-copy", Icon::Copy, "Copy code", &theme)
                        .on_click(
                            move |_event: &ClickEvent, _window: &mut Window, cx: &mut App| {
                                cx.write_to_clipboard(ClipboardItem::new_string(
                                    code_for_copy.to_string(),
                                ));
                            },
                        ),
                ),
        )
        .child(div().id("code-block-body").p(px(10.)).child(lines))
}

/// Small helper to copy arbitrary text from a caller-owned button.
pub fn copy_text(cx: &mut App, text: impl Into<String>) {
    cx.write_to_clipboard(ClipboardItem::new_string(text.into()));
}

#[allow(dead_code)]
fn _keep_icon_import() -> Icon {
    Icon::Copy
}
