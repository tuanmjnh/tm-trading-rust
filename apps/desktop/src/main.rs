// A release build is a Windows GUI application: opening it must not allocate a console
// window. Debug builds keep the console so startup logs stay visible.
#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

extern crate gpui_kit as gpui;

mod app;
pub mod components;
mod i18n;
pub mod layout;
pub mod services;

use std::path::PathBuf;
use std::sync::OnceLock;

use gpui::{
    App, AppContext as _, Bounds, KeyBinding, QuitMode, TaskExt, TitlebarOptions, WindowBounds,
    WindowOptions, point, px, size,
};
use gpui_kit::application;
use tm_trading_config::{CombinedSource, ConfigSource, LogFormat};

use crate::app::{
    DismissOverlay, OpenCommandPalette, Refresh, ShowBriefings, ShowDiagnostics, ShowMarket,
    ShowNews, ShowNotifications, ShowOverview, ShowProviders, ShowSettings, ShowSignals,
    ShowWatchlists,
};
use crate::components::input;

pub const DEFAULT_API_URL: &str = "http://127.0.0.1:8787";
pub const DEFAULT_MARKET_SYMBOLS: &str = "BTCUSDT,ETHUSDT,SOLUSDT";

#[cfg(target_os = "linux")]
use gpui::WindowDecorations;

/// Configuration for the current run, plus the reason a run started without it.
struct DesktopConfig {
    source: CombinedSource,
    log_format: LogFormat,
    report_path: PathBuf,
    startup_error: Option<String>,
}

static CONFIG: OnceLock<DesktopConfig> = OnceLock::new();

fn main() {
    let config = CONFIG.get_or_init(load_config);
    let _ = tm_trading_observability::init(config.log_format);
    write_startup_report(config);
    log_startup_problems(config);

    application()
        .with_assets(gpui_kit::assets::AllAssets)
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(|cx: &mut App| {
            gpui_kit::init(cx);
            cx.bind_keys([
                binding("f5", Refresh, "App"),
                binding("escape", DismissOverlay, "App"),
                binding("ctrl-k", OpenCommandPalette, "App"),
                binding("ctrl-1", ShowOverview, "App"),
                binding("ctrl-2", ShowMarket, "App"),
                binding("ctrl-3", ShowSignals, "App"),
                binding("ctrl-4", ShowNews, "App"),
                binding("ctrl-5", ShowBriefings, "App"),
                binding("ctrl-6", ShowProviders, "App"),
                binding("ctrl-7", ShowNotifications, "App"),
                binding("ctrl-8", ShowDiagnostics, "App"),
                binding("ctrl-9", ShowWatchlists, "App"),
                binding("ctrl-0", ShowSettings, "App"),
            ]);
            cx.bind_keys(input_bindings());

            let paths = crate::services::storage::AppPaths::resolve().ok();
            let saved = paths
                .as_ref()
                .map(crate::services::window_state::WindowState::load)
                .unwrap_or_default();
            let saved_width = saved.width.max(1080) as f32;
            let saved_height = saved.height.max(700) as f32;
            let bounds = match (saved.x, saved.y) {
                (Some(x), Some(y)) => Bounds::new(
                    point(px(x as f32), px(y as f32)),
                    size(px(saved_width), px(saved_height)),
                ),
                _ => Bounds::centered(None, size(px(saved_width), px(saved_height)), cx),
            };
            let window_bounds = if saved.maximized {
                WindowBounds::Maximized(bounds)
            } else {
                WindowBounds::Windowed(bounds)
            };

            let options = WindowOptions {
                window_bounds: Some(window_bounds),
                titlebar: Some(TitlebarOptions {
                    title: Some("TM Trading Control Center".into()),
                    appears_transparent: true,
                    traffic_light_position: None,
                }),
                app_owns_titlebar_drag: cfg!(target_os = "macos"),
                window_min_size: Some(size(px(1080.0), px(700.0))),
                #[cfg(target_os = "linux")]
                window_decorations: Some(WindowDecorations::Client),
                ..Default::default()
            };

            gpui_kit::open_window(options, cx, |window, cx| {
                cx.new(|cx| app::AppView::new(window, cx))
            })
            .detach_and_log_err(cx);

            cx.activate(true);
        });
}

fn binding(
    keystroke: &'static str,
    action: impl gpui::Action + 'static,
    context: &str,
) -> KeyBinding {
    KeyBinding::new(keystroke, action, Some(context))
}

