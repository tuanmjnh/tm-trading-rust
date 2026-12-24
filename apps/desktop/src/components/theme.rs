use gpui::{Hsla, Pixels, hsla, px};

use crate::services::settings::{AppStyle, ThemeMode};

/// Centralized spacing tokens for modals, slideovers, and dialogs so sticky
/// headers, scrollable bodies, and sticky footers always keep consistent padding.
#[derive(Clone, Copy)]
pub struct OverlayTokens {
    pub panel_px: f32,
    pub header_py: f32,
    pub body_py: f32,
    pub footer_py: f32,
    pub content_gap: f32,
}

pub const OVERLAY: OverlayTokens = OverlayTokens {
    panel_px: 20.,
    header_py: 14.,
    body_py: 16.,
    footer_py: 12.,
    content_gap: 12.,
};

/// Shared spacing scale used across components.
#[derive(Clone, Copy)]
pub struct Spacing;

impl Spacing {
    pub const XS: f32 = 4.;
    pub const SM: f32 = 8.;
    pub const MD: f32 = 12.;
    pub const LG: f32 = 16.;
    pub const XL: f32 = 20.;
    pub const XXL: f32 = 24.;
}

#[derive(Clone, Copy)]
pub struct Theme {
    pub dark: bool,
    pub bg: Hsla,
    pub bg_alt: Hsla,
    pub panel: Hsla,
    pub surface: Hsla,
    pub surface_hover: Hsla,
    pub border: Hsla,
    pub border_strong: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub accent: Hsla,
    pub accent_hover: Hsla,
    pub on_accent: Hsla,
    pub success: Hsla,
    pub warning: Hsla,
    pub danger: Hsla,
    pub scrim: Hsla,
    pub input_bg: Hsla,
    pub radius: f32,
    pub style: AppStyle,
    pub shadows_enabled: bool,
}

/// GPUI stores HSV/HSL components in 0..=1; pass degrees and percentages here.
const fn hsl(h: f32, s: f32, l: f32) -> Hsla {
    hsla(h / 360., s / 100., l / 100., 1.)
}

const fn hsla_pct(h: f32, s: f32, l: f32, a: f32) -> Hsla {
    hsla(h / 360., s / 100., l / 100., a)
}

