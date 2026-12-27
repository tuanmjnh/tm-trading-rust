mod helpers;
mod screens;
mod worker;

pub use helpers::parse_symbols;
use helpers::*;
use worker::{WorkerCommand, WorkerUpdate, spawn_worker};

use std::time::Duration;

use crossbeam::channel::{Receiver, Sender, unbounded};
use gpui::{
    AnyElement, ClickEvent, Context, Entity, FocusHandle, Focusable, MouseDownEvent, Render, Role,
    ScrollHandle, SharedString, Subscription, Window, actions, div, linear_color_stop,
    linear_gradient, prelude::*, px,
};

use crate::components::icons::Icon;
use crate::components::input::TextInput;
use crate::components::theme::Theme;
use crate::components::{alert, dialog, dropdown_menu, page_header, slideover, titlebar, widgets};
use crate::i18n::t;
use crate::services::settings::{Language, Settings, SidebarMode};
use crate::services::storage::AppPaths;
use tm_trading_contracts::{
    AiBriefingDto, AiJobDto, AiModelDto, AiTaskRouteDto, DashboardSummaryDto, MarketCandlesDto,
    MarketFundingDto, MarketIntelligenceDto, MarketLiquidationDto, MarketOverviewDto,
    MarketPulseDto, NewAiModelDto, NewAiProviderProfileDto, NewAiTaskRouteDto,
    NotificationOutboxSummaryDto, OperationActionDto, OperationResponse, ResearchEventDto,
    SendTestNotificationResponse, ServiceSnapshot, SupportBundleDto, SystemDiagnosticsDto,
    WatchlistDto,
};

const TICK_MS: u64 = 200;
const FOOTER_HEIGHT: f32 = 33.;
const REFRESH_INTERVAL: u64 = 2;

actions!(
    app,
    [
        ShowOverview,
        ShowMarket,
        ShowSignals,
        ShowNews,
        ShowBriefings,
        ShowProviders,
        ShowNotifications,
        ShowDiagnostics,
        ShowWatchlists,
        ShowSettings,
        Refresh,
        DismissOverlay,
        OpenCommandPalette,
    ]
);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Warning,
    Danger,
}

#[derive(Clone, PartialEq, Eq)]
pub enum ConnectionState {
    Connecting,
    Connected,
    Disconnected(String),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Screen {
    Overview,
    Market,
    Chart,
    Signals,
    News,
    Briefings,
    Providers,
    Notifications,
    Diagnostics,
    Watchlists,
    Settings,
}

impl Screen {
    fn key(self) -> &'static str {
        match self {
            Screen::Overview => "overview",
            Screen::Market => "market",
            Screen::Chart => "chart",
            Screen::Signals => "signals",
            Screen::News => "news",
            Screen::Briefings => "briefings",
            Screen::Providers => "providers",
            Screen::Notifications => "notifications",
            Screen::Diagnostics => "diagnostics",
            Screen::Watchlists => "watchlists",
            Screen::Settings => "settings",
        }
    }

    fn from_key(key: &str) -> Self {
        match key {
            "market" => Screen::Market,
            "chart" => Screen::Chart,
            "signals" => Screen::Signals,
            "news" => Screen::News,
            "briefings" => Screen::Briefings,
            "providers" => Screen::Providers,
            "notifications" => Screen::Notifications,
            "diagnostics" => Screen::Diagnostics,
            "watchlists" => Screen::Watchlists,
            "settings" => Screen::Settings,
            _ => Screen::Overview,
        }
    }

    fn label_key(self) -> &'static str {
        match self {
            Screen::Overview => "nav.overview",
            Screen::Market => "nav.market",
            Screen::Chart => "nav.chart",
            Screen::Signals => "nav.signals",
            Screen::News => "nav.news",
            Screen::Briefings => "nav.briefings",
            Screen::Providers => "nav.providers",
            Screen::Notifications => "nav.notifications",
            Screen::Diagnostics => "nav.diagnostics",
            Screen::Watchlists => "nav.watchlists",
            Screen::Settings => "nav.settings",
        }
    }

    fn desc_key(self) -> &'static str {
        match self {
            Screen::Overview => "desc.overview",
            Screen::Market => "desc.market",
            Screen::Chart => "desc.chart",
            Screen::Signals => "desc.signals",
            Screen::News => "desc.news",
            Screen::Briefings => "desc.briefings",
            Screen::Providers => "desc.providers",
            Screen::Notifications => "desc.notifications",
            Screen::Diagnostics => "desc.diagnostics",
            Screen::Watchlists => "desc.watchlists",
            Screen::Settings => "desc.settings",
        }
    }

    fn icon(self) -> Icon {
        match self {
            Screen::Overview => Icon::House,
            Screen::Market => Icon::Globe,
            Screen::Chart => Icon::ArrowUpDown,
            Screen::Signals => Icon::Rocket,
            Screen::News => Icon::FileText,
            Screen::Briefings => Icon::Book,
            Screen::Providers => Icon::Blocks,
            Screen::Notifications => Icon::Bell,
            Screen::Diagnostics => Icon::Wrench,
            Screen::Watchlists => Icon::List,
            Screen::Settings => Icon::Settings,
        }
    }

    fn shortcut(self) -> Option<&'static str> {
        match self {
            Screen::Overview => Some("1"),
            Screen::Market => Some("2"),
            Screen::Chart => None,
            Screen::Signals => Some("3"),
            Screen::News => Some("4"),
            Screen::Briefings => Some("5"),
            Screen::Providers => Some("6"),
            Screen::Notifications => Some("7"),
            Screen::Diagnostics => Some("8"),
            Screen::Watchlists => Some("9"),
            Screen::Settings => Some("0"),
        }
    }
}

struct NavGroup {
    title_key: &'static str,
    icon: Icon,
    items: &'static [Screen],
}

const NAV_GROUPS: [NavGroup; 3] = [
    NavGroup {
        title_key: "nav.group.workspace",
        icon: Icon::House,
        items: &[Screen::Overview],
    },
    NavGroup {
        title_key: "nav.group.intelligence",
        icon: Icon::Globe,
        items: &[
            Screen::Market,
            Screen::Chart,
            Screen::Signals,
            Screen::News,
            Screen::Briefings,
            Screen::Providers,
        ],
    },
    NavGroup {
        title_key: "nav.group.system",
        icon: Icon::Settings,
        items: &[
            Screen::Notifications,
            Screen::Diagnostics,
            Screen::Watchlists,
            Screen::Settings,
        ],
    },
];

#[derive(Clone)]
enum SlideoverKind {
    Research(String),
    News(String),
    Briefing(String),
    Terms,
    Security,
    ServicesManager,
}

impl PartialEq for SlideoverKind {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (SlideoverKind::Research(a), SlideoverKind::Research(b)) => a == b,
            (SlideoverKind::News(a), SlideoverKind::News(b)) => a == b,
            (SlideoverKind::Briefing(a), SlideoverKind::Briefing(b)) => a == b,
            (SlideoverKind::Terms, SlideoverKind::Terms) => true,
            (SlideoverKind::Security, SlideoverKind::Security) => true,
            (SlideoverKind::ServicesManager, SlideoverKind::ServicesManager) => true,
            _ => false,
        }
    }
}

#[derive(Clone)]
enum DialogKind {
    ServiceAction {
        instance_id: String,
        action: OperationActionDto,
    },
    DeleteWatchlist {
        id: String,
    },
    DeleteProvider {
        id: String,
    },
    DeleteModel {
        id: String,
    },
    DeleteRoute {
        task: String,
    },
    TestNotification {
        chat_id: Option<String>,
        message: Option<String>,
    },
    GenerateSupportBundle,
    StopLocalStack,
}

#[derive(Clone)]
struct ActiveDialog {
    kind: DialogKind,
    spec: dialog::DialogSpec,
    busy: bool,
    error: Option<SharedString>,
}

