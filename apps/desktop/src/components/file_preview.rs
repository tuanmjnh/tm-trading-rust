//! Two-pane file preview: selectable file list plus preview pane.

use std::rc::Rc;

use gpui::{App, ClickEvent, FontWeight, IntoElement, SharedString, Window, div, prelude::*, px};

use super::icons::{Icon, icon};
use super::theme::Theme;
use super::widgets;

#[derive(Clone)]
pub struct FilePreviewItem {
    pub name: SharedString,
    pub kind: SharedString,
    pub content: SharedString,
}

impl FilePreviewItem {
    pub fn new(
        name: impl Into<SharedString>,
        kind: impl Into<SharedString>,
        content: impl Into<SharedString>,
    ) -> Self {
        Self {
            name: name.into(),
            kind: kind.into(),
            content: content.into(),
        }
    }
}

pub type FileSelectHandler = Rc<dyn Fn(usize, &ClickEvent, &mut Window, &mut App)>;

pub fn render(
    items: &[FilePreviewItem],
    selected: usize,
    theme: &Theme,
    on_select: FileSelectHandler,
) -> impl IntoElement {
    let theme = *theme;
    let mut list = div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .w_full()
        .p(px(8.))
        .rounded(theme.r(8.))
        .bg(theme.input_bg)
        .border_1()
        .border_color(theme.border);
    for (index, item) in items.iter().enumerate() {
        let active = index == selected;
        let on_select = on_select.clone();
        list = list.child(
            div()
                .id(("file-preview-item", index))
                .role(gpui::Role::Button)
                .aria_selected(active)
                .flex()
                .items_center()
                .gap(px(8.))
                .px(px(8.))
                .py(px(6.))
                .rounded(theme.r(6.))
                .cursor_pointer()
                .when(active, |s| s.bg(theme.surface_hover))
                .hover(move |style| style.bg(theme.surface_hover))
                .on_click(move |event, window, cx| {
                    on_select(index, event, window, cx);
                })
                .child(icon(
                    if item.kind.as_ref() == "Folder" {
                        Icon::FolderOpen
                    } else {
                        Icon::FileText
                    },
                    14.,
                    if active { theme.accent } else { theme.muted },
                ))
                .child(
                    div()
                        .min_w(px(0.))
                        .flex_1()
                        .text_size(px(11.))
                        .text_color(theme.text)
                        .child(widgets::truncate(&item.name, 24)),
                )
                .child(
                    div()
                        .text_size(px(10.))
                        .text_color(theme.muted)
                        .child(item.kind.clone()),
                ),
        );
    }

    let preview = items.get(selected).map(|item| {
        let content = item.content.clone();
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .flex_1()
            .min_w(px(220.))
            .p(px(10.))
            .rounded(theme.r(8.))
            .bg(theme.input_bg)
            .border_1()
            .border_color(theme.border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.text)
                            .child(item.name.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(theme.muted)
                            .child(item.kind.clone()),
                    ),
            )
            .child(
                div()
                    .font_family("monospace")
                    .text_size(px(11.))
                    .line_height(px(17.))
                    .text_color(theme.text)
                    .child(content),
            )
    });

    div()
        .w_full()
        .flex()
        .flex_row()
        .flex_wrap()
        .gap(px(10.))
        .items_start()
        .child(div().w(px(220.)).min_w(px(180.)).child(list))
        .when_some(preview, |el, preview| el.child(preview))
}
