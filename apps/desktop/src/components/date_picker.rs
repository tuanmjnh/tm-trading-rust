//! Controlled month calendar / date picker.

use std::rc::Rc;

use gpui::{App, ClickEvent, FontWeight, IntoElement, SharedString, Window, div, prelude::*, px};

use super::theme::Theme;

pub type DateSelectHandler = Rc<dyn Fn(u32, &ClickEvent, &mut Window, &mut App)>;

fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

pub fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => 30,
    }
}

/// Monday-based weekday index (Monday = 0) for the first day of the month.
fn first_weekday_monday(year: i32, month: u32) -> usize {
    let (y, m) = if month < 3 {
        (year - 1, month + 12)
    } else {
        (year, month)
    };
    let k = y % 100;
    let j = y / 100;
    let h = (1 + (13 * (m as i32 + 1)) / 5 + k + k / 4 + j / 4 + 5 * j).rem_euclid(7);
    ((h + 5) % 7) as usize
}

#[allow(clippy::too_many_arguments)]
pub fn render(
    month_label: impl Into<SharedString>,
    year: i32,
    month: u32,
    selected_day: Option<u32>,
    theme: &Theme,
    on_prev: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_next: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_select: DateSelectHandler,
) -> impl IntoElement {
    let theme = *theme;
    let month_label: SharedString = month_label.into();
    let nav_btn = |id: &'static str, label: &'static str| {
        div()
            .id(id)
            .role(gpui::Role::Button)
            .size(px(26.))
            .rounded(theme.r(6.))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .bg(theme.surface_hover)
            .text_size(px(14.))
            .text_color(theme.text)
            .hover(move |style| style.bg(theme.border))
            .child(label)
    };

    let mut cells: Vec<Option<u32>> = vec![None; first_weekday_monday(year, month)];
    for day in 1..=days_in_month(year, month) {
        cells.push(Some(day));
    }
    while !cells.len().is_multiple_of(7) {
        cells.push(None);
    }

    let mut grid = div().flex().flex_col().gap(px(2.));
    for week in cells.chunks(7) {
        let mut row = div().flex().items_center().gap(px(2.));
        for cell in week.iter().copied() {
            let cell_el = match cell {
                Some(day) => {
                    let selected = selected_day == Some(day);
                    let on_select = on_select.clone();
                    div()
                        .id(("date-cell", day))
                        .role(gpui::Role::Button)
                        .aria_selected(selected)
                        .size(px(30.))
                        .rounded(theme.r(6.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .text_size(px(11.))
                        .font_weight(if selected {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::NORMAL
                        })
                        .text_color(if selected {
                            theme.on_accent
                        } else {
                            theme.text
                        })
                        .when(selected, |s| s.bg(theme.accent))
                        .when(!selected, |s| {
                            s.hover(move |style| style.bg(theme.surface_hover))
                        })
                        .on_click(move |event, window, cx| {
                            on_select(day, event, window, cx);
                        })
                        .child(day.to_string())
                        .into_any_element()
                }
                None => div().size(px(30.)).into_any_element(),
            };
            row = row.child(cell_el);
        }
        grid = grid.child(row);
    }

    div()
        .w(px(240.))
        .p(px(10.))
        .rounded(theme.r(10.))
        .bg(theme.surface)
        .border_1()
        .border_color(theme.border_strong)
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(nav_btn("date-prev", "‹").on_click(on_prev))
                .child(
                    div()
                        .text_size(px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.text)
                        .child(month_label),
                )
                .child(nav_btn("date-next", "›").on_click(on_next)),
        )
        .child(
            div().flex().items_center().gap(px(2.)).children(
                ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"]
                    .into_iter()
                    .map(|d| {
                        div()
                            .size(px(30.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(10.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.muted)
                            .child(d)
                    }),
            ),
        )
        .child(grid)
}