pub struct AppView {
    focus_handle: FocusHandle,
    content_scroll: ScrollHandle,
    sidebar_scroll: ScrollHandle,
    slideover_scroll: ScrollHandle,
    slideover_scroll_kind: Option<SlideoverKind>,
    screen: Screen,
    paths: Option<AppPaths>,
    settings: Settings,
    system_dark: bool,
    viewport_width: f32,
    window_maximized: bool,
    pub(crate) close_hovered: bool,
    open_rail_group: Option<usize>,
    cmd_tx: Sender<WorkerCommand>,
    upd_rx: Receiver<WorkerUpdate>,
    subscriptions: Vec<Subscription>,
    pending_notifications: Vec<(ToastKind, SharedString)>,
    connection: ConnectionState,
    refreshed_at: Option<String>,
    services: Vec<ServiceSnapshot>,
    local_processes: Vec<crate::services::local_stack::LocalProcessInfo>,
    summary: Option<DashboardSummaryDto>,
    summary_error: Option<String>,
    operation: Option<OperationResponse>,
    command_error: Option<String>,
    watchlists: Vec<WatchlistDto>,
    watchlist_error: Option<String>,
    market_overview: Option<MarketOverviewDto>,
    market_pulse: Option<MarketPulseDto>,
    market_candles: Option<MarketCandlesDto>,
    chart_symbol: Option<String>,
    chart_offset: usize,
    chart_drag_start: Option<(f32, usize)>,
    chart_hover_pos: Option<gpui::Point<gpui::Pixels>>,
    chart_loading_older: bool,
    chart_no_more_history: bool,
    market_error: Option<String>,
    market_funding: Option<MarketFundingDto>,
    market_liquidations: Vec<MarketLiquidationDto>,
    market_intelligence: Option<MarketIntelligenceDto>,
    research_events: Option<Vec<ResearchEventDto>>,
    research_error: Option<String>,
    selected_research_id: Option<String>,
    research_detail: Option<ResearchEventDto>,
    research_detail_error: Option<String>,
    news_items: Option<Vec<tm_trading_contracts::NewsItemDto>>,
    news_error: Option<String>,
    news_sources: Option<Vec<tm_trading_contracts::NewsSourceDto>>,
    news_sources_error: Option<String>,
    news_clusters: Option<Vec<tm_trading_contracts::NewsClusterDto>>,
    news_clusters_error: Option<String>,
    selected_news_id: Option<String>,
    news_detail: Option<tm_trading_contracts::NewsItemDto>,
    news_detail_error: Option<String>,
    briefings: Option<Vec<AiBriefingDto>>,
    briefings_error: Option<String>,
    ai_jobs: Option<Vec<AiJobDto>>,
    ai_jobs_error: Option<String>,
    selected_briefing_id: Option<String>,
    briefing_detail: Option<AiBriefingDto>,
    briefing_detail_error: Option<String>,
    providers: Option<Vec<tm_trading_contracts::AiProviderProfileDto>>,
    providers_error: Option<String>,
    testing_provider_id: Option<String>,
    provider_test_error: Option<String>,
    models: Option<Vec<AiModelDto>>,
    models_error: Option<String>,
    testing_model_id: Option<String>,
    model_test_error: Option<String>,
    routes: Option<Vec<AiTaskRouteDto>>,
    routes_error: Option<String>,
    outbox: Option<Vec<tm_trading_contracts::NotificationOutboxItemDto>>,
    outbox_error: Option<String>,
    notification_logs: Option<Vec<tm_trading_contracts::NotificationLogItemDto>>,
    notification_logs_error: Option<String>,
    notification_summary: Option<NotificationOutboxSummaryDto>,
    notification_summary_error: Option<String>,
    test_notification_response: Option<SendTestNotificationResponse>,
    test_notification_error: Option<String>,
    diagnostics: Option<SystemDiagnosticsDto>,
    diagnostics_error: Option<String>,
    support_bundle: Option<SupportBundleDto>,
    bundle_generating: bool,
    bundle_error: Option<String>,
    auto_start_attempted: bool,
    dialog: Option<ActiveDialog>,
    slideover: Option<SlideoverKind>,
    open_service_menu: Option<String>,
    service_menu_pos: Option<gpui::Point<gpui::Pixels>>,
    tf_menu_open: bool,
    watchlist_edit_id: Option<String>,
    watchlist_name_input: Entity<TextInput>,
    watchlist_symbols_input: Entity<TextInput>,
    provider_id_input: Entity<TextInput>,
    provider_kind_input: Entity<TextInput>,
    provider_display_input: Entity<TextInput>,
    provider_base_url_input: Entity<TextInput>,
    provider_default_model_input: Entity<TextInput>,
    provider_api_key_env_input: Entity<TextInput>,
    model_provider_input: Entity<TextInput>,
    model_id_input: Entity<TextInput>,
    model_model_id_input: Entity<TextInput>,
    model_display_input: Entity<TextInput>,
    route_task_input: Entity<TextInput>,
    route_primary_input: Entity<TextInput>,
    route_fallbacks_input: Entity<TextInput>,
    notification_chat_input: Entity<TextInput>,
    notification_message_input: Entity<TextInput>,
}

