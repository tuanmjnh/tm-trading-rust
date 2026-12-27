use serde::{Deserialize, Serialize};
use std::{fs, io, path::Path};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum Language {
    #[default]
    English,
    Vietnamese,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum AppStyle {
    #[default]
    Minimal,
    Glass,
    Metro,
    Elevated,
    Soft,
    Contrast,
}

impl AppStyle {
    pub const ALL: [AppStyle; 6] = [
        AppStyle::Minimal,
        AppStyle::Glass,
        AppStyle::Metro,
        AppStyle::Elevated,
        AppStyle::Soft,
        AppStyle::Contrast,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            AppStyle::Minimal => "Minimal",
            AppStyle::Glass => "Glass",
            AppStyle::Metro => "Metro",
            AppStyle::Elevated => "Elevated",
            AppStyle::Soft => "Soft",
            AppStyle::Contrast => "Contrast",
        }
    }

    pub fn default_radius(&self) -> u8 {
        match self {
            AppStyle::Minimal => 6,
            AppStyle::Glass => 12,
            AppStyle::Metro => 0,
            AppStyle::Elevated => 12,
            AppStyle::Soft => 18,
            AppStyle::Contrast => 2,
        }
    }

    pub fn default_opacity(&self) -> u8 {
        match self {
            AppStyle::Minimal => 100,
            AppStyle::Glass => 78,
            AppStyle::Metro => 100,
            AppStyle::Elevated => 100,
            AppStyle::Soft => 96,
            AppStyle::Contrast => 100,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeMode {
    System,
    Light,
    Dark,
}

impl ThemeMode {
    pub const ALL: [ThemeMode; 3] = [ThemeMode::System, ThemeMode::Light, ThemeMode::Dark];
    pub fn label(&self) -> &'static str {
        match self {
            ThemeMode::System => "System",
            ThemeMode::Light => "Light",
            ThemeMode::Dark => "Dark",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum UpdateProvider {
    GithubReleases,
    SignedManifest,
}

impl UpdateProvider {
    pub const ALL: [UpdateProvider; 2] = [
        UpdateProvider::GithubReleases,
        UpdateProvider::SignedManifest,
    ];
    pub fn label(&self) -> &'static str {
        match self {
            UpdateProvider::GithubReleases => "github-releases",
            UpdateProvider::SignedManifest => "signed-manifest",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Channel {
    Stable,
    Beta,
    Preview,
    Custom(String),
}

impl Channel {
    pub const ALL: [Channel; 3] = [Channel::Stable, Channel::Beta, Channel::Preview];
    pub fn label(&self) -> &str {
        match self {
            Channel::Stable => "stable",
            Channel::Beta => "beta",
            Channel::Preview => "preview",
            Channel::Custom(s) => s.as_str(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateSettings {
    pub provider: UpdateProvider,
    pub channel: Channel,
    pub github_repo: String,
    pub manifest_url: String,
    pub trusted_public_key: String,
}

impl Default for UpdateSettings {
    fn default() -> Self {
        Self {
            provider: UpdateProvider::GithubReleases,
            channel: Channel::Stable,
            github_repo: String::new(),
            manifest_url: String::new(),
            trusted_public_key: String::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum PowerShellMode {
    #[default]
    Auto,
    Pwsh,
    WindowsPowerShell,
}

impl PowerShellMode {
    pub const ALL: [PowerShellMode; 3] = [
        PowerShellMode::Auto,
        PowerShellMode::Pwsh,
        PowerShellMode::WindowsPowerShell,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum SidebarMode {
    #[default]
    Expanded,
    Rail,
    Hidden,
}

impl SidebarMode {
    pub const ALL: [SidebarMode; 3] = [
        SidebarMode::Expanded,
        SidebarMode::Rail,
        SidebarMode::Hidden,
    ];
    pub fn label(&self) -> &'static str {
        match self {
            SidebarMode::Expanded => "Expanded",
            SidebarMode::Rail => "Rail",
            SidebarMode::Hidden => "Hidden",
        }
    }
}

pub const ACCENT_PRESETS: [&str; 20] = [
    "red", "orange", "amber", "yellow", "lime", "green", "emerald", "teal", "cyan", "sky", "blue",
    "indigo", "violet", "purple", "fuchsia", "pink", "rose", "slate", "zinc", "stone",
];

pub const MAX_CONCURRENT_DOWNLOADS: u8 = 4;
pub const MIN_CONCURRENT_DOWNLOADS: u8 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: ThemeMode,
    pub style: AppStyle,
    pub channel: Channel,
    pub max_concurrent_downloads: u8,
    pub auto_check_updates: bool,
    pub auto_download_updates: bool,
    #[serde(default, alias = "locale")]
    pub language: Language,
    pub sidebar_mode: SidebarMode,
    pub accent_color: String,
    pub border_radius: u8,
    pub ui_opacity: u8,
    pub cache_quota_mb: u64,
    pub logs_max_files: u32,
    pub logs_max_file_mb: u64,
    pub update_provider: UpdateProvider,
    pub github_repo: String,
    pub manifest_url: String,
    pub trusted_public_key: String,
    pub ask_before_install: bool,
    pub auto_start_backend: bool,
    pub hide_console: bool,
    pub powershell_mode: PowerShellMode,
    pub api_url: String,
    pub market_symbols: String,
    pub chart_timeframe: String,
    pub chart_limit: u32,
    pub chart_mode: String,
    pub chart_symbol: String,
    pub chart_show_volume: bool,
    pub chart_volume_mode: String,
    #[serde(default = "default_favorite_timeframes")]
    pub favorite_timeframes: Vec<String>,
    pub market_timeframe: String,
    pub signals_timeframe: String,
    pub signals_limit: u32,
    pub signals_freshness: String,
    pub last_screen: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: ThemeMode::System,
            style: AppStyle::Minimal,
            channel: Channel::Stable,
            max_concurrent_downloads: MAX_CONCURRENT_DOWNLOADS,
            auto_check_updates: false,
            auto_download_updates: false,
            language: Language::English,
            sidebar_mode: SidebarMode::Expanded,
            accent_color: "indigo".to_string(),
            border_radius: 0,
            ui_opacity: 85,
            cache_quota_mb: 512,
            logs_max_files: 7,
            logs_max_file_mb: 10,
            update_provider: UpdateProvider::GithubReleases,
            github_repo: String::new(),
            manifest_url: String::new(),
            trusted_public_key: crate::services::trusted_key::trusted_public_key()
                .trim()
                .to_string(),
            ask_before_install: true,
            auto_start_backend: false,
            hide_console: true,
            powershell_mode: PowerShellMode::Auto,
            api_url: "http://127.0.0.1:8787".to_string(),
            market_symbols: "BTCUSDT,ETHUSDT,SOLUSDT".to_string(),
            chart_timeframe: "1m".to_string(),
            chart_limit: 60,
            chart_mode: "candlestick".to_string(),
            chart_symbol: String::new(),
            chart_show_volume: true,
            chart_volume_mode: "overlay".to_string(),
            favorite_timeframes: default_favorite_timeframes(),
            market_timeframe: "15m".to_string(),
            signals_timeframe: "15m".to_string(),
            signals_limit: 50,
            signals_freshness: "all".to_string(),
            last_screen: "overview".to_string(),
        }
    }
}

fn default_favorite_timeframes() -> Vec<String> {
    crate::components::timeframe_bar::default_favorites()
}

impl Settings {
    pub fn load_or_default(path: &Path) -> (Self, Option<String>) {
        match fs::read_to_string(path) {
            Ok(raw) => match serde_json::from_str::<Self>(&raw) {
                Ok(settings) => (settings, None),
                Err(err) => (
                    Self::default(),
                    Some(format!("Could not parse settings: {err}")),
                ),
            },
            Err(_) => (Self::default(), None),
        }
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        let bytes = serde_json::to_vec_pretty(self)
            .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
        crate::services::storage::write_atomic(path, &bytes)
    }
}
