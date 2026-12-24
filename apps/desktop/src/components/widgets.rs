use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui::{
    App, BorderStyle, Bounds, Corners, DispatchPhase, Div, Edges, ElementId, Hsla, MouseButton,
    Role, ScrollHandle, SharedString, Window, div, point, prelude::*, px, size, transparent_black,
};

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::progress::Progress;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{Sizable as _, Size};

use super::icons::Icon;
use super::theme::Theme;

pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

/// Clip to a character budget so long URLs and paths never blow up a row.
pub fn truncate(text: &str, max_chars: usize) -> String {
    let mut out: String = text.chars().take(max_chars).collect();
    if text.chars().count() > max_chars {
        out.push('…');
    }
    out
}

fn scrollbar_thumb(
    handle: &ScrollHandle,
) -> Option<(Bounds<gpui::Pixels>, gpui::Pixels, f32, gpui::Pixels)> {
    let bounds = handle.bounds();
    let viewport = bounds.size.height;
    let max = handle.max_offset().y;
    if max <= px(0.) || viewport <= px(0.) {
        return None;
    }
    let viewport_f = viewport.as_f32();
    let content_f = viewport_f + max.as_f32();
    let thumb_h = px((viewport_f * viewport_f / content_f.max(1.))
        .max(32.)
        .min(viewport_f));
    let fraction = (-handle.offset().y.as_f32() / max.as_f32()).clamp(0., 1.);
    let thumb_top = bounds.top() + (viewport - thumb_h) * fraction;
    Some((bounds, max, thumb_h.as_f32(), thumb_top))
}

fn set_scroll_from_thumb(handle: &ScrollHandle, thumb_top: gpui::Pixels, grab: f32) {
    let Some((bounds, max, thumb_h, _)) = scrollbar_thumb(handle) else {
        return;
    };
    let viewport = bounds.size.height;
    let min_top = bounds.top();
    let max_top = bounds.bottom() - px(thumb_h);
    let new_top = (thumb_top - px(grab)).clamp(min_top, max_top.max(min_top));
    let span = viewport.as_f32() - thumb_h;
    let fraction = if span > 1. {
        ((new_top - min_top).as_f32() / span).clamp(0., 1.)
    } else {
        0.
    };
    handle.set_offset(point(px(0.), px(-(max.as_f32() * fraction))));
}

thread_local! {
    /// Grab offset inside the dragged thumb, kept across re-renders.
    static SCROLL_DRAGS: RefCell<HashMap<&'static str, f32>> = RefCell::new(HashMap::new());
}

fn drag_grab(id: &'static str) -> Option<f32> {
    SCROLL_DRAGS.with(|drags| drags.borrow().get(id).copied())
}

fn set_drag_grab(id: &'static str, grab: Option<f32>) {
    SCROLL_DRAGS.with(|drags| match grab {
        Some(grab) => {
            drags.borrow_mut().insert(id, grab);
        }
        None => {
            drags.borrow_mut().remove(id);
        }
    });
}