/// Mirror the app's design tokens into the gpui-kit global theme so gpui-kit
/// components (inputs, notifications, buttons, scrollbars) match the app.
pub fn sync_kit(theme: &Theme, cx: &mut gpui::App) {
    use gpui_kit::component::theme::{Theme as KitTheme, ThemeMode as KitMode};

    let mode = if theme.dark {
        KitMode::Dark
    } else {
        KitMode::Light
    };
    if KitTheme::global(cx).mode != mode {
        KitTheme::change(mode, None, cx);
    }
    let theme = *theme;
    KitTheme::update(cx, |kit| {
        let c = &mut kit.colors;
        c.background = theme.bg;
        c.foreground = theme.text;
        c.border = theme.border_strong;
        c.muted = theme.surface;
        c.muted_foreground = theme.muted;
        c.accent = theme.accent;
        c.accent_foreground = theme.on_accent;
        c.primary = theme.accent;
        c.primary_hover = theme.accent_hover;
        c.primary_active = theme.accent_hover;
        c.primary_foreground = theme.on_accent;
        // gpui-kit Button reads its own component tokens; keep them in step
        // with the app palette, or kit buttons fall back to kit defaults.
        c.button = theme.surface;
        c.button_hover = theme.surface_hover;
        c.button_active = theme.surface_hover;
        c.button_foreground = theme.text;
        c.button_primary = theme.accent;
        c.button_primary_hover = theme.accent_hover;
        c.button_primary_active = theme.accent_hover;
        c.button_primary_foreground = theme.on_accent;
        c.button_secondary = theme.surface;
        c.button_secondary_hover = theme.surface_hover;
        c.button_secondary_active = theme.surface_hover;
        c.button_secondary_foreground = theme.text;
        c.button_danger = theme.danger;
        c.button_danger_hover = theme.danger.opacity(0.9);
        c.button_danger_active = theme.danger.opacity(0.85);
        c.button_danger_foreground = theme.on_accent;
        c.button_success = theme.success;
        c.button_success_hover = theme.success.opacity(0.9);
        c.button_success_active = theme.success.opacity(0.85);
        c.button_success_foreground = theme.on_accent;
        c.button_warning = theme.warning;
        c.button_warning_hover = theme.warning.opacity(0.9);
        c.button_warning_active = theme.warning.opacity(0.85);
        c.button_warning_foreground = theme.on_accent;
        c.button_info = theme.accent;
        c.button_info_hover = theme.accent_hover;
        c.button_info_active = theme.accent_hover;
        c.button_info_foreground = theme.on_accent;
        c.input = theme.input_bg;
        c.popover = theme.surface;
        c.popover_foreground = theme.text;
        c.danger = theme.danger;
        c.danger_foreground = theme.on_accent;
        c.danger_hover = theme.danger.opacity(0.9);
        c.danger_active = theme.danger.opacity(0.85);
        c.success = theme.success;
        c.success_foreground = theme.on_accent;
        c.warning = theme.warning;
        c.warning_foreground = theme.on_accent;
        c.ring = theme.accent;
        c.secondary = theme.surface;
        c.secondary_foreground = theme.text;
        c.secondary_hover = theme.surface_hover;
        c.secondary_active = theme.surface_hover;
        c.overlay = theme.scrim;
        c.list = theme.surface;
        c.list_hover = theme.surface_hover;
        c.list_active = theme.accent_bg();
        c.list_active_border = theme.accent;
        c.list_head = theme.panel;
        c.sidebar = theme.panel;
        c.sidebar_border = theme.border;
        c.sidebar_foreground = theme.text;
        c.sidebar_accent = theme.surface_hover;
        c.sidebar_accent_foreground = theme.text;
        c.title_bar = theme.panel;
        c.title_bar_border = theme.border;
        c.status_bar = theme.panel;
        c.status_bar_border = theme.border;
        c.progress_bar = theme.accent;
        c.switch = theme.accent;
        c.switch_thumb = theme.on_accent;
        c.slider_bar = theme.accent;
        c.slider_thumb = theme.accent;
        c.selection = theme.accent_bg();
        c.caret = theme.accent;
        c.scrollbar = Hsla::transparent_black();
        c.scrollbar_thumb = theme.muted.opacity(0.35);
        c.scrollbar_thumb_hover = theme.muted.opacity(0.6);
        kit.radius = theme.r(8.);
        kit.radius_lg = theme.r(12.);
        kit.shadow = theme.shadows_enabled;
        // The app draws its own 40px titlebar, so keep toasts below it instead
        // of covering the window controls.
        kit.notification.margins.top = px(super::titlebar::HEIGHT + 8.);
    });
}

