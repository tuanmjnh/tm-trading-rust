use gpui::{AnyElement, ClickEvent, Context, Role, SharedString, div, prelude::*, px};

use super::super::helpers::*;
use super::super::{AppView, ToastKind};
use crate::components::theme::Theme;
use crate::components::widgets;
use crate::i18n::t;
use crate::services::settings::{
    ACCENT_PRESETS, AppStyle, Language, PowerShellMode, SidebarMode, ThemeMode,
};

impl AppView {
    pub(in crate::app) fn settings_screen(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *theme;
        let lang = self.settings.language;
        let mut body = div().flex().flex_col().gap(px(16.)).w_full();
        body = body.child(self.page_title(&theme));

        let mut appearance = div().flex().flex_col().gap(px(14.)).w_full();

        // Theme mode
        let mut theme_row = div().flex().items_center().gap(px(8.)).flex_wrap();
        for (index, mode) in ThemeMode::ALL.into_iter().enumerate() {
            let selected = self.settings.theme == mode;
            let key = match mode {
                ThemeMode::System => "theme.system",
                ThemeMode::Light => "theme.light",
                ThemeMode::Dark => "theme.dark",
            };
            let btn = if selected {
                widgets::button(("settings-theme", index), t(lang, key), &theme)
            } else {
                widgets::secondary_button(("settings-theme-off", index), t(lang, key), &theme)
            };
            theme_row = theme_row.child(btn.on_click(cx.listener(
                move |this, _: &ClickEvent, _w, cx| {
                    if this.settings.theme != mode {
                        this.settings.theme = mode;
                        this.sync_input_theme(cx);
                        this.persist_settings();
                        this.push_toast(
                            ToastKind::Success,
                            t(this.settings.language, "toast.settings_saved"),
                        );
                        cx.notify();
                    }
                },
            )));
        }
        appearance = appearance.child(setting_row(
            &theme,
            t(lang, "settings.theme"),
            theme_row.into_any_element(),
        ));

        // Visual style
        let mut style_row = div().flex().items_center().gap(px(8.)).flex_wrap();
        for (index, style) in AppStyle::ALL.into_iter().enumerate() {
            let selected = self.settings.style == style;
            let label: SharedString = style.label().into();
            let btn = if selected {
                widgets::button(("settings-style", index), label, &theme)
            } else {
                widgets::secondary_button(("settings-style-off", index), label, &theme)
            };
            style_row = style_row.child(btn.on_click(cx.listener(
                move |this, _: &ClickEvent, _w, cx| {
                    if this.settings.style != style {
                        this.settings.style = style;
                        this.settings.border_radius = style.default_radius();
                        this.settings.ui_opacity = style.default_opacity();
                        this.sync_input_theme(cx);
                        this.persist_settings();
                        cx.notify();
                    }
                },
            )));
        }
        appearance = appearance.child(setting_row(
            &theme,
            t(lang, "settings.style"),
            style_row.into_any_element(),
        ));

        // Accent presets
        let mut accent_row = div().flex().items_center().gap(px(6.)).flex_wrap();
        for (index, preset) in ACCENT_PRESETS.into_iter().enumerate() {
            let selected = self.settings.accent_color == preset;
            let color = Theme::for_mode(self.settings.theme, self.system_dark)
                .with_accent(preset)
                .accent;
            let swatch = div()
                .id(("accent", index))
                .role(Role::Button)
                .aria_label(preset)
                .size(px(20.))
                .rounded(theme.r(999.))
                .bg(color)
                .border_2()
                .border_color(if selected { theme.text } else { theme.border })
                .cursor_pointer()
                .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                    if this.settings.accent_color != preset {
                        this.settings.accent_color = preset.to_owned();
                        this.sync_input_theme(cx);
                        this.persist_settings();
                        cx.notify();
                    }
                }));
            accent_row = accent_row.child(swatch);
        }
        appearance = appearance.child(setting_row(
            &theme,
            t(lang, "settings.accent"),
            accent_row.into_any_element(),
        ));

        // Language
        let mut language_row = div().flex().items_center().gap(px(8.));
        for language in [Language::English, Language::Vietnamese] {
            let selected = self.settings.language == language;
            let (label, id): (&str, &'static str) = match language {
                Language::English => ("English", "lang-en"),
                Language::Vietnamese => ("Tiếng Việt", "lang-vi"),
            };
            let btn = if selected {
                widgets::button(id, label, &theme)
            } else {
                widgets::secondary_button(id, label, &theme)
            };
            language_row = language_row.child(btn.on_click(cx.listener(
                move |this, _: &ClickEvent, _w, cx| {
                    if this.settings.language != language {
                        this.settings.language = language;
                        this.sync_input_theme(cx);
                        this.persist_settings();
                        cx.notify();
                    }
                },
            )));
        }
        appearance = appearance.child(setting_row(
            &theme,
            t(lang, "settings.language"),
            language_row.into_any_element(),
        ));

        // Sidebar mode
        let mut sidebar_row = div().flex().items_center().gap(px(8.));
        for (index, mode) in SidebarMode::ALL.into_iter().enumerate() {
            let selected = self.settings.sidebar_mode == mode;
            let key = match mode {
                SidebarMode::Expanded => "sidebar.expanded",
                SidebarMode::Rail => "sidebar.rail",
                SidebarMode::Hidden => "sidebar.hidden",
            };
            let btn = if selected {
                widgets::button(("settings-sidebar", index), t(lang, key), &theme)
            } else {
                widgets::secondary_button(("settings-sidebar-off", index), t(lang, key), &theme)
            };
            sidebar_row = sidebar_row.child(btn.on_click(cx.listener(
                move |this, _: &ClickEvent, _w, cx| {
                    if this.settings.sidebar_mode != mode {
                        this.settings.sidebar_mode = mode;
                        this.open_rail_group = None;
                        this.persist_settings();
                        cx.notify();
                    }
                },
            )));
        }
        appearance = appearance.child(setting_row(
            &theme,
            t(lang, "settings.sidebar"),
            sidebar_row.into_any_element(),
        ));
        body = body.child(panel(
            &theme,
            t(lang, "settings.appearance"),
            None,
            None,
            appearance,
        ));

        let api_url = crate::config_value("TM_TRADING_API_URL")
            .unwrap_or_else(|| self.settings.api_url.clone());
        let settings_path = self.paths.as_ref().map_or_else(
            || "—".to_owned(),
            |paths| paths.settings_file().display().to_string(),
        );
        let connection_body = div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .w_full()
            .child(kv_row(&theme, t(lang, "settings.api_url"), api_url.clone()))
            .child(kv_row(
                &theme,
                t(lang, "settings.symbols"),
                self.settings.market_symbols.clone(),
            ))
            .child(kv_row(
                &theme,
                t(lang, "settings.settings_file"),
                settings_path,
            ))
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme.muted)
                    .child(t(lang, "settings.restart_hint")),
            );
        body = body.child(panel(
            &theme,
            t(lang, "settings.connection"),
            None,
            None,
            connection_body,
        ));

        let is_loopback = crate::services::local_stack::is_loopback_api_url(&api_url);
        let auto_start = self.settings.auto_start_backend;
        let auto_start_btn = if auto_start {
            widgets::button("settings-auto-start", t(lang, "common.on"), &theme)
        } else {
            widgets::secondary_button("settings-auto-start", t(lang, "common.off"), &theme)
        }
        .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
            this.settings.auto_start_backend = !this.settings.auto_start_backend;
            this.persist_settings();
            this.push_toast(
                ToastKind::Success,
                t(this.settings.language, "toast.settings_saved"),
            );
            cx.notify();
        }));
        let hide_console = self.settings.hide_console;
        let hide_console_btn = if hide_console {
            widgets::button("settings-hide-console", t(lang, "common.on"), &theme)
        } else {
            widgets::secondary_button("settings-hide-console", t(lang, "common.off"), &theme)
        }
        .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
            this.settings.hide_console = !this.settings.hide_console;
            this.persist_settings();
            this.push_toast(
                ToastKind::Success,
                t(this.settings.language, "toast.settings_saved"),
            );
            cx.notify();
        }));
        let mut ps_row = div().flex().items_center().gap(px(8.)).flex_wrap();
        for (index, mode) in PowerShellMode::ALL.into_iter().enumerate() {
            let selected = self.settings.powershell_mode == mode;
            let key = match mode {
                PowerShellMode::Auto => "shell.auto",
                PowerShellMode::Pwsh => "shell.pwsh",
                PowerShellMode::WindowsPowerShell => "shell.win_ps",
            };
            let btn = if selected {
                widgets::button(("settings-ps", index), t(lang, key), &theme)
            } else {
                widgets::secondary_button(("settings-ps-off", index), t(lang, key), &theme)
            };
            ps_row = ps_row.child(btn.on_click(cx.listener(
                move |this, _: &ClickEvent, _w, cx| {
                    if this.settings.powershell_mode != mode {
                        this.settings.powershell_mode = mode;
                        this.persist_settings();
                        this.push_toast(
                            ToastKind::Success,
                            t(this.settings.language, "toast.settings_saved"),
                        );
                        cx.notify();
                    }
                },
            )));
        }
        let mut stack_body = div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .w_full()
            .child(setting_row(
                &theme,
                t(lang, "settings.auto_start_backend"),
                auto_start_btn.into_any_element(),
            ))
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme.muted)
                    .child(t(lang, "settings.auto_start_hint")),
            )
            .child(setting_row(
                &theme,
                t(lang, "settings.hide_console"),
                hide_console_btn.into_any_element(),
            ))
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme.muted)
                    .child(t(lang, "settings.hide_console_hint")),
            )
            .child(setting_row(
                &theme,
                t(lang, "settings.powershell"),
                ps_row.into_any_element(),
            ))
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme.muted)
                    .child(t(lang, "settings.powershell_hint")),
            );
        if is_loopback {
            stack_body = stack_body.child(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(8.))
                    .flex_wrap()
                    .child(
                        widgets::secondary_button(
                            "settings-open-services-mgr",
                            t(lang, "services_mgr.open"),
                            &theme,
                        )
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, _w, cx| {
                                this.open_services_manager(cx);
                            },
                        )),
                    )
                    .child(
                        widgets::button(
                            "settings-start-all",
                            t(lang, "settings.start_all"),
                            &theme,
                        )
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, _w, cx| {
                                this.start_local_stack(cx);
                            },
                        )),
                    )
                    .child(
                        widgets::danger_button(
                            "settings-stop-all",
                            t(lang, "settings.stop_all"),
                            &theme,
                        )
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, _w, cx| {
                                this.request_stop_local_stack(cx);
                            },
                        )),
                    ),
            );
        } else {
            stack_body = stack_body.child(
                div()
                    .text_size(px(11.))
                    .text_color(theme.warning)
                    .child(t(lang, "settings.stack_remote_only")),
            );
        }
        body = body.child(panel(
            &theme,
            t(lang, "settings.local_stack"),
            None,
            None,
            stack_body,
        ));
        body.into_any_element()
    }
}
