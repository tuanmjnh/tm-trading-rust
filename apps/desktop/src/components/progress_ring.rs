//! Circular progress ring drawn on a GPUI canvas.

use gpui::{App, Bounds, Hsla, IntoElement, PathBuilder, Window, canvas, div, prelude::*, px};

use super::theme::Theme;

pub fn render(
    fraction: f32,
    size_px: f32,
    color: Hsla,
    label: impl Into<gpui::SharedString>,
) -> impl IntoElement {
    let fraction = fraction.clamp(0., 1.);
    let thickness = (size_px * 0.11).max(4.);
    let track = gpui::hsla(0., 0., 0.5, 0.22);

    div()
        .relative()
        .size(px(size_px))
        .flex_none()
        .child(
            canvas(
                move |_bounds, _window, _cx| {},
                move |bounds, _state, window, _cx| {
                    let center = bounds.center();
                    let radius = (bounds.size.width.as_f32().min(bounds.size.height.as_f32()) / 2.
                        - thickness / 2.)
                        .max(1.);
                    let cx = center.x.as_f32();
                    let cy = center.y.as_f32();
                    let segments = 72usize;

                    let draw_ring = |fraction: f32, color: Hsla, window: &mut Window| {
                        if fraction <= 0. {
                            return;
                        }
                        let mut builder = PathBuilder::stroke(px(thickness));
                        let steps = ((segments as f32) * fraction).ceil().max(2.) as usize;
                        for i in 0..=steps {
                            let angle = -std::f32::consts::FRAC_PI_2
                                + std::f32::consts::TAU * fraction * (i as f32 / steps as f32);
                            let x = cx + radius * angle.cos();
                            let y = cy + radius * angle.sin();
                            if i == 0 {
                                builder.move_to(gpui::point(px(x), px(y)));
                            } else {
                                builder.line_to(gpui::point(px(x), px(y)));
                            }
                        }
                        if let Ok(path) = builder.build() {
                            window.paint_path(path, color);
                        }
                    };

                    draw_ring(1.0, track, window);
                    draw_ring(fraction, color, window);
                },
            )
            .size_full(),
        )
        .child(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px((size_px * 0.22).max(10.)))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(color)
                .child(label.into()),
        )
}

/// Small helper so callers can pass a percent value directly.
pub fn percent_label(fraction: f32) -> gpui::SharedString {
    format!("{:.0}%", fraction.clamp(0., 1.) * 100.).into()
}

#[allow(dead_code)]
fn _types(_: &Theme, _: Bounds<gpui::Pixels>, _: &mut App) {}