impl Theme {
    pub fn for_mode(mode: ThemeMode, system_dark: bool) -> Self {
        let dark = match mode {
            ThemeMode::System => system_dark,
            ThemeMode::Dark => true,
            ThemeMode::Light => false,
        };
        if dark {
            // Linear-style dark: near-black neutral canvas with glass tiles.
            Self {
                dark,
                bg: hsl(240., 10., 5.),
                bg_alt: hsl(246., 20., 9.),
                panel: hsl(240., 9., 8.),
                surface: hsl(240., 8., 11.),
                surface_hover: hsl(240., 8., 17.),
                border: hsla_pct(240., 10., 80., 0.12),
                border_strong: hsla_pct(240., 10., 80., 0.24),
                text: hsl(230., 14., 95.),
                muted: hsl(230., 8., 65.),
                accent: hsl(235., 56., 62.),
                accent_hover: hsl(235., 56., 68.),
                on_accent: hsl(0., 0., 100.),
                success: hsl(152., 55., 55.),
                warning: hsl(38., 92., 62.),
                danger: hsl(0., 74., 65.),
                scrim: hsla_pct(240., 10., 2., 0.62),
                input_bg: hsl(240., 10., 7.),
                radius: 0.,
                style: AppStyle::Minimal,
                shadows_enabled: true,
            }
        } else {
            // Light: soft cool-gray canvas with frosted white tiles.
            Self {
                dark,
                bg: hsl(240., 20., 96.5),
                bg_alt: hsl(244., 30., 93.),
                panel: hsl(0., 0., 100.),
                surface: hsl(0., 0., 100.),
                surface_hover: hsl(240., 16., 95.),
                border: hsla_pct(240., 10., 40., 0.16),
                border_strong: hsla_pct(240., 10., 40., 0.30),
                text: hsl(240., 14., 10.),
                muted: hsl(240., 6., 44.),
                accent: hsl(235., 54., 54.),
                accent_hover: hsl(235., 54., 48.),
                on_accent: hsl(0., 0., 100.),
                success: hsl(152., 60., 32.),
                warning: hsl(32., 92., 38.),
                danger: hsl(0., 72., 48.),
                scrim: hsla_pct(240., 20., 10., 0.28),
                input_bg: hsl(0., 0., 100.),
                radius: 0.,
                style: AppStyle::Minimal,
                shadows_enabled: true,
            }
        }
    }

    /// Apply a visual style preset (Minimal, Glass, Metro, Elevated, Soft, Contrast).
    /// Call before `with_radius` / `with_opacity` so user slider overrides still win.
    pub fn with_style(mut self, style: AppStyle) -> Self {
        self.style = style;
        self.radius = style.default_radius() as f32;
        match style {
            AppStyle::Minimal => {
                self.shadows_enabled = true;
            }
            AppStyle::Glass => {
                self.shadows_enabled = true;
                if self.dark {
                    self.border = hsla_pct(0., 0., 100., 0.14);
                    self.border_strong = hsla_pct(0., 0., 100., 0.26);
                } else {
                    self.border = hsla_pct(240., 20., 100., 0.65);
                    self.border_strong = hsla_pct(240., 15., 30., 0.26);
                }
            }
            AppStyle::Metro => {
                // Strictly flat Windows Phone / Win8 look: sharp corners, no shadows, solid borders.
                self.shadows_enabled = false;
                if self.dark {
                    self.bg = hsl(0., 0., 0.);
                    self.panel = hsl(0., 0., 8.);
                    self.surface = hsl(0., 0., 12.);
                    self.surface_hover = hsl(0., 0., 18.);
                    self.border = hsla_pct(0., 0., 100., 0.22);
                    self.border_strong = hsla_pct(0., 0., 100., 0.40);
                } else {
                    self.bg = hsl(0., 0., 96.);
                    self.panel = hsl(0., 0., 100.);
                    self.surface = hsl(0., 0., 100.);
                    self.surface_hover = hsl(0., 0., 91.);
                    self.border = hsla_pct(0., 0., 0., 0.18);
                    self.border_strong = hsla_pct(0., 0., 0., 0.36);
                }
            }
            AppStyle::Elevated => {
                // Card depth comes from soft shadows; borders stay subtle.
                self.shadows_enabled = true;
                if self.dark {
                    self.border = hsla_pct(240., 10., 80., 0.07);
                    self.border_strong = hsla_pct(240., 10., 80., 0.16);
                } else {
                    self.border = hsla_pct(240., 10., 20., 0.08);
                    self.border_strong = hsla_pct(240., 10., 20., 0.16);
                }
            }
            AppStyle::Soft => {
                // Calm, low-contrast surfaces with generous rounding.
                self.shadows_enabled = true;
                if self.dark {
                    self.bg = hsl(232., 16., 11.);
                    self.panel = hsl(232., 15., 14.);
                    self.surface = hsl(232., 14., 17.);
                    self.surface_hover = hsl(232., 14., 22.);
                    self.border = hsla_pct(232., 20., 80., 0.08);
                    self.border_strong = hsla_pct(232., 20., 80., 0.18);
                } else {
                    self.bg = hsl(228., 25., 96.);
                    self.panel = hsl(228., 30., 99.);
                    self.surface = hsl(228., 30., 99.);
                    self.surface_hover = hsl(228., 24., 94.);
                    self.border = hsla_pct(228., 15., 40., 0.10);
                    self.border_strong = hsla_pct(228., 15., 40., 0.20);
                }
            }
            AppStyle::Contrast => {
                // Maximum readability: pure black/white ground, crisp full-strength borders, no shadows.
                self.shadows_enabled = false;
                if self.dark {
                    self.bg = hsl(0., 0., 0.);
                    self.bg_alt = hsl(0., 0., 6.);
                    self.panel = hsl(0., 0., 0.);
                    self.surface = hsl(0., 0., 4.);
                    self.surface_hover = hsl(0., 0., 16.);
                    self.text = hsl(0., 0., 100.);
                    self.muted = hsl(0., 0., 82.);
                    self.border = hsl(0., 0., 70.);
                    self.border_strong = hsl(0., 0., 100.);
                } else {
                    self.bg = hsl(0., 0., 100.);
                    self.bg_alt = hsl(0., 0., 95.);
                    self.panel = hsl(0., 0., 100.);
                    self.surface = hsl(0., 0., 100.);
                    self.surface_hover = hsl(0., 0., 90.);
                    self.text = hsl(0., 0., 0.);
                    self.muted = hsl(0., 0., 22.);
                    self.border = hsl(0., 0., 35.);
                    self.border_strong = hsl(0., 0., 0.);
                }
            }
        }
        self
    }

