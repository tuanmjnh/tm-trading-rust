//! Preset color picker with optional custom accents.

use std::rc::Rc;

use gpui::{
    App, ClickEvent, FontWeight, Hsla, IntoElement, SharedString, Window, div, prelude::*, px,
};

use super::theme::Theme;

pub type ColorSelectHandler = Rc<dyn Fn(usize, &ClickEvent, &mut Window, &mut App)>;

#[derive(Clone, Copy)]
pub struct ColorPreset {
    pub name: &'static str,
    pub color: Hsla,
}

/// Render a grid of preset swatches. The caller owns the selected index.
pub fn render(
    presets: &[ColorPreset],
    selected: usize,
    theme: &Theme,
    on_select: ColorSelectHandler,
) -> impl IntoElement {
    let theme = *theme;
    let selected_label = presets.get(selected).map(|p| p.name).unwrap_or("Custom");
    let mut grid = div().flex().flex_row().flex_wrap().gap(px(8.));
    for (index, preset) in presets.iter().enumerate() {
        let active = index == selected;
        let on_select = on_select.clone();
        grid = grid.child(
            div()
                .id(("color-preset", index))
                .role(gpui::Role::Button)
                .aria_label(preset.name)
                .size(px(28.))
                .rounded(theme.r(999.))
                .bg(preset.color)
                .border_2()
                .border_color(if active { theme.text } else { theme.border })
                .cursor_pointer()
                .when(active, |s| s.opacity(1.))
                .on_click(move |event, window, cx| {
                    on_select(index, event, window, cx);
                }),
        );
    }
    div().flex().flex_col().gap(px(8.)).child(grid).child(
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme.muted)
                    .child("Selected:"),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.text)
                    .child(selected_label.to_string()),
            ),
    )
}

/// Hex string for a preset label fallback.
pub fn swatch_label(name: &SharedString) -> SharedString {
    name.clone()
}