/// Visible vertical scrollbar overlay for a scrollable container.
///
/// GPUI 0.3 does not paint scrollbars for `overflow_y_scroll`, so this canvas
/// reads the live `ScrollHandle` offset and paints a track and thumb on every
/// frame. Mouse handling is registered window-wide during paint (see GPUI's
/// data_table example) so dragging keeps working when the pointer leaves the
/// 12px track.
pub fn scrollbar_overlay(id: &'static str, handle: ScrollHandle, theme: Theme) -> impl IntoElement {
    let paint_handle = handle.clone();

    div()
        .id(id)
        .absolute()
        .top(px(0.))
        .bottom(px(0.))
        .right(px(0.))
        .w(px(12.))
        .cursor_pointer()
        .child(
            gpui::canvas(
                move |_bounds, _window, _cx| paint_handle.clone(),
                move |bounds, handle, window, _cx| {
                    let Some((_scroll_bounds, _max, thumb_h, thumb_top)) = scrollbar_thumb(&handle)
                    else {
                        return;
                    };
                    let viewport = handle.bounds().size.height;
                    let width = px(8.);
                    let x = bounds.right() - width - px(2.);
                    let corner = theme.r(4.);
                    let track_bounds = Bounds::new(
                        point(x, bounds.top() + px(2.)),
                        size(width, (viewport - px(4.)).max(px(0.))),
                    );
                    let thumb_paint_bounds = Bounds::new(
                        point(x, thumb_top + px(2.)),
                        size(width, (px(thumb_h) - px(4.)).max(px(12.))),
                    );
                    // Hit regions cover the full 12px overlay column so clicks/drags
                    // anywhere in the scrollbar gutter register, not just the 8px thumb.
                    let thumb_hit = Bounds::new(
                        point(bounds.left(), thumb_top),
                        size(bounds.size.width, px(thumb_h)),
                    );
                    let track_hit = Bounds::new(
                        point(bounds.left(), bounds.top()),
                        size(bounds.size.width, viewport),
                    );

                    window.paint_quad(gpui::quad(
                        track_bounds,
                        Corners::all(corner),
                        theme.border.opacity(0.55),
                        Edges::all(px(0.)),
                        transparent_black(),
                        BorderStyle::default(),
                    ));
                    window.paint_quad(gpui::quad(
                        thumb_paint_bounds,
                        Corners::all(corner),
                        theme.muted.opacity(0.8),
                        Edges::all(px(0.)),
                        transparent_black(),
                        BorderStyle::default(),
                    ));

                    // Mouse down: start a drag (or jump when clicking the track).
                    let track_hit_down = track_hit;
                    let thumb_hit_down = thumb_hit;
                    let handle_down = handle.clone();
                    window.on_mouse_event(move |ev: &gpui::MouseDownEvent, phase, window, _cx| {
                        if phase != DispatchPhase::Bubble {
                            return;
                        }
                        if ev.button != MouseButton::Left {
                            return;
                        }
                        if !track_hit_down.contains(&ev.position) {
                            return;
                        }
                        let on_thumb = thumb_hit_down.contains(&ev.position);
                        let grab = if on_thumb {
                            (ev.position.y - thumb_hit_down.origin.y).as_f32()
                        } else {
                            thumb_h / 2.
                        };
                        set_drag_grab(id, Some(grab));
                        if !on_thumb {
                            set_scroll_from_thumb(&handle_down, ev.position.y, grab);
                        }
                        window.refresh();
                    });

                    // Mouse move: drag the thumb while the button is held.
                    let handle_move = handle.clone();
                    window.on_mouse_event(move |ev: &gpui::MouseMoveEvent, phase, window, _cx| {
                        if phase != DispatchPhase::Bubble {
                            return;
                        }
                        if !ev.dragging() {
                            // Button released; make sure state is cleared.
                            set_drag_grab(id, None);
                            return;
                        }
                        let Some(grab) = drag_grab(id) else {
                            return;
                        };
                        set_scroll_from_thumb(&handle_move, ev.position.y, grab);
                        window.refresh();
                    });

                    // Mouse up (and up-out): end the drag.
                    window.on_mouse_event(move |_: &gpui::MouseUpEvent, phase, _window, _cx| {
                        if phase != DispatchPhase::Bubble {
                            return;
                        }
                        set_drag_grab(id, None);
                    });
                },
            )
            .size_full(),
        )
}
/// Horizontal draggable range slider painted with `gpui::canvas`.
///
/// Supports click-to-jump and drag-to-scrub (even when the pointer moves outside
/// the track). Values are snapped to `step` and clamped to `min..=max`.
pub fn slider(
    id: &'static str,
    value: f64,
    min: f64,
    max: f64,
    step: f64,
    theme: &Theme,
    on_change: impl Fn(f64, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let theme = *theme;
    let on_change = Rc::new(on_change);
    let range = (max - min).max(f64::EPSILON);
    let fraction = ((value - min) / range).clamp(0., 1.) as f32;

    div()
        .id(id)
        .role(Role::Slider)
        .w_full()
        .h(px(24.))
        .cursor_pointer()
        .child(
            gpui::canvas(
                move |_bounds, _window, _cx| (),
                move |bounds, _state, window, _cx| {
                    let thumb_r = 8.0_f32;
                    let thumb_d = thumb_r * 2.;
                    let track_h = 4.0_f32;
                    let usable = (bounds.size.width.as_f32() - thumb_d).max(1.);
                    let track_x = bounds.left().as_f32() + thumb_r;
                    let center_y = bounds.top().as_f32() + bounds.size.height.as_f32() / 2.;
                    let thumb_cx = track_x + usable * fraction;

                    let track_bounds = Bounds::new(
                        point(px(track_x), px(center_y - track_h / 2.)),
                        size(px(usable), px(track_h)),
                    );
                    let fill_bounds = Bounds::new(
                        point(px(track_x), px(center_y - track_h / 2.)),
                        size(px((usable * fraction).max(0.)), px(track_h)),
                    );
                    let thumb_bounds = Bounds::new(
                        point(px(thumb_cx - thumb_r), px(center_y - thumb_r)),
                        size(px(thumb_d), px(thumb_d)),
                    );

                    window.paint_quad(gpui::quad(
                        track_bounds,
                        Corners::all(px(track_h / 2.)),
                        theme.border_strong,
                        Edges::all(px(0.)),
                        transparent_black(),
                        BorderStyle::default(),
                    ));
                    if fraction > 0. {
                        window.paint_quad(gpui::quad(
                            fill_bounds,
                            Corners::all(px(track_h / 2.)),
                            theme.accent,
                            Edges::all(px(0.)),
                            transparent_black(),
                            BorderStyle::default(),
                        ));
                    }
                    window.paint_quad(gpui::quad(
                        thumb_bounds,
                        Corners::all(px(thumb_r)),
                        theme.accent,
                        Edges::all(px(2.)),
                        theme.surface,
                        BorderStyle::default(),
                    ));

                    let left_f = bounds.left().as_f32();
                    let width_f = bounds.size.width.as_f32();
                    let down_change = on_change.clone();
                    let move_change = on_change.clone();

                    window.on_mouse_event(move |ev: &gpui::MouseDownEvent, phase, window, cx| {
                        if phase != DispatchPhase::Bubble || ev.button != MouseButton::Left {
                            return;
                        }
                        if !bounds.contains(&ev.position) {
                            return;
                        }
                        let next = slider_value_at(
                            ev.position.x.as_f32(),
                            left_f,
                            width_f,
                            min,
                            max,
                            step,
                        );
                        set_active_slider(Some((id, next)));
                        down_change(next, window, cx);
                        cx.stop_propagation();
                        window.refresh();
                    });

                    window.on_mouse_event(move |ev: &gpui::MouseMoveEvent, phase, window, cx| {
                        if phase != DispatchPhase::Bubble {
                            return;
                        }
                        if !ev.dragging() {
                            if active_slider().is_some_and(|(active_id, _)| active_id == id) {
                                set_active_slider(None);
                            }
                            return;
                        }
                        let Some((active_id, last)) = active_slider() else {
                            return;
                        };
                        if active_id != id {
                            return;
                        }
                        let next = slider_value_at(
                            ev.position.x.as_f32(),
                            left_f,
                            width_f,
                            min,
                            max,
                            step,
                        );
                        if (next - last).abs() > f64::EPSILON * 4. {
                            set_active_slider(Some((id, next)));
                            move_change(next, window, cx);
                            window.refresh();
                        }
                    });

                    window.on_mouse_event(move |_: &gpui::MouseUpEvent, phase, _window, _cx| {
                        if phase != DispatchPhase::Bubble {
                            return;
                        }
                        if active_slider().is_some_and(|(active_id, _)| active_id == id) {
                            set_active_slider(None);
                        }
                    });
                },
            )
            .size_full(),
        )
}

thread_local! {
    static ACTIVE_SLIDER: RefCell<Option<(&'static str, f64)>> = const { RefCell::new(None) };
}

fn active_slider() -> Option<(&'static str, f64)> {
    ACTIVE_SLIDER.with(|cell| *cell.borrow())
}

fn set_active_slider(state: Option<(&'static str, f64)>) {
    ACTIVE_SLIDER.with(|cell| *cell.borrow_mut() = state);
}

fn slider_value_at(
    x: f32,
    bounds_left: f32,
    bounds_width: f32,
    min: f64,
    max: f64,
    step: f64,
) -> f64 {
    let thumb_r = 8.0_f32;
    let usable = (bounds_width - thumb_r * 2.).max(1.);
    let t = ((x - (bounds_left + thumb_r)) / usable).clamp(0., 1.) as f64;
    let raw = min + t * (max - min);
    let snapped = if step > 0. {
        min + ((raw - min) / step).round() * step
    } else {
        raw
    };
    snapped.clamp(min, max)
}

// Buttons, switches and checkboxes come from gpui-kit. The app theme is mirrored
// into the gpui-kit global theme by `theme::sync_kit`, so kit controls match the
// active light/dark/accent palette without per-call color overrides.

pub fn button(id: impl Into<ElementId>, label: impl Into<SharedString>, _theme: &Theme) -> Button {
    Button::new(id).primary().label(label)
}

pub fn button_with_icon(
    id: impl Into<ElementId>,
    icon_value: Icon,
    label: impl Into<SharedString>,
    _theme: &Theme,
) -> Button {
    Button::new(id)
        .primary()
        .icon(icon_value.name())
        .label(label)
}

pub fn secondary_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    _theme: &Theme,
) -> Button {
    Button::new(id).secondary().label(label)
}

pub fn secondary_button_with_icon(
    id: impl Into<ElementId>,
    icon_value: Icon,
    label: impl Into<SharedString>,
    _theme: &Theme,
) -> Button {
    Button::new(id)
        .secondary()
        .icon(icon_value.name())
        .label(label)
}

pub fn ghost_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    _theme: &Theme,
) -> Button {
    Button::new(id).ghost().label(label)
}

pub fn ghost_button_with_icon(
    id: impl Into<ElementId>,
    icon_value: Icon,
    label: impl Into<SharedString>,
    _theme: &Theme,
) -> Button {
    Button::new(id).ghost().icon(icon_value.name()).label(label)
}

pub fn danger_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    _theme: &Theme,
) -> Button {
    Button::new(id).danger().label(label)
}