    pub fn with_accent(mut self, preset: &str) -> Self {
        // Tailwind CSS palette inspired (h, s, l_dark, l_light).
        // Uses lighter shades on dark mode and deeper shades on light mode for contrast.
        let (h, s, l_dark, l_light) = match preset {
            "red" => (0., 84., 65., 51.),
            "orange" => (25., 95., 60., 48.),
            "amber" => (38., 92., 58., 44.),
            "yellow" => (45., 93., 55., 42.),
            "lime" => (83., 78., 54., 38.),
            "green" => (142., 69., 50., 36.),
            "emerald" => (160., 72., 48., 35.),
            "teal" => (173., 72., 46., 34.),
            "cyan" => (189., 86., 49., 36.),
            "sky" => (199., 89., 56., 43.),
            "blue" => (217., 91., 63., 52.),
            "violet" => (258., 89., 69., 58.),
            "purple" => (271., 86., 68., 56.),
            "fuchsia" => (292., 84., 64., 52.),
            "pink" => (330., 81., 65., 52.),
            "rose" => (350., 86., 65., 53.),
            "slate" => (215., 20., 58., 36.),
            "zinc" => (240., 6., 58., 34.),
            "stone" => (25., 8., 58., 34.),
            _ => (235., 76., 66., 54.), // indigo
        };
        let l: f32 = if self.dark { l_dark } else { l_light };
        let hover = if self.dark {
            (l + 6.).min(92.)
        } else {
            (l - 6.).max(14.)
        };
        self.accent = hsl(h, s, l);
        self.accent_hover = hsl(h, s, hover);
        self.on_accent = if matches!(preset, "yellow" | "lime" | "amber") && self.dark {
            hsl(240., 10., 8.)
        } else {
            hsl(0., 0., 100.)
        };
        self
    }

    /// Corner radius for controls and panels. `0` (the default) is square.
    /// Non-zero values scale the base radius; `base >= 900` requests a pill.
    pub fn r(&self, base: f32) -> Pixels {
        if self.radius <= 0. {
            return px(0.);
        }
        if base >= 900. {
            return px(999.);
        }
        px((base * (self.radius / 8.)).round().max(1.))
    }

    pub fn with_radius(mut self, radius: f32) -> Self {
        self.radius = radius.clamp(0., 24.);
        self
    }