impl AppView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let system_dark = is_dark(window.appearance());
        let focus_handle = cx.focus_handle();
        let paths = AppPaths::resolve().ok();
        let mut settings = Settings::default();
        let mut startup_warning = None;
        if let Some(paths) = &paths {
            let _ = paths.ensure();
            let (loaded, warning) = Settings::load_or_default(&paths.settings_file());
            settings = loaded;
            startup_warning = warning;
        }
        if let Some(raw) = crate::config_value("TM_TRADING_LOCALE") {
            match raw.trim().to_ascii_lowercase().as_str() {
                "en" | "en-us" => settings.language = Language::English,
                "vi" | "vi-vn" => settings.language = Language::Vietnamese,
                _ => {}
            }
        }
        let lang = settings.language;
        let theme = Theme::for_mode(settings.theme, system_dark)
            .with_style(settings.style)
            .with_accent(&settings.accent_color)
            .with_radius(settings.border_radius as f32)
            .with_opacity(settings.ui_opacity as f32 / 100.);

        let api_url =
            crate::config_value("TM_TRADING_API_URL").unwrap_or_else(|| settings.api_url.clone());
        let token = crate::config_value("TM_TRADING_LOCAL_API_TOKEN").unwrap_or_default();
        let symbols_raw = crate::config_value("TM_TRADING_MARKET_SYMBOLS")
            .unwrap_or_else(|| settings.market_symbols.clone());
        let default_symbols = parse_symbols(&symbols_raw);
        let (cmd_tx, cmd_rx) = unbounded();
        let upd_rx = spawn_worker(api_url, token, default_symbols, cmd_rx);
        let initial_signals_tf = if settings.signals_timeframe.trim().is_empty() {
            "15m".to_owned()
        } else {
            settings.signals_timeframe.trim().to_ascii_lowercase()
        };
        let _ = cmd_tx.send(WorkerCommand::SetSignalsFilter {
            timeframe: initial_signals_tf,
            limit: if settings.signals_limit == 0 {
                50
            } else {
                settings.signals_limit.clamp(1, 200)
            },
        });
        let initial_market_tf = if settings.market_timeframe.trim().is_empty() {
            "15m".to_owned()
        } else {
            settings.market_timeframe.trim().to_ascii_lowercase()
        };
        let _ = cmd_tx.send(WorkerCommand::SetMarketTimeframe(initial_market_tf));
        let initial_chart_symbol = (!settings.chart_symbol.trim().is_empty())
            .then(|| settings.chart_symbol.trim().to_owned());
        if let Some(symbol) = initial_chart_symbol.clone() {
            let tf = if settings.chart_timeframe.trim().is_empty() {
                "1m".to_owned()
            } else {
                settings.chart_timeframe.trim().to_owned()
            };
            let _ = cmd_tx.send(WorkerCommand::SelectChart {
                symbol,
                timeframe: tf,
            });
        }
        let initial_screen = Screen::from_key(&settings.last_screen);

        let new_input = |placeholder: &str, cx: &mut Context<Self>| {
            cx.new(|cx| TextInput::new(placeholder.to_owned(), theme, cx))
        };
        let watchlist_name_input = new_input(t(lang, "watchlists.name"), cx);
        let watchlist_symbols_input = new_input(t(lang, "watchlists.symbols"), cx);
        let provider_id_input = new_input("gemini", cx);
        let provider_kind_input = new_input("gemini", cx);
        let provider_display_input = new_input(t(lang, "providers.display_name"), cx);
        let provider_base_url_input =
            new_input("https://generativelanguage.googleapis.com/v1beta", cx);
        let provider_default_model_input = new_input("gemini-2.5-flash", cx);
        let provider_api_key_env_input = new_input("GEMINI_API_KEY", cx);
        let model_provider_input = new_input(t(lang, "providers.id"), cx);
        let model_id_input = new_input(t(lang, "providers.id"), cx);
        let model_model_id_input = new_input(t(lang, "providers.model_id"), cx);
        let model_display_input = new_input(t(lang, "providers.display_name"), cx);
        let route_task_input = new_input("research_explanation", cx);
        let route_primary_input = new_input(t(lang, "providers.primary"), cx);
        let route_fallbacks_input = new_input(t(lang, "providers.fallbacks"), cx);
        let notification_chat_input = new_input(t(lang, "notifications.chat_id"), cx);
        let notification_message_input = new_input(t(lang, "notifications.message"), cx);

        provider_id_input.update(cx, |input, cx| {
            input.set_content("gemini", window, cx);
        });
        provider_kind_input.update(cx, |input, cx| {
            input.set_content("gemini", window, cx);
        });
        provider_base_url_input.update(cx, |input, cx| {
            input.set_content(
                "https://generativelanguage.googleapis.com/v1beta",
                window,
                cx,
            );
        });
        provider_default_model_input.update(cx, |input, cx| {
            input.set_content("gemini-2.5-flash", window, cx);
        });
        provider_api_key_env_input.update(cx, |input, cx| {
            input.set_content("GEMINI_API_KEY", window, cx);
        });
        route_task_input.update(cx, |input, cx| {
            input.set_content("research_explanation", window, cx);
        });

        let window_maximized = window.is_maximized();
        let viewport_width = window.viewport_size().width.as_f32();

        let mut view = Self {
            focus_handle: focus_handle.clone(),
            content_scroll: ScrollHandle::new(),
            sidebar_scroll: ScrollHandle::new(),
            slideover_scroll: ScrollHandle::new(),
            slideover_scroll_kind: None,
            screen: initial_screen,
            paths,
            settings,
            system_dark,
            viewport_width,
            window_maximized,
            close_hovered: false,
            open_rail_group: None,
            cmd_tx,
            upd_rx,
            subscriptions: Vec::new(),
            pending_notifications: Vec::new(),
            connection: ConnectionState::Connecting,
            refreshed_at: None,
            services: Vec::new(),
            local_processes: Vec::new(),
            summary: None,
            summary_error: None,
            operation: None,
            command_error: None,
            watchlists: Vec::new(),
            watchlist_error: None,
            market_overview: None,
            market_candles: None,
            chart_symbol: initial_chart_symbol,
            chart_offset: 0,
            chart_drag_start: None,
            chart_hover_pos: None,
            chart_loading_older: false,
            chart_no_more_history: false,
            market_pulse: None,
            market_error: None,
            market_funding: None,
            market_liquidations: Vec::new(),
            market_intelligence: None,
            research_events: None,
            research_error: None,
            selected_research_id: None,
            research_detail: None,
            research_detail_error: None,
            news_items: None,
            news_error: None,
            news_sources: None,
            news_sources_error: None,
            news_clusters: None,
            news_clusters_error: None,
            selected_news_id: None,
            news_detail: None,
            news_detail_error: None,
            briefings: None,
            briefings_error: None,
            ai_jobs: None,
            ai_jobs_error: None,
            selected_briefing_id: None,
            briefing_detail: None,
            briefing_detail_error: None,
            providers: None,
            providers_error: None,
            testing_provider_id: None,
            provider_test_error: None,
            models: None,
            models_error: None,
            testing_model_id: None,
            model_test_error: None,
            routes: None,
            routes_error: None,
            outbox: None,
            outbox_error: None,
            notification_logs: None,
            notification_logs_error: None,
            notification_summary: None,
            notification_summary_error: None,
            test_notification_response: None,
            test_notification_error: None,
            diagnostics: None,
            diagnostics_error: None,
            support_bundle: None,
            bundle_generating: false,
            bundle_error: None,
            auto_start_attempted: false,
            dialog: None,
            slideover: None,
            open_service_menu: None,
            service_menu_pos: None,
            tf_menu_open: false,
            watchlist_edit_id: None,
            watchlist_name_input,
            watchlist_symbols_input,
            provider_id_input,
            provider_kind_input,
            provider_display_input,
            provider_base_url_input,
            provider_default_model_input,
            provider_api_key_env_input,
            model_provider_input,
            model_id_input,
            model_model_id_input,
            model_display_input,
            route_task_input,
            route_primary_input,
            route_fallbacks_input,
            notification_chat_input,
            notification_message_input,
        };

        if let Some(warning) = startup_warning {
            view.push_toast(ToastKind::Warning, warning);
        }
        if let Some(error) = crate::startup_error() {
            view.push_toast(ToastKind::Danger, error);
        }

        let state_paths = view.paths.clone();
        view.subscriptions
            .push(cx.observe_window_bounds(window, move |this, window, cx| {
                if let Some(paths) = &state_paths {
                    crate::services::window_state::WindowState::save_for_window(window, paths);
                }
                let maximized = window.is_maximized();
                let width = window.viewport_size().width.as_f32();
                let mut changed = false;
                if (this.viewport_width - width).abs() > 0.5 {
                    this.viewport_width = width;
                    changed = true;
                }
                if this.window_maximized != maximized {
                    this.window_maximized = maximized;
                    changed = true;
                }
                if changed {
                    cx.notify();
                }
            }));
        if let Some(close_paths) = view.paths.clone() {
            window.on_window_should_close(cx, move |window, _cx| {
                crate::services::window_state::WindowState::save_for_window(window, &close_paths);
                true
            });
        }
        view.subscriptions
            .push(cx.observe_window_appearance(window, |this, window, cx| {
                let system_dark = is_dark(window.appearance());
                if this.system_dark != system_dark {
                    this.system_dark = system_dark;
                    this.sync_input_theme(cx);
                    cx.notify();
                }
            }));

        view.sync_input_theme(cx);
        window.focus(&focus_handle, cx);

        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(TICK_MS))
                    .await;
                if this
                    .update(cx, |view, cx| {
                        if view.process_updates() {
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();

        view
    }

    fn process_updates(&mut self) -> bool {
        let mut changed = false;
        while let Ok(update) = self.upd_rx.try_recv() {
            changed = true;
            match update {
                WorkerUpdate::Connection(state) => {
                    let should_auto_start = matches!(state, ConnectionState::Disconnected(_))
                        && self.settings.auto_start_backend
                        && !self.auto_start_attempted;
                    self.connection = state;
                    if should_auto_start {
                        self.auto_start_attempted = true;
                        let api_url = self.current_api_url();
                        if crate::services::local_stack::is_loopback_api_url(&api_url) {
                            match crate::services::local_stack::start_local_stack(
                                self.settings.hide_console,
                                self.settings.powershell_mode,
                            ) {
                                Ok(()) => self.push_toast(
                                    ToastKind::Info,
                                    t(self.settings.language, "settings.stack_starting"),
                                ),
                                Err(err) => self.push_toast(ToastKind::Danger, err),
                            }
                        }
                    }
                }
                WorkerUpdate::Services(list) => self.services = list,
                WorkerUpdate::LocalProcesses(list) => self.local_processes = list,
                WorkerUpdate::Summary(result) => match result {
                    Ok(summary) => {
                        self.summary = Some(summary);
                        self.summary_error = None;
                    }
                    Err(error) => self.summary_error = Some(error),
                },
                WorkerUpdate::RefreshedAt(time) => self.refreshed_at = Some(time),
                WorkerUpdate::Watchlists(result) => match result {
                    Ok(list) => {
                        self.watchlists = list;
                        self.watchlist_error = None;
                    }
                    Err(error) => self.watchlist_error = Some(error),
                },
                WorkerUpdate::MarketOverview(result) => match result {
                    Ok(overview) => {
                        self.market_overview = Some(overview);
                        self.market_error = None;
                    }
                    Err(error) => self.market_error = Some(error),
                },
                WorkerUpdate::MarketPulse(result) => match result {
                    Ok(pulse) => self.market_pulse = Some(pulse),
                    Err(error) => self.market_error = Some(error),
                },
                WorkerUpdate::MarketCandles(result) => match result {
                    Ok(incoming) => {
                        if let Some(existing) = self.market_candles.as_mut()
                            && existing.symbol == incoming.symbol
                            && existing.timeframe == incoming.timeframe
                        {
                            // Preserve older paginated bars across periodic refreshes.
                            let mut by_time: std::collections::BTreeMap<
                                i64,
                                tm_trading_contracts::MarketCandleDto,
                            > = std::collections::BTreeMap::new();
                            for c in existing.candles.iter().chain(incoming.candles.iter()) {
                                by_time.insert(c.open_time.timestamp_millis(), c.clone());
                            }
                            existing.candles = by_time.into_values().collect();
                            existing.state = incoming.state;
                            existing.generated_at = incoming.generated_at;
                        } else {
                            self.market_candles = Some(incoming);
                        }
                    }
                    Err(error) => self.market_error = Some(error),
                },
                WorkerUpdate::OlderCandles(result) => {
                    self.chart_loading_older = false;
                    match result {
                        Ok(older) => {
                            if let Some(existing) = self.market_candles.as_mut()
                                && existing.symbol == older.symbol
                                && existing.timeframe == older.timeframe
                            {
                                let prev_len = existing.candles.len();
                                let mut by_time: std::collections::BTreeMap<
                                    i64,
                                    tm_trading_contracts::MarketCandleDto,
                                > = std::collections::BTreeMap::new();
                                for c in older.candles.into_iter().chain(existing.candles.drain(..))
                                {
                                    by_time.insert(c.open_time.timestamp_millis(), c);
                                }
                                existing.candles = by_time.into_values().collect();
                                if existing.candles.len() == prev_len {
                                    self.chart_no_more_history = true;
                                }
                            }
                        }
                        Err(error) => {
                            self.market_error = Some(error);
                        }
                    }
                }
                WorkerUpdate::Funding(funding) => self.market_funding = funding,
                WorkerUpdate::Liquidations(list) => self.market_liquidations = list,
                WorkerUpdate::Intelligence(intel) => self.market_intelligence = intel,
                WorkerUpdate::ResearchList(result) => match result {
                    Ok(list) => {
                        self.research_events = Some(list);
                        self.research_error = None;
                    }
                    Err(error) => {
                        self.research_error = Some(error);
                        if self.research_events.is_none() {
                            self.research_events = Some(Vec::new());
                        }
                    }
                },
                WorkerUpdate::ResearchDetail(result) => match result {
                    Ok(event) => {
                        self.research_detail = Some(event);
                        self.research_detail_error = None;
                    }
                    Err(error) => self.research_detail_error = Some(error),
                },
                WorkerUpdate::NewsList(result) => match result {
                    Ok(list) => {
                        self.news_items = Some(list);
                        self.news_error = None;
                    }
                    Err(error) => {
                        self.news_error = Some(error);
                        if self.news_items.is_none() {
                            self.news_items = Some(Vec::new());
                        }
                    }
                },
                WorkerUpdate::NewsSources(result) => match result {
                    Ok(list) => {
                        self.news_sources = Some(list);
                        self.news_sources_error = None;
                    }
                    Err(error) => {
                        self.news_sources_error = Some(error);
                        if self.news_sources.is_none() {
                            self.news_sources = Some(Vec::new());
                        }
                    }
                },
                WorkerUpdate::NewsClusters(result) => match result {
                    Ok(list) => {
                        self.news_clusters = Some(list);
                        self.news_clusters_error = None;
                    }
                    Err(error) => {
                        self.news_clusters_error = Some(error);
                        if self.news_clusters.is_none() {
                            self.news_clusters = Some(Vec::new());
                        }
                    }
                },
                WorkerUpdate::NewsDetail(result) => match result {
                    Ok(item) => {
                        self.news_detail = Some(item);
                        self.news_detail_error = None;
                    }
                    Err(error) => self.news_detail_error = Some(error),
                },
                WorkerUpdate::BriefingsList(result) => match result {
                    Ok(list) => {
                        self.briefings = Some(list);
                        self.briefings_error = None;
                    }
                    Err(error) => {
                        self.briefings_error = Some(error);
                        if self.briefings.is_none() {
                            self.briefings = Some(Vec::new());
                        }
                    }
                },
                WorkerUpdate::BriefingsJobs(result) => match result {
                    Ok(list) => {
                        self.ai_jobs = Some(list);
                        self.ai_jobs_error = None;
                    }
                    Err(error) => {
                        self.ai_jobs_error = Some(error);
                        if self.ai_jobs.is_none() {
                            self.ai_jobs = Some(Vec::new());
                        }
                    }
                },
                WorkerUpdate::BriefingDetail(result) => match result {
                    Ok(briefing) => {
                        self.briefing_detail = Some(briefing);
                        self.briefing_detail_error = None;
                    }
                    Err(error) => self.briefing_detail_error = Some(error),
                },
                WorkerUpdate::Providers(result) => match result {
                    Ok(list) => {
                        self.providers = Some(list);
                        self.providers_error = None;
                    }
                    Err(error) => {
                        self.providers_error = Some(error);
                        if self.providers.is_none() {
                            self.providers = Some(Vec::new());
                        }
                    }
                },
                WorkerUpdate::ProviderTest { id, result } => {
                    self.testing_provider_id = None;
                    match result {
                        Ok(profile) => {
                            self.provider_test_error = None;
                            if let Some(list) = self.providers.as_mut() {
                                if let Some(existing) =
                                    list.iter_mut().find(|item| item.id == profile.id)
                                {
                                    *existing = profile;
                                } else {
                                    list.push(profile);
                                }
                            }
                        }
                        Err(error) => self.provider_test_error = Some(format!("{id}: {error}")),
                    }
                }
                WorkerUpdate::Models(result) => match result {
                    Ok(list) => {
                        self.models = Some(list);
                        self.models_error = None;
                    }
                    Err(error) => {
                        self.models_error = Some(error);
                        if self.models.is_none() {
                            self.models = Some(Vec::new());
                        }
                    }
                },
                WorkerUpdate::ModelTest { id, result } => {
                    self.testing_model_id = None;
                    match result {
                        Ok(model) => {
                            self.model_test_error = None;
                            if let Some(list) = self.models.as_mut() {
                                if let Some(existing) =
                                    list.iter_mut().find(|item| item.id == model.id)
                                {
                                    *existing = model;
                                } else {
                                    list.push(model);
                                }
                            }
                        }
                        Err(error) => self.model_test_error = Some(format!("{id}: {error}")),
                    }
                }
                WorkerUpdate::Routes(result) => match result {
                    Ok(list) => {
                        self.routes = Some(list);
                        self.routes_error = None;
                    }
                    Err(error) => {
                        self.routes_error = Some(error);
                        if self.routes.is_none() {
                            self.routes = Some(Vec::new());
                        }
                    }
                },
                WorkerUpdate::NotificationOutbox(result) => match result {
                    Ok(list) => {
                        self.outbox = Some(list);
                        self.outbox_error = None;
                    }
                    Err(error) => {
                        self.outbox_error = Some(error);
                        if self.outbox.is_none() {
                            self.outbox = Some(Vec::new());
                        }
                    }
                },
                WorkerUpdate::NotificationLogs(result) => match result {
                    Ok(list) => {
                        self.notification_logs = Some(list);
                        self.notification_logs_error = None;
                    }
                    Err(error) => {
                        self.notification_logs_error = Some(error);
                        if self.notification_logs.is_none() {
                            self.notification_logs = Some(Vec::new());
                        }
                    }
                },
                WorkerUpdate::NotificationSummary(result) => match result {
                    Ok(summary) => {
                        self.notification_summary = Some(summary);
                        self.notification_summary_error = None;
                    }
                    Err(error) => self.notification_summary_error = Some(error),
                },
                WorkerUpdate::TestNotification(result) => match result {
                    Ok(response) => {
                        self.test_notification_response = Some(response);
                        self.test_notification_error = None;
                        self.push_toast(
                            ToastKind::Success,
                            t(self.settings.language, "notifications.test_ok"),
                        );
                    }
                    Err(error) => {
                        self.test_notification_error = Some(error.clone());
                        self.push_toast(
                            ToastKind::Danger,
                            t(self.settings.language, "notifications.test_failed")
                                .replace("{}", &error),
                        );
                    }
                },
                WorkerUpdate::Diagnostics(result) => match result {
                    Ok(diagnostics) => {
                        self.diagnostics = Some(diagnostics);
                        self.diagnostics_error = None;
                    }
                    Err(error) => self.diagnostics_error = Some(error),
                },
                WorkerUpdate::SupportBundle(result) => {
                    self.bundle_generating = false;
                    match result {
                        Ok(bundle) => {
                            self.bundle_error = None;
                            self.support_bundle = Some(bundle);
                        }
                        Err(error) => self.bundle_error = Some(error),
                    }
                }
                WorkerUpdate::Operation(result) => match result {
                    Ok(operation) => {
                        self.command_error = None;
                        self.operation = Some(operation);
                    }
                    Err(error) => self.command_error = Some(error),
                },
                WorkerUpdate::Toast { kind, key, arg } => {
                    let lang = self.settings.language;
                    let text = t(lang, key);
                    let message = match arg {
                        Some(arg) => text.replace("{}", &arg),
                        None => text.to_owned(),
                    };
                    self.push_toast(kind, message);
                }
                WorkerUpdate::ActionFailed(error) => {
                    let lang = self.settings.language;
                    self.push_toast(
                        ToastKind::Danger,
                        t(lang, "toast.command_failed").replace("{}", &error),
                    );
                }
            }
        }
        changed
    }

    fn theme(&self) -> Theme {
        Theme::for_mode(self.settings.theme, self.system_dark)
            .with_style(self.settings.style)
            .with_accent(&self.settings.accent_color)
            .with_radius(self.settings.border_radius as f32)
            .with_opacity(self.settings.ui_opacity as f32 / 100.)
    }

    const COMPACT_WIDTH: f32 = 1120.;

    fn is_compact(&self) -> bool {
        self.viewport_width > 0. && self.viewport_width < Self::COMPACT_WIDTH
    }

    fn visible_sidebar_mode(&self) -> SidebarMode {
        match self.settings.sidebar_mode {
            SidebarMode::Expanded if self.is_compact() => SidebarMode::Rail,
            mode => mode,
        }
    }

    fn sync_input_theme(&mut self, cx: &mut Context<Self>) {
        let theme = self.theme();
        crate::components::theme::sync_kit(&theme, cx);
        let lang = self.settings.language;
        let inputs = [
            (&self.watchlist_name_input, t(lang, "watchlists.name")),
            (&self.watchlist_symbols_input, t(lang, "watchlists.symbols")),
            (&self.provider_id_input, "gemini"),
            (&self.provider_kind_input, "gemini"),
            (
                &self.provider_display_input,
                t(lang, "providers.display_name"),
            ),
            (
                &self.provider_base_url_input,
                "https://generativelanguage.googleapis.com/v1beta",
            ),
            (&self.provider_default_model_input, "gemini-2.5-flash"),
            (&self.provider_api_key_env_input, "GEMINI_API_KEY"),
            (&self.model_provider_input, t(lang, "providers.id")),
            (&self.model_id_input, t(lang, "providers.id")),
            (&self.model_model_id_input, t(lang, "providers.model_id")),
            (&self.model_display_input, t(lang, "providers.display_name")),
            (&self.route_task_input, "research_explanation"),
            (&self.route_primary_input, t(lang, "providers.primary")),
            (&self.route_fallbacks_input, t(lang, "providers.fallbacks")),
            (
                &self.notification_chat_input,
                t(lang, "notifications.chat_id"),
            ),
            (
                &self.notification_message_input,
                t(lang, "notifications.message"),
            ),
        ];
        for (input, placeholder) in inputs {
            input.update(cx, |input, cx| {
                input.set_theme(theme, cx);
                input.set_placeholder(placeholder.to_owned(), cx);
            });
        }
    }

    fn persist_settings(&self) {
        if let Some(paths) = &self.paths {
            let _ = self.settings.save(&paths.settings_file());
        }
    }

    fn push_toast(&mut self, kind: ToastKind, message: impl Into<SharedString>) {
        self.pending_notifications.push((kind, message.into()));
    }

    fn send(&self, command: WorkerCommand) {
        let _ = self.cmd_tx.send(command);
    }

    fn go_to(&mut self, screen: Screen, cx: &mut Context<Self>) {
        self.screen = screen;
        self.settings.last_screen = screen.key().to_owned();
        self.persist_settings();
        self.open_rail_group = None;
        self.content_scroll.set_offset(gpui::point(px(0.), px(0.)));
        cx.notify();
    }

    pub(crate) fn open_notifications_slideover(&mut self, cx: &mut Context<Self>) {
        self.go_to(Screen::Notifications, cx);
    }

    pub(crate) fn refresh(&mut self, cx: &mut Context<Self>) {
        let lang = self.settings.language;
        self.push_toast(ToastKind::Info, t(lang, "common.refresh"));
        cx.notify();
    }

    pub(crate) fn open_settings_slideover(&mut self, cx: &mut Context<Self>) {
        self.go_to(Screen::Settings, cx);
    }

    pub(crate) fn cycle_sidebar_mode(&mut self, cx: &mut Context<Self>) {
        let next = match self.settings.sidebar_mode {
            SidebarMode::Expanded => SidebarMode::Rail,
            SidebarMode::Rail => SidebarMode::Hidden,
            SidebarMode::Hidden => SidebarMode::Expanded,
        };
        self.settings.sidebar_mode = next;
        self.persist_settings();
        cx.notify();
    }

    fn toggle_rail_group(&mut self, index: usize, cx: &mut Context<Self>) {
        self.open_rail_group = if self.open_rail_group == Some(index) {
            None
        } else {
            Some(index)
        };
        cx.notify();
    }

    fn dismiss_nav_popover(&mut self, cx: &mut Context<Self>) {
        if self.open_rail_group.is_some() {
            self.open_rail_group = None;
            cx.notify();
        }
    }

    fn close_top_overlay(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if self.tf_menu_open {
            self.tf_menu_open = false;
            cx.notify();
            return;
        }
        if self.open_service_menu.is_some() {
            self.open_service_menu = None;
            self.service_menu_pos = None;
            cx.notify();
            return;
        }
        if self.dialog.is_some() {
            self.dialog = None;
        } else if let Some(kind) = self.slideover.take() {
            match kind {
                SlideoverKind::Research(_) => {
                    self.selected_research_id = None;
                    self.research_detail = None;
                    self.research_detail_error = None;
                }
                SlideoverKind::News(_) => {
                    self.selected_news_id = None;
                    self.news_detail = None;
                    self.news_detail_error = None;
                }
                SlideoverKind::Briefing(_) => {
                    self.selected_briefing_id = None;
                    self.briefing_detail = None;
                    self.briefing_detail_error = None;
                }
                SlideoverKind::Terms | SlideoverKind::Security | SlideoverKind::ServicesManager => {
                    self.open_service_menu = None;
                    self.service_menu_pos = None;
                }
            }
        }
        cx.notify();
    }

    #[allow(clippy::too_many_arguments)]
    fn open_dialog(
        &mut self,
        kind: DialogKind,
        title: &'static str,
        body_key: &'static str,
        arg: Option<&str>,
        confirm_key: &'static str,
        destructive: bool,
        cx: &mut Context<Self>,
    ) {
        let lang = self.settings.language;
        let body = match arg {
            Some(arg) => t(lang, body_key).replace("{}", arg),
            None => t(lang, body_key).to_owned(),
        };
        self.dialog = Some(ActiveDialog {
            kind,
            spec: dialog::DialogSpec {
                title: t(lang, title).into(),
                body: body.into(),
                confirm_label: t(lang, confirm_key).into(),
                cancel_label: t(lang, "common.cancel").into(),
                destructive,
            },
            busy: false,
            error: None,
        });
        cx.notify();
    }

    fn open_service_dialog(
        &mut self,
        instance_id: String,
        definition_id: String,
        action: OperationActionDto,
        cx: &mut Context<Self>,
    ) {
        let kind = DialogKind::ServiceAction {
            instance_id,
            action,
        };
        let (confirm_key, destructive) = match action {
            OperationActionDto::Start => ("service.start", false),
            OperationActionDto::Stop => ("service.stop", true),
            OperationActionDto::Restart => ("service.restart", true),
            OperationActionDto::ClearRetryBlock => ("service.clear_retry", false),
        };
        let lang = self.settings.language;
        let body = t(lang, "service.action_body").replace("{}", &definition_id);
        let display_title = format!("{} {}?", t(lang, confirm_key), definition_id);
        self.dialog = Some(ActiveDialog {
            kind,
            spec: dialog::DialogSpec {
                title: display_title.into(),
                body: body.into(),
                confirm_label: t(lang, confirm_key).into(),
                cancel_label: t(lang, "common.cancel").into(),
                destructive,
            },
            busy: false,
            error: None,
        });
        cx.notify();
    }

    fn current_api_url(&self) -> String {
        crate::config_value("TM_TRADING_API_URL").unwrap_or_else(|| self.settings.api_url.clone())
    }

    pub(in crate::app) fn start_local_stack(&mut self, cx: &mut Context<Self>) {
        let lang = self.settings.language;
        if !crate::services::local_stack::is_loopback_api_url(&self.current_api_url()) {
            self.push_toast(ToastKind::Warning, t(lang, "settings.stack_remote_only"));
            cx.notify();
            return;
        }
        match crate::services::local_stack::start_local_stack(
            self.settings.hide_console,
            self.settings.powershell_mode,
        ) {
            Ok(()) => {
                self.auto_start_attempted = true;
                self.push_toast(ToastKind::Info, t(lang, "settings.stack_starting"));
            }
            Err(err) => self.push_toast(ToastKind::Danger, err),
        }
        cx.notify();
    }

    pub(in crate::app) fn restart_local_stack(&mut self, cx: &mut Context<Self>) {
        let lang = self.settings.language;
        if !crate::services::local_stack::is_loopback_api_url(&self.current_api_url()) {
            self.push_toast(ToastKind::Warning, t(lang, "settings.stack_remote_only"));
            cx.notify();
            return;
        }
        match crate::services::local_stack::restart_local_stack(
            self.settings.hide_console,
            self.settings.powershell_mode,
        ) {
            Ok(()) => {
                self.auto_start_attempted = true;
                self.push_toast(ToastKind::Info, t(lang, "settings.stack_restarting"));
            }
            Err(err) => self.push_toast(ToastKind::Danger, err),
        }
        cx.notify();
    }

    pub(in crate::app) fn request_stop_local_stack(&mut self, cx: &mut Context<Self>) {
        if !crate::services::local_stack::is_loopback_api_url(&self.current_api_url()) {
            let lang = self.settings.language;
            self.push_toast(ToastKind::Warning, t(lang, "settings.stack_remote_only"));
            cx.notify();
            return;
        }
        self.open_dialog(
            DialogKind::StopLocalStack,
            "dialog.stop_stack_title",
            "dialog.stop_stack_body",
            None,
            "settings.stop_all",
            true,
            cx,
        );
    }

    fn confirm_dialog(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(active) = self.dialog.take() else {
            return;
        };
        match active.kind {
            DialogKind::ServiceAction {
                instance_id,
                action,
                ..
            } => {
                if action == OperationActionDto::ClearRetryBlock {
                    self.send(WorkerCommand::ClearRetryBlock {
                        service_instance_id: instance_id,
                    });
                } else {
                    self.send(WorkerCommand::Operation {
                        service_instance_id: instance_id,
                        action,
                    });
                }
            }
            DialogKind::DeleteWatchlist { id, .. } => {
                self.send(WorkerCommand::WatchlistDelete { watchlist_id: id });
            }
            DialogKind::DeleteProvider { id, .. } => {
                self.send(WorkerCommand::DeleteProvider(id));
            }
            DialogKind::DeleteModel { id, .. } => {
                self.send(WorkerCommand::DeleteModel(id));
            }
            DialogKind::DeleteRoute { task } => {
                self.send(WorkerCommand::DeleteRoute(task));
            }
            DialogKind::TestNotification { chat_id, message } => {
                self.send(WorkerCommand::SendTestNotification { chat_id, message });
            }
            DialogKind::GenerateSupportBundle => {
                self.bundle_generating = true;
                self.send(WorkerCommand::GenerateSupportBundle);
            }
            DialogKind::StopLocalStack => {
                let lang = self.settings.language;
                match crate::services::local_stack::stop_local_stack(
                    self.settings.hide_console,
                    self.settings.powershell_mode,
                ) {
                    Ok(()) => self.push_toast(ToastKind::Info, t(lang, "settings.stack_stopping")),
                    Err(err) => self.push_toast(ToastKind::Danger, err),
                }
            }
        }
        cx.notify();
    }

    fn create_watchlist(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self
            .watchlist_name_input
            .read(cx)
            .content()
            .trim()
            .to_owned();
        if name.is_empty() {
            return;
        }
        let symbols = parse_symbols(self.watchlist_symbols_input.read(cx).content());
        self.send(WorkerCommand::WatchlistCreate { name, symbols });
        self.watchlist_name_input
            .update(cx, |input, cx| input.clear(window, cx));
        self.watchlist_symbols_input
            .update(cx, |input, cx| input.clear(window, cx));
        cx.notify();
    }

    fn begin_edit_watchlist(
        &mut self,
        id: String,
        symbols: Vec<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.watchlist_edit_id = Some(id);
        self.watchlist_symbols_input.update(cx, |input, cx| {
            input.set_content(&symbols.join(", "), window, cx);
        });
        cx.notify();
    }

    fn save_watchlist_symbols(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.watchlist_edit_id.take() else {
            return;
        };
        let symbols = parse_symbols(self.watchlist_symbols_input.read(cx).content());
        self.send(WorkerCommand::WatchlistReplace {
            watchlist_id: id,
            symbols,
        });
        self.watchlist_symbols_input
            .update(cx, |input, cx| input.clear(window, cx));
        cx.notify();
    }

    fn create_provider(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.provider_id_input.read(cx).content().trim().to_owned();
        if id.is_empty() {
            return;
        }
        let request = NewAiProviderProfileDto {
            id,
            kind: self
                .provider_kind_input
                .read(cx)
                .content()
                .trim()
                .to_owned(),
            display_name: self
                .provider_display_input
                .read(cx)
                .content()
                .trim()
                .to_owned(),
            base_url: self
                .provider_base_url_input
                .read(cx)
                .content()
                .trim()
                .to_owned(),
            default_model: self
                .provider_default_model_input
                .read(cx)
                .content()
                .trim()
                .to_owned(),
            timeout_ms: 30_000,
            api_key_env: self
                .provider_api_key_env_input
                .read(cx)
                .content()
                .trim()
                .to_owned(),
        };
        self.send(WorkerCommand::CreateProvider(request));
        self.provider_display_input
            .update(cx, |input, cx| input.clear(window, cx));
        cx.notify();
    }

    fn create_model(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let provider_id = self
            .model_provider_input
            .read(cx)
            .content()
            .trim()
            .to_owned();
        let id = self.model_id_input.read(cx).content().trim().to_owned();
        if provider_id.is_empty() || id.is_empty() {
            return;
        }
        let request = NewAiModelDto {
            id,
            model_id: self
                .model_model_id_input
                .read(cx)
                .content()
                .trim()
                .to_owned(),
            display_name: self
                .model_display_input
                .read(cx)
                .content()
                .trim()
                .to_owned(),
            context_window: Some(1_048_576),
            max_output_tokens: Some(8_192),
            supports_streaming: true,
            supports_json_mode: true,
            supports_tools: true,
            supports_vision: false,
        };
        self.send(WorkerCommand::CreateModel {
            provider_id,
            request,
        });
        self.model_id_input
            .update(cx, |input, cx| input.clear(window, cx));
        self.model_model_id_input
            .update(cx, |input, cx| input.clear(window, cx));
        self.model_display_input
            .update(cx, |input, cx| input.clear(window, cx));
        cx.notify();
    }

    fn create_route(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let task = self.route_task_input.read(cx).content().trim().to_owned();
        let primary = self
            .route_primary_input
            .read(cx)
            .content()
            .trim()
            .to_owned();
        if task.is_empty() || primary.is_empty() {
            return;
        }
        let request = NewAiTaskRouteDto {
            task,
            primary,
            fallbacks: parse_symbols(self.route_fallbacks_input.read(cx).content()),
            timeout_ms: 30_000,
            max_attempts: 3,
            concurrency: 1,
            max_output_tokens: None,
        };
        self.send(WorkerCommand::CreateRoute(request));
        self.route_primary_input
            .update(cx, |input, cx| input.clear(window, cx));
        self.route_fallbacks_input
            .update(cx, |input, cx| input.clear(window, cx));
        cx.notify();
    }

    fn open_research(&mut self, event_id: String, cx: &mut Context<Self>) {
        self.selected_research_id = Some(event_id.clone());
        self.research_detail = None;
        self.research_detail_error = None;
        self.open_slideover(SlideoverKind::Research(event_id.clone()));
        self.send(WorkerCommand::OpenResearch { event_id });
        cx.notify();
    }

    fn open_news(&mut self, news_id: String, cx: &mut Context<Self>) {
        self.selected_news_id = Some(news_id.clone());
        self.news_detail = None;
        self.news_detail_error = None;
        self.open_slideover(SlideoverKind::News(news_id.clone()));
        self.send(WorkerCommand::OpenNews { news_id });
        cx.notify();
    }

    fn open_briefing(&mut self, briefing_id: String, cx: &mut Context<Self>) {
        self.selected_briefing_id = Some(briefing_id.clone());
        self.briefing_detail = None;
        self.briefing_detail_error = None;
        self.open_slideover(SlideoverKind::Briefing(briefing_id.clone()));
        self.send(WorkerCommand::OpenBriefing { briefing_id });
        cx.notify();
    }

    pub(in crate::app) fn open_services_manager(&mut self, cx: &mut Context<Self>) {
        self.open_service_menu = None;
        self.service_menu_pos = None;
        self.open_slideover(SlideoverKind::ServicesManager);
        cx.notify();
    }

    fn open_slideover(&mut self, kind: SlideoverKind) {
        if self.slideover_scroll_kind.as_ref() != Some(&kind) {
            self.slideover_scroll = ScrollHandle::new();
            self.slideover_scroll_kind = Some(kind.clone());
        }
        self.slideover = Some(kind);
    }

    fn sidebar(&self, theme: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let lang = self.settings.language;
        let rail = self.visible_sidebar_mode() == SidebarMode::Rail;
        let entity_nav = cx.entity().clone();
        let groups = NAV_GROUPS
            .iter()
            .map(|group| {
                let active = group.items.contains(&self.screen);
                let items = group
                    .items
                    .iter()
                    .map(|screen| {
                        let screen = *screen;
                        let nav_ent = entity_nav.clone();
                        crate::components::sidebar_menu::SidebarItem {
                            label: t(lang, screen.label_key()).into(),
                            icon: screen.icon(),
                            active: self.screen == screen,
                            shortcut: screen.shortcut(),
                            on_click: std::rc::Rc::new(move |_ev, _w, cx| {
                                nav_ent.update(cx, |this, cx| this.go_to(screen, cx));
                            }),
                        }
                    })
                    .collect();
                crate::components::sidebar_menu::SidebarGroup {
                    title: t(lang, group.title_key).into(),
                    icon: group.icon,
                    active,
                    items,
                }
            })
            .collect();

        let ent_toggle = cx.entity().clone();
        let ent_dismiss = cx.entity().clone();
        let ent_terms = cx.entity().clone();
        let ent_sec = cx.entity().clone();
        crate::layout::sidebar::render(
            crate::layout::sidebar::SidebarShellProps {
                menu: crate::components::sidebar_menu::SidebarMenuProps {
                    groups,
                    rail,
                    open_popover_group: self.open_rail_group,
                    scroll_handle: self.sidebar_scroll.clone(),
                    on_toggle_group: std::rc::Rc::new(move |index, _w, cx| {
                        ent_toggle.update(cx, |this, cx| this.toggle_rail_group(index, cx));
                    }),
                    on_dismiss_popover: std::rc::Rc::new(move |_w, cx| {
                        ent_dismiss.update(cx, |this, cx| this.dismiss_nav_popover(cx));
                    }),
                },
                lang,
                footer_height: FOOTER_HEIGHT,
                on_open_terms: std::rc::Rc::new(move |_ev, _w, cx| {
                    ent_terms.update(cx, |this, cx| {
                        this.open_slideover(SlideoverKind::Terms);
                        cx.notify();
                    });
                }),
                on_open_security: std::rc::Rc::new(move |_ev, _w, cx| {
                    ent_sec.update(cx, |this, cx| {
                        this.open_slideover(SlideoverKind::Security);
                        cx.notify();
                    });
                }),
            },
            theme,
        )
    }

    fn status_bar(&self, theme: &Theme) -> impl IntoElement {
        let lang = self.settings.language;
        let refreshed = self.refreshed_at.clone().unwrap_or_else(|| "-".to_owned());
        let connection = connection_label(&self.connection, lang);
        let ready = self
            .summary
            .as_ref()
            .map(|summary| format!("{}/{}", summary.services.ready, summary.services.total))
            .unwrap_or_else(|| "-".to_owned());
        let status_line = format!(
            "{} · {} · {}",
            t(lang, "status.refreshed").replace("{}", &refreshed),
            connection,
            t(lang, "status.ready").replace("{}", &ready)
        );
        let api = crate::config_value("TM_TRADING_API_URL")
            .unwrap_or_else(|| self.settings.api_url.clone());
        let storage_hint = t(lang, "status.api").replace("{}", &api);
        crate::layout::status_bar::render(FOOTER_HEIGHT, status_line, storage_hint, theme)
    }

    fn content(&mut self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        match self.screen {
            Screen::Overview => self.overview_screen(theme, cx),
            Screen::Market => self.market_screen(theme, cx),
            Screen::Chart => self.chart_screen(theme, cx),
            Screen::Signals => self.signals_screen(theme, cx),
            Screen::News => self.news_screen(theme, cx),
            Screen::Briefings => self.briefings_screen(theme, cx),
            Screen::Providers => self.providers_screen(theme, cx),
            Screen::Notifications => self.notifications_screen(theme, cx),
            Screen::Diagnostics => self.diagnostics_screen(theme, cx),
            Screen::Watchlists => self.watchlists_screen(theme, cx),
            Screen::Settings => self.settings_screen(theme, cx),
        }
    }

    fn page_title(&self, theme: &Theme) -> impl IntoElement {
        let lang = self.settings.language;
        page_header::render(
            t(lang, self.screen.label_key()),
            Some(t(lang, self.screen.desc_key()).into()),
            theme,
            None,
        )
    }
}

impl Focusable for AppView {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for AppView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use gpui_kit::component::WindowExt as _;
        use gpui_kit::component::notification::Notification;
        for (kind, message) in std::mem::take(&mut self.pending_notifications) {
            let note = match kind {
                ToastKind::Info => Notification::info(message),
                ToastKind::Success => Notification::success(message),
                ToastKind::Warning => Notification::warning(message),
                ToastKind::Danger => Notification::error(message),
            };
            window.push_notification(note, cx);
        }
        let theme = self.theme();
        let lang = self.settings.language;

        let mut root = div()
            .id("app-root")
            .role(Role::Region)
            .key_context("App")
            .track_focus(&self.focus_handle)
            .size_full()
            .flex()
            .flex_col()
            .bg(linear_gradient(
                135.,
                linear_color_stop(theme.bg, 0.),
                linear_color_stop(theme.bg_alt, 1.),
            ))
            .text_color(theme.text)
            .on_action(cx.listener(|this, _: &ShowOverview, _w, cx| {
                this.go_to(Screen::Overview, cx);
            }))
            .on_action(cx.listener(|this, _: &ShowMarket, _w, cx| {
                this.go_to(Screen::Market, cx);
            }))
            .on_action(cx.listener(|this, _: &ShowSignals, _w, cx| {
                this.go_to(Screen::Signals, cx);
            }))
            .on_action(cx.listener(|this, _: &ShowNews, _w, cx| {
                this.go_to(Screen::News, cx);
            }))
            .on_action(cx.listener(|this, _: &ShowBriefings, _w, cx| {
                this.go_to(Screen::Briefings, cx);
            }))
            .on_action(cx.listener(|this, _: &ShowProviders, _w, cx| {
                this.go_to(Screen::Providers, cx);
            }))
            .on_action(cx.listener(|this, _: &ShowNotifications, _w, cx| {
                this.go_to(Screen::Notifications, cx);
            }))
            .on_action(cx.listener(|this, _: &ShowDiagnostics, _w, cx| {
                this.go_to(Screen::Diagnostics, cx);
            }))
            .on_action(cx.listener(|this, _: &ShowWatchlists, _w, cx| {
                this.go_to(Screen::Watchlists, cx);
            }))
            .on_action(cx.listener(|this, _: &ShowSettings, _w, cx| {
                this.go_to(Screen::Settings, cx);
            }))
            .on_action(cx.listener(|this, _: &Refresh, _w, cx| {
                this.push_toast(ToastKind::Info, t(this.settings.language, "common.refresh"));
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &DismissOverlay, window, cx| {
                this.close_top_overlay(window, cx);
            }))
            .on_action(cx.listener(|_this, _: &OpenCommandPalette, _w, _cx| {}))
            .child(titlebar::render(
                cx.entity(),
                &theme,
                lang,
                self.window_maximized,
                self.close_hovered,
                t(lang, self.screen.label_key()),
                self.visible_sidebar_mode(),
            ));

        if let Some(error) = crate::startup_error() {
            root = root.child(div().px(px(16.)).pt(px(10.)).child(alert::banner(
                alert::AlertKind::Danger,
                Some(t(lang, "status.config_error").into()),
                format!("{error}. {}", t(lang, "status.config_hint")),
                &theme,
            )));
        }

        root = root.child(
            div()
                .flex_1()
                .min_h(px(0.))
                .flex()
                .when(
                    self.visible_sidebar_mode() != SidebarMode::Hidden,
                    |style| style.child(self.sidebar(&theme, cx)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .h_full()
                        .flex()
                        .flex_col()
                        .child({
                            let content_scroll = self.content_scroll.clone();
                            div()
                                .relative()
                                .flex_1()
                                .min_h(px(0.))
                                .w_full()
                                .child(
                                    div()
                                        .id("app-content-scroll")
                                        .size_full()
                                        .overflow_y_scroll()
                                        .track_scroll(&content_scroll)
                                        .child(div().p(px(20.)).child(self.content(&theme, cx))),
                                )
                                .child(widgets::scrollbar_overlay(
                                    "app-scrollbar",
                                    content_scroll,
                                    theme,
                                ))
                        })
                        .child(self.status_bar(&theme)),
                ),
        );

        if let Some(kind) = self.slideover.clone() {
            let (title, subtitle) = match &kind {
                SlideoverKind::Research(_) => (
                    t(lang, "signals.detail_title").to_owned(),
                    t(lang, "signals.subtitle").to_owned(),
                ),
                SlideoverKind::News(_) => (
                    t(lang, "news.detail_title").to_owned(),
                    t(lang, "news.subtitle").to_owned(),
                ),
                SlideoverKind::Briefing(_) => (
                    t(lang, "briefings.detail_title").to_owned(),
                    t(lang, "briefings.subtitle").to_owned(),
                ),
                SlideoverKind::Terms => (
                    t(lang, "terms.title").to_owned(),
                    t(lang, "terms").to_owned(),
                ),
                SlideoverKind::Security => (
                    t(lang, "security.title").to_owned(),
                    t(lang, "security").to_owned(),
                ),
                SlideoverKind::ServicesManager => (
                    t(lang, "services_mgr.title").to_owned(),
                    t(lang, "services_mgr.subtitle").to_owned(),
                ),
            };
            let body = self.slideover_body(&kind, &theme, cx);
            root = root.child(slideover::panel(
                &theme,
                lang,
                title,
                subtitle,
                cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.close_top_overlay(window, cx);
                }),
                cx.listener(|this, _: &MouseDownEvent, window, cx| {
                    this.close_top_overlay(window, cx);
                }),
                body,
                None,
                self.slideover_scroll.clone(),
            ));
        }

        if let Some(active) = self.dialog.clone() {
            let spec = active.spec;
            root = root.child(dialog::overlay(
                &theme,
                lang,
                spec,
                active.busy,
                active.error,
                cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.close_top_overlay(window, cx);
                }),
                cx.listener(|this, _: &MouseDownEvent, window, cx| {
                    this.close_top_overlay(window, cx);
                }),
                cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.confirm_dialog(window, cx);
                }),
            ));
        }

        if self.open_service_menu.is_some() || self.tf_menu_open {
            root = root.child(dropdown_menu::click_away_backdrop(cx.listener(
                |this, _: &MouseDownEvent, _w, cx| {
                    this.open_service_menu = None;
                    this.service_menu_pos = None;
                    this.tf_menu_open = false;
                    cx.notify();
                },
            )));
        }

        root
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_symbols() {
        assert_eq!(parse_symbols(" btcusdt, ,ETHUSDT "), ["btcusdt", "ETHUSDT"]);
        assert!(parse_symbols("  ").is_empty());
    }
}