pub fn danger_button_with_icon(
    id: impl Into<ElementId>,
    icon_value: Icon,
    label: impl Into<SharedString>,
    _theme: &Theme,
) -> Button {
    Button::new(id)
        .danger()
        .icon(icon_value.name())
        .label(label)
}

/// Square icon-only button (32x32) with tooltip and accessible label.
pub fn icon_button(
    id: impl Into<ElementId>,
    icon_value: Icon,
    label: impl Into<SharedString>,
    _theme: &Theme,
) -> Button {
    let label: SharedString = label.into();
    Button::new(id)
        .ghost()
        .icon(icon_value.name())
        .accessibility_label(label.clone())
        .tooltip(label)
}

/// Pill badge from gpui-kit `Tag` with caller-supplied foreground/background.
pub fn badge(label: impl Into<SharedString>, fg: Hsla, bg: Hsla, _theme: &Theme) -> Div {
    let label: SharedString = label.into();
    div().flex().items_center().child(
        Tag::custom(bg, fg, fg.opacity(0.35))
            .with_size(Size::Small)
            .rounded_full()
            .child(div().child(label)),
    )
}

pub fn card(theme: &Theme) -> Div {
    div()
        .w_full()
        .min_w(px(0.))
        .flex()
        .flex_col()
        .gap(px(12.))
        .p(px(16.))
        .rounded(theme.r(12.))
        .bg(theme.surface)
        .border_1()
        .border_color(theme.border)
        .shadow_2xs()
}