    /// Opacity of glass panels and surfaces. 1.0 is solid.
    pub fn with_opacity(mut self, opacity: f32) -> Self {
        let alpha = opacity.clamp(0.4, 1.);
        self.panel = self.panel.opacity(alpha);
        self.surface = self.surface.opacity(alpha);
        self.surface_hover = self.surface_hover.opacity(alpha);
        self.input_bg = self.input_bg.opacity(alpha);
        self
    }

    /// Returns a fully opaque copy of a token color, ignoring the glass opacity.
    pub fn opaque(color: Hsla) -> Hsla {
        let mut color = color;
        color.a = 1.0;
        color
    }

    pub fn success_bg(self) -> Hsla {
        self.success.opacity(0.16)
    }

    pub fn warning_bg(self) -> Hsla {
        self.warning.opacity(0.16)
    }

    pub fn danger_bg(self) -> Hsla {
        self.danger.opacity(0.16)
    }

    pub fn accent_bg(self) -> Hsla {
        self.accent.opacity(0.18)
    }

    pub fn accent_soft(self) -> Hsla {
        self.accent.opacity(0.08)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_mode_follows_platform_appearance() {
        assert!(Theme::for_mode(ThemeMode::System, true).dark);
        assert!(!Theme::for_mode(ThemeMode::System, false).dark);
        assert!(Theme::for_mode(ThemeMode::Dark, false).dark);
        assert!(!Theme::for_mode(ThemeMode::Light, true).dark);
    }

    #[test]
    fn explicit_modes_ignore_platform_appearance() {
        let dark = Theme::for_mode(ThemeMode::Dark, false);
        let light = Theme::for_mode(ThemeMode::Light, true);
        assert!(dark.text.l > light.text.l);
        assert!(dark.bg.l < light.bg.l);
    }

    #[test]
    fn default_radius_is_square_and_scales_when_set() {
        let theme = Theme::for_mode(ThemeMode::Dark, true);
        assert_eq!(theme.r(8.), px(0.));
        assert_eq!(theme.r(999.), px(0.));
        let rounded = theme.with_radius(16.);
        assert_eq!(rounded.r(8.), px(16.));
        assert_eq!(rounded.r(999.), px(999.));
    }

    #[test]
    fn opacity_scales_surface_alpha() {
        let solid = Theme::for_mode(ThemeMode::Dark, true);
        let glass = solid.with_opacity(0.8);
        assert_eq!(solid.surface.a, 1.0);
        assert!((glass.surface.a - 0.8).abs() < 0.001);
        assert_eq!(glass.bg.a, 1.0);
    }

    #[test]
    fn all_tailwind_accent_presets_produce_distinct_colors() {
        use crate::services::settings::ACCENT_PRESETS;
        let base = Theme::for_mode(ThemeMode::Dark, true);
        let colors: Vec<_> = ACCENT_PRESETS
            .iter()
            .map(|p| base.with_accent(p).accent)
            .collect();
        for i in 0..colors.len() {
            for j in (i + 1)..colors.len() {
                assert_ne!(
                    colors[i], colors[j],
                    "presets {} and {} share the same color",
                    ACCENT_PRESETS[i], ACCENT_PRESETS[j]
                );
            }
        }
    }

    #[test]
    fn all_styles_apply_expected_defaults() {
        for style in AppStyle::ALL {
            let dark = Theme::for_mode(ThemeMode::Dark, true).with_style(style);
            let light = Theme::for_mode(ThemeMode::Light, false).with_style(style);
            assert_eq!(dark.style, style);
            assert_eq!(light.style, style);
            assert_eq!(dark.radius, style.default_radius() as f32);
        }
        let metro = Theme::for_mode(ThemeMode::Dark, true).with_style(AppStyle::Metro);
        assert!(!metro.shadows_enabled);
        assert_eq!(metro.r(12.), px(0.));

        let contrast = Theme::for_mode(ThemeMode::Dark, true).with_style(AppStyle::Contrast);
        assert!(!contrast.shadows_enabled);
        assert_eq!(contrast.text.l, 1.0);
    }
}
