//! Controlled carousel with previous/next buttons and dot indicators.

use std::rc::Rc;

use gpui::{App, ClickEvent, FontWeight, IntoElement, SharedString, Window, div, prelude::*, px};

use super::theme::Theme;

#[derive(Clone)]
pub struct CarouselSlide {
    pub title: SharedString,
    pub body: SharedString,
}

impl CarouselSlide {
    pub fn new(title: impl Into<SharedString>, body: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            body: body.into(),
        }
    }
}

pub type CarouselHandler = Rc<dyn Fn(usize, &ClickEvent, &mut Window, &mut App)>;

pub fn render(
    slides: &[CarouselSlide],
    active: usize,
    theme: &Theme,
    on_change: CarouselHandler,
) -> impl IntoElement {
    let theme = *theme;
    if slides.is_empty() {
        return div().child("No slides");
    }
    let safe_active = active.min(slides.len() - 1);
    let slide = &slides[safe_active];
    let total = slides.len();
    let prev_target = if safe_active == 0 {
        total - 1
    } else {
        safe_active - 1
    };
    let next_target = if safe_active + 1 >= total {
        0
    } else {
        safe_active + 1
    };

    let nav = |id: &'static str, label: &'static str, target: usize| {
        let on_change = on_change.clone();
        div()
            .id(id)
            .role(gpui::Role::Button)
            .size(px(28.))
            .rounded(theme.r(6.))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .bg(theme.surface_hover)
            .text_size(px(15.))
            .text_color(theme.text)
            .hover(move |style| style.bg(theme.border))
            .on_click(move |event, window, cx| {
                on_change(target, event, window, cx);
            })
            .child(label)
    };

    let mut dots = div().flex().items_center().gap(px(6.));
    for index in 0..total {
        let on_change = on_change.clone();
        let active_dot = index == safe_active;
        dots = dots.child(
            div()
                .id(("carousel-dot", index))
                .role(gpui::Role::Button)
                .aria_label(format!("Slide {}", index + 1))
                .h(px(6.))
                .w(if active_dot { px(18.) } else { px(6.) })
                .rounded(theme.r(999.))
                .cursor_pointer()
                .when(active_dot, |s| s.bg(theme.accent))
                .when(!active_dot, |s| s.bg(theme.border_strong))
                .on_click(move |event, window, cx| {
                    on_change(index, event, window, cx);
                }),
        );
    }

    div()
        .w_full()
        .rounded(theme.r(10.))
        .border_1()
        .border_color(theme.border)
        .bg(theme.input_bg)
        .p(px(12.))
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(
                    div()
                        .text_size(px(10.))
                        .text_color(theme.muted)
                        .child(format!("{} / {}", safe_active + 1, total)),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(nav("carousel-prev", "‹", prev_target))
                        .child(nav("carousel-next", "›", next_target)),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.text)
                        .child(slide.title.clone()),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .line_height(px(17.))
                        .text_color(theme.muted)
                        .child(slide.body.clone()),
                ),
        )
        .child(dots)
}