/// Linear progress bar from gpui-kit `Progress`. `fraction` is 0..=1.
pub fn progress_bar(
    id: impl Into<ElementId>,
    fraction: f32,
    color: Hsla,
    _track: Hsla,
    _theme: &Theme,
) -> Progress {
    let fraction = if fraction.is_finite() {
        fraction.clamp(0.0, 1.0)
    } else {
        0.0
    };
    Progress::new(id)
        .with_size(Size::Small)
        .value(fraction * 100.)
        .color(color)
}

/// Toggle switch from gpui-kit. Controlled: the caller flips its own state in
/// `on_click(&bool, &mut Window, &mut App)`.
pub fn switch(id: impl Into<ElementId>, checked: bool, _theme: &Theme) -> Switch {
    Switch::new(id).checked(checked)
}

/// Checkbox from gpui-kit supporting checked and indeterminate states.
pub fn checkbox(
    id: impl Into<ElementId>,
    checked: bool,
    indeterminate: bool,
    aria_label: impl Into<SharedString>,
    _theme: &Theme,
) -> Checkbox {
    Checkbox::new(id)
        .checked(checked)
        .indeterminate(indeterminate)
        .accessibility_label(aria_label)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_byte_counts() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(2048), "2.0 KB");
        assert_eq!(format_bytes(5 * 1024 * 1024), "5.0 MB");
        assert_eq!(format_bytes(3 * 1024 * 1024 * 1024), "3.00 GB");
    }

    #[test]
    fn truncates_by_characters_not_bytes() {
        assert_eq!(truncate("hello", 5), "hello");
        assert_eq!(truncate("hello world", 5), "hello…");
        assert_eq!(truncate("tệp tin dài", 4), "tệp …");
    }

    #[test]
    fn slider_snaps_and_clamps_values() {
        // Bounds left=0, width=216 -> usable=200 (8px inset each side)
        assert_eq!(slider_value_at(-10.0, 0.0, 216.0, 0.0, 24.0, 2.0), 0.0);
        assert_eq!(slider_value_at(8.0, 0.0, 216.0, 0.0, 24.0, 2.0), 0.0);
        assert_eq!(slider_value_at(108.0, 0.0, 216.0, 0.0, 24.0, 2.0), 12.0);
        assert_eq!(slider_value_at(208.0, 0.0, 216.0, 0.0, 24.0, 2.0), 24.0);
        assert_eq!(slider_value_at(300.0, 0.0, 216.0, 0.0, 24.0, 2.0), 24.0);
        // Step snapping for opacity (40..=100, step 5)
        assert_eq!(slider_value_at(58.0, 0.0, 216.0, 40.0, 100.0, 5.0), 55.0);
    }
}