fn input_bindings() -> Vec<KeyBinding> {
    vec![
        binding("backspace", input::Backspace, "TextInput"),
        binding("delete", input::Delete, "TextInput"),
        binding("left", input::Left, "TextInput"),
        binding("right", input::Right, "TextInput"),
        binding("shift-left", input::SelectLeft, "TextInput"),
        binding("shift-right", input::SelectRight, "TextInput"),
        binding("home", input::Home, "TextInput"),
        binding("end", input::End, "TextInput"),
        binding("ctrl-a", input::SelectAll, "TextInput"),
        binding("ctrl-v", input::Paste, "TextInput"),
        binding("ctrl-c", input::Copy, "TextInput"),
        binding("ctrl-x", input::Cut, "TextInput"),
        binding("ctrl-alt-space", input::ShowCharacterPalette, "TextInput"),
    ]
}

/// Loads configuration through the canonical source.
fn load_config() -> DesktopConfig {
    let (source, startup_error) = match CombinedSource::load() {
        Ok(source) => (source, None),
        Err(error) => (CombinedSource::from_dotenv(None), Some(error.to_string())),
    };

    let log_format = match LogFormat::from_source(&source) {
        Ok(format) => format,
        Err(error) => {
            let message = error.to_string();
            return DesktopConfig {
                source,
                log_format: LogFormat::Compact,
                report_path: data_directory(&CombinedSource::default()),
                startup_error: Some(compose_startup_error(startup_error, Some(message))),
            };
        }
    };

    DesktopConfig {
        report_path: data_directory(&source).join("startup.log"),
        source,
        log_format,
        startup_error,
    }
}

fn compose_startup_error(first: Option<String>, second: Option<String>) -> String {
    [first, second]
        .into_iter()
        .flatten()
        .collect::<Vec<String>>()
        .join("; ")
}

pub fn config_value(name: &str) -> Option<String> {
    CONFIG.get().and_then(|config| config.source.get(name))
}

/// The configuration failure this run started with, for the user interface.
pub fn startup_error() -> Option<String> {
    CONFIG.get().and_then(|config| config.startup_error.clone())
}

fn write_startup_report(config: &DesktopConfig) {
    let mut lines = vec![
        "TM Trading Desktop startup report".to_owned(),
        format!("log_format: {:?}", config.log_format),
        format!("dotenv_loaded: {}", config.source.as_dotenv().is_some()),
        format!(
            "duplicate_definitions: {}",
            if config.source.diagnostics().is_empty() {
                "none".to_owned()
            } else {
                config
                    .source
                    .diagnostics()
                    .iter()
                    .map(|diagnostic| {
                        format!(
                            "{} (line {} replaced by line {})",
                            diagnostic.name, diagnostic.replaced_line, diagnostic.kept_line
                        )
                    })
                    .collect::<Vec<String>>()
                    .join(", ")
            }
        ),
    ];
    if let Some(error) = &config.startup_error {
        lines.push(format!("configuration_error: {error}"));
    }
    if let Some(parent) = config.report_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(&config.report_path, lines.join("\n") + "\n");
}

fn log_startup_problems(config: &DesktopConfig) {
    for diagnostic in config.source.diagnostics() {
        tracing::warn!(
            name = %diagnostic.name,
            replaced_line = diagnostic.replaced_line,
            kept_line = diagnostic.kept_line,
            "duplicate .env definition; the later definition wins"
        );
    }
    if let Some(error) = &config.startup_error {
        tracing::error!(error = %error, "desktop configuration could not be loaded");
    }
}

/// Resolves the desktop data directory next to the executable, like the Agent
/// state directory, so the desktop app does not depend on a writable profile.
fn data_directory(source: &dyn ConfigSource) -> PathBuf {
    if let Some(directory) = source.get("TM_TRADING_DESKTOP_DATA_DIR") {
        return PathBuf::from(directory);
    }
    std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(PathBuf::from))
        .map(|directory| directory.join("data").join("desktop"))
        .unwrap_or_else(|| PathBuf::from("data").join("desktop"))
}

#[cfg(test)]
mod tests {
    use crate::app::parse_symbols;

    #[test]
    fn splits_and_trims_symbols() {
        assert_eq!(parse_symbols(" btcusdt, ,ETHUSDT "), ["btcusdt", "ETHUSDT"]);
        assert!(parse_symbols("  ").is_empty());
    }
}
