use std::collections::BTreeSet;
use std::time::Duration;

use chrono::Local;
use crossbeam::channel::{Receiver, Sender, unbounded};
use gpui::{
    AnyElement, ClickEvent, Context, Entity, FocusHandle, Focusable, FontWeight, Hsla,
    MouseDownEvent, Render, Role, ScrollHandle, SharedString, Subscription, Window,
    WindowAppearance, actions, div, linear_color_stop, linear_gradient, prelude::*, px,
};

use crate::components::icons::Icon;
use crate::components::input::TextInput;
use crate::components::theme::Theme;
use crate::components::{
    alert, card, dialog, empty_state, page_header, slideover, titlebar, widgets,
};
use crate::i18n::t;
use crate::services::settings::{
    ACCENT_PRESETS, AppStyle, Language, Settings, SidebarMode, ThemeMode,
};
use crate::services::storage::AppPaths;
use gpui_kit::component::chart::CandlestickChart;
use tm_trading_api_client::{ManagementApiClient, new_idempotency_key};
use tm_trading_contracts::{
    AiBriefingDto, AiBriefingQueryDto, AiBriefingTaskDto, AiJobDto, AiJobQueryDto, AiJobStatusDto,
    AiJobTaskDto, AiModelDto, AiTaskRouteDto, DashboardSummaryDto, MarketCandleDto,
    MarketCandlesDto, MarketFundingDto, MarketIntelligenceDto, MarketLiquidationDto,
    MarketOverviewDto, MarketPulseDto, MarketStateDto, NewAiJobDto, NewAiModelDto,
    NewAiProviderProfileDto, NewAiTaskRouteDto, NewsClusterQueryDto, NewsDirectionDto,
    NewsFreshnessDto, NewsHealthStateDto, NewsLevelDto, NewsQueryDto, NotificationChannelDto,
    NotificationLogQueryDto, NotificationOutboxQueryDto, NotificationOutboxSummaryDto,
    NotificationPriorityDto, NotificationStateDto, NotificationSummaryQueryDto, OperationActionDto,
    OperationResponse, OperationStatusDto, ReadinessDto, ResearchEventDto, ResearchEventQueryDto,
    ResearchFreshnessDto, ResearchQualityDto, SendTestNotificationRequest,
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
    fn label_key(self) -> &'static str {
        match self {
            Screen::Overview => "nav.overview",
            Screen::Market => "nav.market",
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
}

impl PartialEq for SlideoverKind {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (SlideoverKind::Research(a), SlideoverKind::Research(b)) => a == b,
            (SlideoverKind::News(a), SlideoverKind::News(b)) => a == b,
            (SlideoverKind::Briefing(a), SlideoverKind::Briefing(b)) => a == b,
            (SlideoverKind::Terms, SlideoverKind::Terms) => true,
            (SlideoverKind::Security, SlideoverKind::Security) => true,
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
}

#[derive(Clone)]
struct ActiveDialog {
    kind: DialogKind,
    spec: dialog::DialogSpec,
    busy: bool,
    error: Option<SharedString>,
}

enum WorkerCommand {
    Operation {
        service_instance_id: String,
        action: OperationActionDto,
    },
    ClearRetryBlock {
        service_instance_id: String,
    },
    WatchlistCreate {
        name: String,
        symbols: Vec<String>,
    },
    WatchlistReplace {
        watchlist_id: String,
        symbols: Vec<String>,
    },
    WatchlistDelete {
        watchlist_id: String,
    },
    OpenResearch {
        event_id: String,
    },
    OpenNews {
        news_id: String,
    },
    OpenBriefing {
        briefing_id: String,
    },
    RequestBriefing {
        research_event_id: String,
    },
    TestProvider {
        id: String,
    },
    TestModel {
        id: String,
    },
    CreateProvider(NewAiProviderProfileDto),
    DeleteProvider(String),
    CreateModel {
        provider_id: String,
        request: NewAiModelDto,
    },
    DeleteModel(String),
    CreateRoute(NewAiTaskRouteDto),
    DeleteRoute(String),
    SendTestNotification {
        chat_id: Option<String>,
        message: Option<String>,
    },
    GenerateSupportBundle,
    SelectChart {
        symbol: String,
    },
}

enum WorkerUpdate {
    Connection(ConnectionState),
    Services(Vec<ServiceSnapshot>),
    Summary(Result<DashboardSummaryDto, String>),
    RefreshedAt(String),
    Watchlists(Result<Vec<WatchlistDto>, String>),
    MarketOverview(Result<MarketOverviewDto, String>),
    MarketPulse(Result<MarketPulseDto, String>),
    MarketCandles(Result<MarketCandlesDto, String>),
    Funding(Option<MarketFundingDto>),
    Liquidations(Vec<MarketLiquidationDto>),
    Intelligence(Option<MarketIntelligenceDto>),
    ResearchList(Result<Vec<ResearchEventDto>, String>),
    ResearchDetail(Result<ResearchEventDto, String>),
    NewsList(Result<Vec<tm_trading_contracts::NewsItemDto>, String>),
    NewsSources(Result<Vec<tm_trading_contracts::NewsSourceDto>, String>),
    NewsClusters(Result<Vec<tm_trading_contracts::NewsClusterDto>, String>),
    NewsDetail(Result<tm_trading_contracts::NewsItemDto, String>),
    BriefingsList(Result<Vec<AiBriefingDto>, String>),
    BriefingsJobs(Result<Vec<AiJobDto>, String>),
    BriefingDetail(Result<AiBriefingDto, String>),
    Providers(Result<Vec<tm_trading_contracts::AiProviderProfileDto>, String>),
    ProviderTest {
        id: String,
        result: Result<tm_trading_contracts::AiProviderProfileDto, String>,
    },
    Models(Result<Vec<AiModelDto>, String>),
    ModelTest {
        id: String,
        result: Result<AiModelDto, String>,
    },
    Routes(Result<Vec<AiTaskRouteDto>, String>),
    NotificationOutbox(Result<Vec<tm_trading_contracts::NotificationOutboxItemDto>, String>),
    NotificationLogs(Result<Vec<tm_trading_contracts::NotificationLogItemDto>, String>),
    NotificationSummary(Result<NotificationOutboxSummaryDto, String>),
    TestNotification(Result<SendTestNotificationResponse, String>),
    Diagnostics(Result<SystemDiagnosticsDto, String>),
    SupportBundle(Result<SupportBundleDto, String>),
    Operation(Result<OperationResponse, String>),
    Toast {
        kind: ToastKind,
        key: &'static str,
        arg: Option<String>,
    },
    ActionFailed(String),
}

fn spawn_worker(
    api_url: String,
    token: String,
    default_symbols: Vec<String>,
    cmd_rx: Receiver<WorkerCommand>,
) -> Receiver<WorkerUpdate> {
    let (upd_tx, upd_rx) = unbounded();
    let spawn_tx = upd_tx.clone();
    let spawn = std::thread::Builder::new()
        .name("tm-trading-api".to_owned())
        .spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build();
            let Ok(runtime) = runtime else {
                let _ = upd_tx.send(WorkerUpdate::Connection(ConnectionState::Disconnected(
                    "tokio runtime could not start".to_owned(),
                )));
                return;
            };
            runtime.block_on(async move {
                let client = match ManagementApiClient::new(&api_url, &token) {
                    Ok(client) => client,
                    Err(error) => {
                        let _ = upd_tx.send(WorkerUpdate::Connection(
                            ConnectionState::Disconnected(error.to_string()),
                        ));
                        return;
                    }
                };
                let mut tick: u64 = 0;
                let mut pending_operation: Option<String> = None;
                // Symbol picked on the market screen; the chart follows it until the
                // user picks another one.
                let mut chart_symbol: Option<String> = None;
                loop {
                    while let Ok(command) = cmd_rx.try_recv() {
                        match command {
                            WorkerCommand::Operation {
                                service_instance_id,
                                action,
                            } => {
                                let key = new_idempotency_key();
                                match client
                                    .create_operation(&service_instance_id, action, &key)
                                    .await
                                {
                                    Ok(created) => {
                                        pending_operation = Some(created.operation_id.clone());
                                        let _ = upd_tx.send(WorkerUpdate::Operation(Ok(created)));
                                    }
                                    Err(error) => {
                                        let _ = upd_tx
                                            .send(WorkerUpdate::Operation(Err(error.to_string())));
                                    }
                                }
                            }
                            WorkerCommand::ClearRetryBlock {
                                service_instance_id,
                            } => {
                                let key = new_idempotency_key();
                                match client
                                    .create_operation(
                                        &service_instance_id,
                                        OperationActionDto::ClearRetryBlock,
                                        &key,
                                    )
                                    .await
                                {
                                    Ok(created) => {
                                        pending_operation = Some(created.operation_id.clone());
                                        let _ = upd_tx.send(WorkerUpdate::Operation(Ok(created)));
                                    }
                                    Err(error) => {
                                        let _ = upd_tx
                                            .send(WorkerUpdate::Operation(Err(error.to_string())));
                                    }
                                }
                            }
                            WorkerCommand::WatchlistCreate { name, symbols } => {
                                match client.create_watchlist(&name, &symbols).await {
                                    Ok(_) => {
                                        let _ = upd_tx.send(WorkerUpdate::Toast {
                                            kind: ToastKind::Success,
                                            key: "toast.watchlist_created",
                                            arg: Some(name),
                                        });
                                    }
                                    Err(error) => {
                                        let _ = upd_tx
                                            .send(WorkerUpdate::ActionFailed(error.to_string()));
                                    }
                                }
                            }
                            WorkerCommand::WatchlistReplace {
                                watchlist_id,
                                symbols,
                            } => match client
                                .replace_watchlist_symbols(&watchlist_id, &symbols)
                                .await
                            {
                                Ok(_) => {
                                    let _ = upd_tx.send(WorkerUpdate::Toast {
                                        kind: ToastKind::Success,
                                        key: "toast.watchlist_updated",
                                        arg: None,
                                    });
                                }
                                Err(error) => {
                                    let _ =
                                        upd_tx.send(WorkerUpdate::ActionFailed(error.to_string()));
                                }
                            },
                            WorkerCommand::WatchlistDelete { watchlist_id } => {
                                match client.delete_watchlist(&watchlist_id).await {
                                    Ok(()) => {
                                        let _ = upd_tx.send(WorkerUpdate::Toast {
                                            kind: ToastKind::Success,
                                            key: "toast.watchlist_deleted",
                                            arg: None,
                                        });
                                    }
                                    Err(error) => {
                                        let _ = upd_tx
                                            .send(WorkerUpdate::ActionFailed(error.to_string()));
                                    }
                                }
                            }
                            WorkerCommand::OpenResearch { event_id } => {
                                match client.get_research_event(&event_id).await {
                                    Ok(event) => {
                                        let _ =
                                            upd_tx.send(WorkerUpdate::ResearchDetail(Ok(event)));
                                    }
                                    Err(error) => {
                                        let _ = upd_tx.send(WorkerUpdate::ResearchDetail(Err(
                                            error.to_string(),
                                        )));
                                    }
                                }
                            }
                            WorkerCommand::OpenNews { news_id } => {
                                match client.get_news_item(&news_id).await {
                                    Ok(item) => {
                                        let _ = upd_tx.send(WorkerUpdate::NewsDetail(Ok(item)));
                                    }
                                    Err(error) => {
                                        let _ = upd_tx
                                            .send(WorkerUpdate::NewsDetail(Err(error.to_string())));
                                    }
                                }
                            }
                            WorkerCommand::OpenBriefing { briefing_id } => {
                                match client.get_ai_briefing(&briefing_id).await {
                                    Ok(briefing) => {
                                        let _ =
                                            upd_tx.send(WorkerUpdate::BriefingDetail(Ok(briefing)));
                                    }
                                    Err(error) => {
                                        let _ = upd_tx.send(WorkerUpdate::BriefingDetail(Err(
                                            error.to_string(),
                                        )));
                                    }
                                }
                            }
                            WorkerCommand::RequestBriefing { research_event_id } => {
                                let request = NewAiJobDto {
                                    task: AiJobTaskDto::ResearchExplanation,
                                    research_event_ids: vec![research_event_id],
                                    news_item_ids: Vec::new(),
                                    idempotency_key: None,
                                };
                                match client.create_ai_job(&request).await {
                                    Ok(_) => {
                                        let _ = upd_tx.send(WorkerUpdate::Toast {
                                            kind: ToastKind::Success,
                                            key: "signals.request_sent",
                                            arg: None,
                                        });
                                    }
                                    Err(error) => {
                                        let _ = upd_tx
                                            .send(WorkerUpdate::ActionFailed(error.to_string()));
                                    }
                                }
                            }
                            WorkerCommand::SelectChart { symbol } => {
                                chart_symbol = Some(symbol.clone());
                                let _ = upd_tx.send(WorkerUpdate::MarketCandles(
                                    client
                                        .market_candles(&symbol, "1m", 60)
                                        .await
                                        .map_err(|e| e.to_string()),
                                ));
                            }
                            WorkerCommand::TestProvider { id } => {
                                let result = client
                                    .test_ai_provider_profile(&id)
                                    .await
                                    .map_err(|e| e.to_string());
                                let _ = upd_tx.send(WorkerUpdate::ProviderTest { id, result });
                            }
                            WorkerCommand::TestModel { id } => {
                                let result =
                                    client.test_ai_model(&id).await.map_err(|e| e.to_string());
                                let _ = upd_tx.send(WorkerUpdate::ModelTest { id, result });
                            }
                            WorkerCommand::CreateProvider(request) => {
                                match client.create_ai_provider_profile(&request).await {
                                    Ok(_) => {
                                        let _ = upd_tx.send(WorkerUpdate::Toast {
                                            kind: ToastKind::Success,
                                            key: "toast.provider_created",
                                            arg: None,
                                        });
                                    }
                                    Err(error) => {
                                        let _ = upd_tx
                                            .send(WorkerUpdate::ActionFailed(error.to_string()));
                                    }
                                }
                            }
                            WorkerCommand::DeleteProvider(id) => {
                                match client.delete_ai_provider_profile(&id).await {
                                    Ok(()) => {
                                        let _ = upd_tx.send(WorkerUpdate::Toast {
                                            kind: ToastKind::Success,
                                            key: "toast.provider_deleted",
                                            arg: None,
                                        });
                                    }
                                    Err(error) => {
                                        let _ = upd_tx
                                            .send(WorkerUpdate::ActionFailed(error.to_string()));
                                    }
                                }
                            }
                            WorkerCommand::CreateModel {
                                provider_id,
                                request,
                            } => match client.create_ai_model(&provider_id, &request).await {
                                Ok(_) => {
                                    let _ = upd_tx.send(WorkerUpdate::Toast {
                                        kind: ToastKind::Success,
                                        key: "toast.model_created",
                                        arg: None,
                                    });
                                }
                                Err(error) => {
                                    let _ =
                                        upd_tx.send(WorkerUpdate::ActionFailed(error.to_string()));
                                }
                            },
                            WorkerCommand::DeleteModel(id) => {
                                match client.delete_ai_model(&id).await {
                                    Ok(()) => {
                                        let _ = upd_tx.send(WorkerUpdate::Toast {
                                            kind: ToastKind::Success,
                                            key: "toast.model_deleted",
                                            arg: None,
                                        });
                                    }
                                    Err(error) => {
                                        let _ = upd_tx
                                            .send(WorkerUpdate::ActionFailed(error.to_string()));
                                    }
                                }
                            }
                            WorkerCommand::CreateRoute(request) => {
                                match client.create_ai_task_route(&request).await {
                                    Ok(_) => {
                                        let _ = upd_tx.send(WorkerUpdate::Toast {
                                            kind: ToastKind::Success,
                                            key: "toast.route_created",
                                            arg: None,
                                        });
                                    }
                                    Err(error) => {
                                        let _ = upd_tx
                                            .send(WorkerUpdate::ActionFailed(error.to_string()));
                                    }
                                }
                            }
                            WorkerCommand::DeleteRoute(task) => {
                                match client.delete_ai_task_route(&task).await {
                                    Ok(()) => {
                                        let _ = upd_tx.send(WorkerUpdate::Toast {
                                            kind: ToastKind::Success,
                                            key: "toast.route_deleted",
                                            arg: None,
                                        });
                                    }
                                    Err(error) => {
                                        let _ = upd_tx
                                            .send(WorkerUpdate::ActionFailed(error.to_string()));
                                    }
                                }
                            }
                            WorkerCommand::SendTestNotification { chat_id, message } => {
                                let request = SendTestNotificationRequest { chat_id, message };
                                let result = client
                                    .send_test_notification(&request)
                                    .await
                                    .map_err(|e| e.to_string());
                                let _ = upd_tx.send(WorkerUpdate::TestNotification(result));
                            }
                            WorkerCommand::GenerateSupportBundle => {
                                let result = client
                                    .create_support_bundle()
                                    .await
                                    .map_err(|e| e.to_string());
                                let _ = upd_tx.send(WorkerUpdate::SupportBundle(result));
                            }
                        }
                    }

                    tick = tick.wrapping_add(1);

                    match client.list_services().await {
                        Ok(list) => {
                            let _ = upd_tx.send(WorkerUpdate::Services(list));
                            let _ =
                                upd_tx.send(WorkerUpdate::Connection(ConnectionState::Connected));
                        }
                        Err(error) => {
                            let _ = upd_tx.send(WorkerUpdate::Connection(
                                ConnectionState::Disconnected(error.to_string()),
                            ));
                        }
                    }

                    let _ = upd_tx.send(WorkerUpdate::Summary(
                        client.dashboard_summary().await.map_err(|e| e.to_string()),
                    ));

                    if let Some(operation_id) = pending_operation.clone() {
                        match client.get_operation(&operation_id).await {
                            Ok(current) => {
                                let finished = current.status.is_final();
                                let _ = upd_tx.send(WorkerUpdate::Operation(Ok(current)));
                                if finished {
                                    pending_operation = None;
                                }
                            }
                            Err(error) => {
                                let _ =
                                    upd_tx.send(WorkerUpdate::Operation(Err(error.to_string())));
                                pending_operation = None;
                            }
                        }
                    }

                    let watchlists_res = client.list_watchlists().await;
                    let symbols = match &watchlists_res {
                        Ok(list) => {
                            let mut set = BTreeSet::new();
                            for watchlist in list {
                                for symbol in &watchlist.symbols {
                                    set.insert(symbol.clone());
                                }
                            }
                            if set.is_empty() {
                                default_symbols.clone()
                            } else {
                                set.into_iter().collect()
                            }
                        }
                        Err(_) => default_symbols.clone(),
                    };
                    let _ = upd_tx.send(WorkerUpdate::Watchlists(
                        watchlists_res.map_err(|e| e.to_string()),
                    ));

                    let (overview, pulse) = tokio::join!(
                        client.market_overview(&symbols, "1m", 60),
                        client.market_pulse(&symbols, "1m", 60)
                    );
                    let _ = upd_tx.send(WorkerUpdate::MarketOverview(
                        overview.map_err(|e| e.to_string()),
                    ));
                    let _ =
                        upd_tx.send(WorkerUpdate::MarketPulse(pulse.map_err(|e| e.to_string())));

                    let chart_target = chart_symbol.clone().or_else(|| symbols.first().cloned());
                    if let Some(symbol) = chart_target {
                        let _ = upd_tx.send(WorkerUpdate::MarketCandles(
                            client
                                .market_candles(&symbol, "1m", 60)
                                .await
                                .map_err(|e| e.to_string()),
                        ));
                    }

                    let research_query = ResearchEventQueryDto {
                        limit: Some(25),
                        ..ResearchEventQueryDto::default()
                    };
                    let _ = upd_tx.send(WorkerUpdate::ResearchList(
                        client
                            .list_research_events(&research_query)
                            .await
                            .map(|list| list.events)
                            .map_err(|e| e.to_string()),
                    ));

                    let news_query = NewsQueryDto {
                        limit: Some(25),
                        ..NewsQueryDto::default()
                    };
                    let _ = upd_tx.send(WorkerUpdate::NewsList(
                        client
                            .list_news(&news_query)
                            .await
                            .map(|list| list.items)
                            .map_err(|e| e.to_string()),
                    ));

                    let briefing_query = AiBriefingQueryDto {
                        limit: Some(20),
                        ..AiBriefingQueryDto::default()
                    };
                    let _ = upd_tx.send(WorkerUpdate::BriefingsList(
                        client
                            .list_ai_briefings(&briefing_query)
                            .await
                            .map(|list| list.briefings)
                            .map_err(|e| e.to_string()),
                    ));

                    let job_query = AiJobQueryDto {
                        task: Some(AiJobTaskDto::ResearchExplanation),
                        limit: Some(20),
                    };
                    let _ = upd_tx.send(WorkerUpdate::BriefingsJobs(
                        client
                            .list_ai_jobs(&job_query)
                            .await
                            .map(|list| list.jobs)
                            .map_err(|e| e.to_string()),
                    ));

                    if tick % 5 == 1 {
                        let cluster_query = NewsClusterQueryDto::default();
                        let _ = upd_tx.send(WorkerUpdate::NewsSources(
                            client
                                .list_news_sources()
                                .await
                                .map(|list| list.sources)
                                .map_err(|e| e.to_string()),
                        ));
                        let _ = upd_tx.send(WorkerUpdate::NewsClusters(
                            client
                                .list_news_clusters(&cluster_query)
                                .await
                                .map(|list| list.clusters)
                                .map_err(|e| e.to_string()),
                        ));
                        let _ = upd_tx.send(WorkerUpdate::Providers(
                            client
                                .list_ai_provider_profiles()
                                .await
                                .map(|list| list.profiles)
                                .map_err(|e| e.to_string()),
                        ));
                        let _ = upd_tx.send(WorkerUpdate::Models(
                            client
                                .list_ai_models()
                                .await
                                .map(|list| list.models)
                                .map_err(|e| e.to_string()),
                        ));
                        let _ = upd_tx.send(WorkerUpdate::Routes(
                            client
                                .list_ai_task_routes()
                                .await
                                .map(|list| list.routes)
                                .map_err(|e| e.to_string()),
                        ));

                        let _ =
                            upd_tx.send(WorkerUpdate::Funding(client.market_funding().await.ok()));
                        let mut liquidations = Vec::new();
                        for symbol in symbols.iter().take(3) {
                            if let Ok(data) = client.market_liquidation(symbol).await {
                                liquidations.push(data);
                            }
                        }
                        let _ = upd_tx.send(WorkerUpdate::Liquidations(liquidations));
                        let _ = upd_tx.send(WorkerUpdate::Intelligence(
                            client.market_intelligence().await.ok(),
                        ));

                        let outbox_query = NotificationOutboxQueryDto {
                            limit: Some(20),
                            ..NotificationOutboxQueryDto::default()
                        };
                        let log_query = NotificationLogQueryDto {
                            limit: Some(20),
                            ..NotificationLogQueryDto::default()
                        };
                        let summary_query = NotificationSummaryQueryDto::default();
                        let _ = upd_tx.send(WorkerUpdate::NotificationOutbox(
                            client
                                .list_notification_outbox(&outbox_query)
                                .await
                                .map(|list| list.items)
                                .map_err(|e| e.to_string()),
                        ));
                        let _ = upd_tx.send(WorkerUpdate::NotificationSummary(
                            client
                                .notification_outbox_summary(&summary_query)
                                .await
                                .map_err(|e| e.to_string()),
                        ));
                        let _ = upd_tx.send(WorkerUpdate::NotificationLogs(
                            client
                                .list_notification_logs(&log_query)
                                .await
                                .map(|list| list.logs)
                                .map_err(|e| e.to_string()),
                        ));
                        let _ = upd_tx.send(WorkerUpdate::Diagnostics(
                            client.system_diagnostics().await.map_err(|e| e.to_string()),
                        ));
                    }

                    let _ = upd_tx.send(WorkerUpdate::RefreshedAt(
                        Local::now().format("%H:%M:%S").to_string(),
                    ));
                    tokio::time::sleep(Duration::from_secs(REFRESH_INTERVAL)).await;
                }
            });
        });
    if spawn.is_err() {
        let _ = spawn_tx.send(WorkerUpdate::Connection(ConnectionState::Disconnected(
            "worker thread could not start".to_owned(),
        )));
    }
    upd_rx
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
    dialog: Option<ActiveDialog>,
    slideover: Option<SlideoverKind>,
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
            screen: Screen::Overview,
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
            summary: None,
            summary_error: None,
            operation: None,
            command_error: None,
            watchlists: Vec::new(),
            watchlist_error: None,
            market_overview: None,
            market_candles: None,
            chart_symbol: None,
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
            dialog: None,
            slideover: None,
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
                WorkerUpdate::Connection(state) => self.connection = state,
                WorkerUpdate::Services(list) => self.services = list,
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
                    Ok(candles) => self.market_candles = Some(candles),
                    Err(error) => self.market_error = Some(error),
                },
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
                SlideoverKind::Terms | SlideoverKind::Security => {}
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

    fn overview_screen(&mut self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let theme = *theme;
        let lang = self.settings.language;
        let mut metric_row = div().flex().flex_row().flex_wrap().gap(px(12.)).w_full();
        if let Some(summary) = self.summary.clone() {
            metric_row = metric_row
                .child(card::metric(
                    t(lang, "overview.services"),
                    format!("{}/{}", summary.services.ready, summary.services.total),
                    t(lang, "overview.services_detail")
                        .replacen("{}", &summary.services.running.to_string(), 1)
                        .replacen("{}", &summary.services.degraded.to_string(), 1)
                        .replacen("{}", &summary.services.failed.to_string(), 1)
                        .replacen("{}", &summary.services.stopped.to_string(), 1),
                    &theme,
                ))
                .child(card::metric(
                    t(lang, "overview.market"),
                    summary.market.tracked_symbols.to_string(),
                    t(lang, "overview.market_detail")
                        .replacen("{}", &summary.market.tracked_symbols.to_string(), 1)
                        .replacen("{}", &summary.market.total_candles.to_string(), 1),
                    &theme,
                ))
                .child(card::metric(
                    t(lang, "overview.research"),
                    summary.research.events_24h.to_string(),
                    t(lang, "overview.research_detail")
                        .replacen("{}", &summary.research.total_events.to_string(), 1)
                        .replacen("{}", &summary.research.events_24h.to_string(), 1),
                    &theme,
                ))
                .child(card::metric(
                    t(lang, "overview.news"),
                    summary.news.total_articles.to_string(),
                    t(lang, "overview.news_detail")
                        .replacen("{}", &summary.news.total_articles.to_string(), 1)
                        .replacen("{}", &summary.news.articles_24h.to_string(), 1)
                        .replacen("{}", &summary.news.active_sources.to_string(), 1)
                        .replacen("{}", &summary.news.total_sources.to_string(), 1),
                    &theme,
                ))
                .child(card::metric(
                    t(lang, "overview.ai"),
                    summary.ai.total_briefings.to_string(),
                    t(lang, "overview.ai_detail")
                        .replacen("{}", &summary.ai.queued_jobs.to_string(), 1)
                        .replacen("{}", &summary.ai.running_jobs.to_string(), 1)
                        .replacen("{}", &summary.ai.total_briefings.to_string(), 1),
                    &theme,
                ))
                .child(card::metric(
                    t(lang, "overview.notifications"),
                    summary.notifications.queued.to_string(),
                    t(lang, "overview.notifications_detail")
                        .replacen("{}", &summary.notifications.queued.to_string(), 1)
                        .replacen("{}", &summary.notifications.sent.to_string(), 1)
                        .replacen("{}", &summary.notifications.failed.to_string(), 1),
                    &theme,
                ));
        } else if self.summary_error.is_some() {
            metric_row = metric_row.child(card::metric(t(lang, "common.empty"), "—", "", &theme));
        } else {
            metric_row = metric_row.child(card::metric(t(lang, "common.loading"), "—", "", &theme));
        }

        let mut body = div().flex().flex_col().gap(px(16.)).w_full();
        body = body.child(self.page_title(&theme));
        if let Some(error) = &self.startup_error_banner() {
            body = body.child(alert::banner(
                alert::AlertKind::Danger,
                Some(t(lang, "status.config_error").into()),
                error.clone(),
                &theme,
            ));
        }
        if let Some(error) = &self.summary_error {
            body = body.child(alert::banner(
                alert::AlertKind::Danger,
                Some(t(lang, "common.error").into()),
                t(lang, "error.failed").replace("{}", error),
                &theme,
            ));
        }
        body = body.child(metric_row);

        // Market pulse + service fleet side by side.
        let pulse = panel(
            &theme,
            t(lang, "overview.market_pulse"),
            self.market_pulse
                .as_ref()
                .map(|p| t(lang, "market.timeframe").replace("{}", &p.timeframe)),
            None,
            self.market_pulse_table(&theme),
        );
        let fleet = panel(
            &theme,
            t(lang, "overview.fleet"),
            Some(format!("{}/{}", self.ready_count(), self.services.len())),
            Some(
                widgets::secondary_button(
                    "overview-fleet-actions",
                    t(lang, "overview.view_all"),
                    &theme,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                    this.go_to(Screen::Market, cx);
                }))
                .into_any_element(),
            ),
            self.services_table(&theme, cx),
        );
        body = body.child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap(px(16.))
                .w_full()
                .child(div().w(px(420.)).flex_none().child(pulse))
                .child(div().flex_1().min_w(px(570.)).child(fleet)),
        );

        let watchlist_body = if self.watchlists.is_empty() {
            empty_state::view(
                Icon::List,
                t(lang, "empty.watchlists"),
                t(lang, "empty.watchlists_hint"),
                None,
                &theme,
            )
            .into_any_element()
        } else {
            let mut list = div().flex().flex_col().gap(px(8.)).w_full();
            for watchlist in self.watchlists.iter().take(6) {
                let mut chips = div().flex().flex_row().flex_wrap().gap(px(6.));
                for symbol in watchlist.symbols.iter().take(12) {
                    chips = chips.child(widgets::badge(
                        symbol.clone(),
                        theme.text,
                        theme.surface_hover,
                        &theme,
                    ));
                }
                list = list.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .child(
                            div()
                                .text_size(px(12.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.text)
                                .child(watchlist.name.clone()),
                        )
                        .child(chips),
                );
            }
            list.into_any_element()
        };
        let watchlists_panel = panel(
            &theme,
            t(lang, "overview.watchlists"),
            None,
            Some(
                widgets::secondary_button(
                    "overview-manage-watchlists",
                    t(lang, "overview.manage"),
                    &theme,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                    this.go_to(Screen::Watchlists, cx);
                }))
                .into_any_element(),
            ),
            watchlist_body,
        );
        body = body.child(watchlists_panel);

        if let Some(operation) = self.operation.clone() {
            let mut op_body = div().flex().flex_col().gap(px(6.)).w_full();
            op_body = op_body.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(widgets::badge(
                        operation_status_label(operation.status, lang),
                        status_color(&theme, operation.status),
                        theme.surface_hover,
                        &theme,
                    ))
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme.muted)
                            .child(operation.operation_id.clone()),
                    ),
            );
            if let Some(summary) = operation.result_summary.clone() {
                op_body = op_body.child(
                    div()
                        .text_size(px(12.))
                        .text_color(theme.text)
                        .child(summary),
                );
            } else if let Some(error) = operation.redacted_error.clone() {
                op_body = op_body.child(
                    div()
                        .text_size(px(12.))
                        .text_color(theme.danger)
                        .child(error),
                );
            } else {
                op_body = op_body.child(
                    div()
                        .text_size(px(12.))
                        .text_color(theme.muted)
                        .child(t(lang, "overview.operation_pending")),
                );
            }
            if let Some(error) = &self.command_error {
                op_body = op_body.child(
                    div()
                        .text_size(px(11.))
                        .text_color(theme.danger)
                        .child(error.clone()),
                );
            }
            body = body.child(panel(
                &theme,
                t(lang, "overview.operation"),
                None,
                None,
                op_body,
            ));
        }

        body.into_any_element()
    }

    fn startup_error_banner(&self) -> Option<String> {
        crate::startup_error()
    }

    fn ready_count(&self) -> usize {
        self.services
            .iter()
            .filter(|service| service.readiness == ReadinessDto::Ready)
            .count()
    }

    fn market_pulse_table(&self, theme: &Theme) -> AnyElement {
        let theme = *theme;
        let lang = self.settings.language;
        let Some(pulse) = self.market_pulse.as_ref() else {
            return empty_state::view(
                Icon::Globe,
                t(lang, "empty.market"),
                t(lang, "empty.market_hint"),
                None,
                &theme,
            )
            .into_any_element();
        };
        if pulse.movers.is_empty() {
            return empty_state::view(
                Icon::Globe,
                t(lang, "empty.market"),
                t(lang, "empty.market_hint"),
                None,
                &theme,
            )
            .into_any_element();
        }
        let mut rows = vec![table_row(
            &theme,
            true,
            vec![
                text_cell(t(lang, "market.symbol"), 100., false, &theme),
                text_cell(t(lang, "market.last_close"), 100., true, &theme),
                text_cell(t(lang, "market.change"), 75., true, &theme),
                text_cell(t(lang, "market.status"), 80., false, &theme),
            ],
        )];
        for mover in pulse.movers.iter().take(8) {
            rows.push(table_row(
                &theme,
                false,
                vec![
                    div()
                        .w(px(100.))
                        .flex_none()
                        .truncate()
                        .text_size(px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.text)
                        .child(mover.symbol.clone())
                        .into_any_element(),
                    text_cell(format_number(mover.last_close), 100., true, &theme),
                    text_cell(format_percent(mover.change_percent), 75., true, &theme),
                    div()
                        .w(px(80.))
                        .flex_none()
                        .child(widgets::badge(
                            t(lang, market_state_key(mover.state)),
                            market_state_color(&theme, mover.state),
                            theme.surface_hover,
                            &theme,
                        ))
                        .into_any_element(),
                ],
            ));
        }
        div()
            .flex()
            .flex_col()
            .w_full()
            .children(rows)
            .into_any_element()
    }

    fn services_table(&self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let theme = *theme;
        let lang = self.settings.language;
        if self.services.is_empty() {
            return empty_state::view(
                Icon::Blocks,
                t(lang, "empty.services"),
                t(lang, "empty.services_hint"),
                None,
                &theme,
            )
            .into_any_element();
        }
        let mut rows = vec![table_row(
            &theme,
            true,
            vec![
                text_cell(t(lang, "service.definition"), 150., false, &theme),
                text_cell(t(lang, "service.observed"), 86., false, &theme),
                text_cell(t(lang, "service.readiness"), 90., false, &theme),
                text_cell(t(lang, "service.restarts"), 74., true, &theme),
                text_cell(t(lang, "service.actions"), 112., false, &theme),
            ],
        )];
        for (index, service) in self.services.iter().enumerate() {
            let definition = short_service_name(&service.service_definition_id);
            let observed_color = observed_state_color(&theme, service.observed_state.as_str());
            let readiness_color = readiness_color(&theme, service.readiness);
            let mut cells = vec![
                div()
                    .w(px(150.))
                    .min_w(px(0.))
                    .flex_none()
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.text)
                            .child(definition),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(9.))
                            .text_color(theme.muted)
                            .child(service.service_instance_id.clone()),
                    )
                    .into_any_element(),
                div()
                    .w(px(86.))
                    .flex_none()
                    .child(widgets::badge(
                        observed_state_label(service.observed_state.as_str(), lang),
                        observed_color,
                        theme.surface_hover,
                        &theme,
                    ))
                    .into_any_element(),
                div()
                    .w(px(90.))
                    .flex_none()
                    .child(widgets::badge(
                        readiness_label(service.readiness, lang),
                        readiness_color,
                        theme.surface_hover,
                        &theme,
                    ))
                    .into_any_element(),
                text_cell(service.restart_count.to_string(), 74., true, &theme),
            ];
            let inst_clear = service.service_instance_id.clone();
            let def_clear = service.service_definition_id.clone();
            let mut actions = div()
                .w(px(112.))
                .flex_none()
                .flex()
                .items_center()
                .gap(px(2.));
            let inst_start = service.service_instance_id.clone();
            let def_start = service.service_definition_id.clone();
            actions = actions.child(
                widgets::icon_button(
                    ("svc-start", index),
                    Icon::Rocket,
                    t(lang, "service.start"),
                    &theme,
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                    this.open_service_dialog(
                        inst_start.clone(),
                        def_start.clone(),
                        OperationActionDto::Start,
                        cx,
                    );
                })),
            );
            let inst_stop = service.service_instance_id.clone();
            let def_stop = service.service_definition_id.clone();
            actions = actions.child(
                widgets::icon_button(
                    ("svc-stop", index),
                    Icon::Square,
                    t(lang, "service.stop"),
                    &theme,
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                    this.open_service_dialog(
                        inst_stop.clone(),
                        def_stop.clone(),
                        OperationActionDto::Stop,
                        cx,
                    );
                })),
            );
            let inst_restart = service.service_instance_id.clone();
            let def_restart = service.service_definition_id.clone();
            actions = actions.child(
                widgets::icon_button(
                    ("svc-restart", index),
                    Icon::RefreshCw,
                    t(lang, "service.restart"),
                    &theme,
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                    this.open_service_dialog(
                        inst_restart.clone(),
                        def_restart.clone(),
                        OperationActionDto::Restart,
                        cx,
                    );
                })),
            );
            if service.retry_blocked {
                actions = actions.child(
                    widgets::icon_button(
                        ("svc-clear", index),
                        Icon::Check,
                        t(lang, "service.clear_retry"),
                        &theme,
                    )
                    .on_click(cx.listener(
                        move |this, _: &ClickEvent, _w, cx| {
                            this.open_service_dialog(
                                inst_clear.clone(),
                                def_clear.clone(),
                                OperationActionDto::ClearRetryBlock,
                                cx,
                            );
                        },
                    )),
                );
            }
            cells.push(actions.into_any_element());
            rows.push(table_row(&theme, false, cells));
        }
        div()
            .flex()
            .flex_col()
            .w_full()
            .children(rows)
            .into_any_element()
    }

    fn market_screen(&mut self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let theme = *theme;
        let lang = self.settings.language;
        let mut body = div().flex().flex_col().gap(px(16.)).w_full();
        body = body.child(self.page_title(&theme));
        if let Some(error) = &self.market_error {
            body = body.child(alert::banner(
                alert::AlertKind::Danger,
                Some(t(lang, "common.error").into()),
                t(lang, "error.failed").replace("{}", error),
                &theme,
            ));
        }
        let overview_body = if let Some(overview) = self.market_overview.clone() {
            let mut rows: Vec<AnyElement> = vec![
                table_row(
                    &theme,
                    true,
                    vec![
                        text_cell(t(lang, "market.symbol"), 110., false, &theme),
                        text_cell(t(lang, "market.last_close"), 100., true, &theme),
                        text_cell(t(lang, "market.change"), 86., true, &theme),
                        text_cell(t(lang, "market.high"), 90., true, &theme),
                        text_cell(t(lang, "market.low"), 90., true, &theme),
                        text_cell(t(lang, "market.volume"), 100., true, &theme),
                        text_cell(t(lang, "market.status"), 96., false, &theme),
                    ],
                )
                .into_any_element(),
            ];
            for (index, symbol) in overview.symbols.iter().enumerate() {
                let target = symbol.symbol.clone();
                rows.push(
                    div()
                        .id(("market-row", index))
                        .role(Role::Button)
                        .cursor_pointer()
                        .rounded(theme.r(6.))
                        .hover(move |style| style.bg(theme.surface_hover))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                            this.select_chart_symbol(target.clone(), cx);
                        }))
                        .child(table_row(
                            &theme,
                            false,
                            vec![
                                div()
                                    .w(px(110.))
                                    .flex_none()
                                    .truncate()
                                    .text_size(px(12.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.text)
                                    .child(symbol.symbol.clone())
                                    .into_any_element(),
                                text_cell(format_number(symbol.last_close), 100., true, &theme),
                                text_cell(format_percent(symbol.change_percent), 86., true, &theme),
                                text_cell(format_number(symbol.high), 90., true, &theme),
                                text_cell(format_number(symbol.low), 90., true, &theme),
                                text_cell(format_number(symbol.volume), 100., true, &theme),
                                div()
                                    .w(px(96.))
                                    .flex_none()
                                    .child(widgets::badge(
                                        t(lang, market_state_key(symbol.state)),
                                        market_state_color(&theme, symbol.state),
                                        theme.surface_hover,
                                        &theme,
                                    ))
                                    .into_any_element(),
                            ],
                        ))
                        .into_any_element(),
                );
            }
            div()
                .flex()
                .flex_col()
                .w_full()
                .children(rows)
                .into_any_element()
        } else {
            empty_state::view(
                Icon::Globe,
                t(lang, "empty.market"),
                t(lang, "empty.market_hint"),
                None,
                &theme,
            )
            .into_any_element()
        };
        let chart_body = self.market_chart_body(&theme, lang, cx);
        body = body.child(panel(
            &theme,
            t(lang, "market.chart_title"),
            self.market_candles
                .as_ref()
                .map(|series| format!("{} {}", series.symbol, series.timeframe)),
            None,
            chart_body,
        ));
        body = body.child(panel(
            &theme,
            t(lang, "market.overview_title"),
            self.market_overview
                .as_ref()
                .map(|o| t(lang, "market.timeframe").replace("{}", &o.timeframe)),
            None,
            overview_body,
        ));
        body = body.child(panel(
            &theme,
            t(lang, "market.pulse_title"),
            None,
            None,
            self.market_pulse_table(&theme),
        ));

        let funding_body = self.funding_body(&theme);
        body = body.child(panel(
            &theme,
            t(lang, "market.funding_title"),
            None,
            None,
            funding_body,
        ));

        let intel_body = self.intelligence_body(&theme);
        body = body.child(panel(
            &theme,
            t(lang, "market.intelligence_title"),
            None,
            None,
            intel_body,
        ));
        body.into_any_element()
    }

    /// Shows the candles of the symbol the user picked on the market screen.
    fn select_chart_symbol(&mut self, symbol: String, cx: &mut Context<Self>) {
        if self.market_candles.as_ref().map(|series| &series.symbol) == Some(&symbol)
            && self.chart_symbol.as_deref() == Some(symbol.as_str())
        {
            return;
        }
        self.chart_symbol = Some(symbol.clone());
        let _ = self.cmd_tx.send(WorkerCommand::SelectChart { symbol });
        cx.notify();
    }

    /// Candles for the selected symbol, drawn with the chart component that ships
    /// with `gpui-kit`, so the app adds no chart dependency.
    fn market_chart_body(
        &mut self,
        theme: &Theme,
        lang: Language,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *theme;
        let Some(series) = self.market_candles.clone() else {
            return empty_state::view(
                Icon::Globe,
                t(lang, "market.chart_empty"),
                t(lang, "market.chart_hint"),
                None,
                &theme,
            )
            .into_any_element();
        };
        if series.candles.is_empty() {
            return empty_state::view(
                Icon::Globe,
                t(lang, "market.chart_empty"),
                t(lang, "market.chart_hint"),
                None,
                &theme,
            )
            .into_any_element();
        }
        let label = format!(
            "{} {} — {}",
            series.symbol,
            series.timeframe,
            t(lang, "market.chart_title")
        );
        // The chart draws no price axis, so the visible range is stated in text next
        // to it; the hover tooltip gives the open, high, low and close of one candle.
        let series_high = series
            .candles
            .iter()
            .map(|candle| candle.high)
            .fold(f64::NEG_INFINITY, f64::max);
        let series_low = series
            .candles
            .iter()
            .map(|candle| candle.low)
            .fold(f64::INFINITY, f64::min);
        let last_close = series
            .candles
            .last()
            .map(|candle| candle.close)
            .unwrap_or_default();
        let range_line = format!(
            "{} — H {} · L {} · {}",
            format_number(Some(last_close)),
            format_number(Some(series_high)),
            format_number(Some(series_low)),
            t(lang, "market.chart_last")
        );
        // One label per six candles keeps the axis readable at any length.
        let tick_margin = (series.candles.len() / 6).max(1);
        let active_symbol = series.symbol.clone();
        let picker_symbols: Vec<String> = self
            .market_overview
            .as_ref()
            .map(|overview| {
                overview
                    .symbols
                    .iter()
                    .map(|symbol| symbol.symbol.clone())
                    .collect()
            })
            .unwrap_or_default();
        let mut symbol_picker = div().flex().flex_row().flex_wrap().gap(px(6.)).w_full();
        for (index, symbol) in picker_symbols.iter().enumerate() {
            let is_active = symbol == &active_symbol;
            let target = symbol.clone();
            symbol_picker = symbol_picker.child(
                div()
                    .id(("chart-symbol", index))
                    .role(Role::Button)
                    .flex_none()
                    .px(px(8.))
                    .py(px(3.))
                    .rounded(theme.r(6.))
                    .border_1()
                    .border_color(if is_active {
                        theme.accent
                    } else {
                        theme.border
                    })
                    .bg(if is_active {
                        theme.surface_hover
                    } else {
                        theme.surface
                    })
                    .text_size(px(11.))
                    .font_weight(if is_active {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::NORMAL
                    })
                    .text_color(if is_active { theme.text } else { theme.muted })
                    .cursor_pointer()
                    .hover(move |style| style.bg(theme.surface_hover))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                        this.select_chart_symbol(target.clone(), cx);
                    }))
                    .child(symbol.clone()),
            );
        }
        let chart = CandlestickChart::new(series.candles.clone())
            .id("market-candles-chart")
            .accessibility_label(SharedString::from(label))
            .x(|candle: &MarketCandleDto| {
                SharedString::from(candle.open_time.format("%H:%M").to_string())
            })
            .open(|candle: &MarketCandleDto| candle.open)
            .high(|candle: &MarketCandleDto| candle.high)
            .low(|candle: &MarketCandleDto| candle.low)
            .close(|candle: &MarketCandleDto| candle.close)
            .bullish(theme.success)
            .bearish(theme.danger)
            .max_band_width(px(18.))
            .tick_margin(tick_margin)
            .appear_key(series.symbol.clone());
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .w_full()
            .child(symbol_picker)
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme.muted)
                    .child(range_line),
            )
            .child(div().w_full().h(px(280.)).child(chart))
            .into_any_element()
    }

    fn funding_body(&self, theme: &Theme) -> AnyElement {
        let theme = *theme;
        let lang = self.settings.language;
        let mut content = div().flex().flex_col().gap(px(12.)).w_full();
        if let Some(funding) = &self.market_funding {
            let mut rows = vec![table_row(
                &theme,
                true,
                vec![
                    text_cell(t(lang, "market.symbol"), 110., false, &theme),
                    text_cell(t(lang, "market.rate"), 100., true, &theme),
                    text_cell(t(lang, "market.price"), 110., true, &theme),
                ],
            )];
            let rates: Vec<_> = if funding.snapshot.is_empty() {
                funding.extremes.iter().collect()
            } else {
                funding.snapshot.iter().collect()
            };
            for rate in rates.into_iter().take(12) {
                rows.push(table_row(
                    &theme,
                    false,
                    vec![
                        text_cell(rate.symbol.clone(), 110., false, &theme),
                        text_cell(format!("{:+.4}%", rate.pct), 100., true, &theme),
                        text_cell(format!("${:.4}", rate.price), 110., true, &theme),
                    ],
                ));
            }
            content = content.child(div().flex().flex_col().w_full().children(rows));
        } else {
            content = content.child(
                div()
                    .text_size(px(12.))
                    .text_color(theme.muted)
                    .child(t(lang, "common.empty")),
            );
        }
        for liquidation in &self.market_liquidations {
            let mut rows = vec![table_row(
                &theme,
                true,
                vec![
                    text_cell(t(lang, "market.side"), 70., false, &theme),
                    text_cell(t(lang, "market.leverage"), 70., true, &theme),
                    text_cell(t(lang, "market.liq_price"), 110., true, &theme),
                    text_cell(t(lang, "market.distance"), 90., true, &theme),
                ],
            )];
            for zone in liquidation.zones.iter().take(8) {
                rows.push(table_row(
                    &theme,
                    false,
                    vec![
                        text_cell(zone.side.clone(), 70., false, &theme),
                        text_cell(format!("{:.0}x", zone.lev), 70., true, &theme),
                        text_cell(format!("${:.2}", zone.price), 110., true, &theme),
                        text_cell(format!("{:+.2}%", zone.pct), 90., true, &theme),
                    ],
                ));
            }
            content = content.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .w_full()
                    .child(
                        div()
                            .text_size(px(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.text)
                            .child(format!(
                                "{} · ${:.2} · {} ${:.2}B",
                                liquidation.symbol,
                                liquidation.mark_price,
                                t(lang, "market.oi"),
                                liquidation.open_interest_usd / 1_000_000_000.0
                            )),
                    )
                    .child(div().flex().flex_col().w_full().children(rows)),
            );
        }
        content.into_any_element()
    }

    fn intelligence_body(&self, theme: &Theme) -> AnyElement {
        let theme = *theme;
        let lang = self.settings.language;
        let Some(intel) = self.market_intelligence.as_ref() else {
            return div()
                .text_size(px(12.))
                .text_color(theme.muted)
                .child(if self.market_error.is_some() {
                    t(lang, "common.empty")
                } else {
                    t(lang, "common.loading")
                })
                .into_any_element();
        };
        let mut content = div().flex().flex_col().gap(px(12.)).w_full();
        let fng = match (
            intel.regime.fng_value,
            intel.regime.fng_classification.as_deref(),
        ) {
            (Some(value), Some(class)) => format!("F&G {value} ({class})"),
            (Some(value), None) => format!("F&G {value}"),
            _ => "F&G —".to_owned(),
        };
        content = content.child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap(px(8.))
                .child(widgets::badge(
                    t(lang, "market.season").replace("{}", &intel.regime.season.to_uppercase()),
                    theme.accent,
                    theme.accent_bg(),
                    &theme,
                ))
                .child(widgets::badge(fng, theme.text, theme.surface_hover, &theme)),
        );

        let mut confluence_rows = vec![table_row(
            &theme,
            true,
            vec![
                text_cell(t(lang, "market.symbol"), 100., false, &theme),
                text_cell(t(lang, "market.method"), 80., true, &theme),
                text_cell(t(lang, "market.regime_score"), 80., true, &theme),
                text_cell(t(lang, "market.funding"), 80., true, &theme),
                text_cell(t(lang, "market.total"), 80., true, &theme),
                text_cell(t(lang, "market.bias"), 90., false, &theme),
            ],
        )];
        for row in intel.confluence.iter().take(12) {
            confluence_rows.push(table_row(
                &theme,
                false,
                vec![
                    text_cell(row.symbol.clone(), 100., false, &theme),
                    text_cell(format!("{:+.2}", row.method_score), 80., true, &theme),
                    text_cell(format!("{:+.2}", row.regime_score), 80., true, &theme),
                    text_cell(format!("{:+.2}", row.funding_score), 80., true, &theme),
                    text_cell(format!("{:+.2}", row.total_score), 80., true, &theme),
                    text_cell(row.bias.clone(), 90., false, &theme),
                ],
            ));
        }
        content = content.child(div().flex().flex_col().w_full().children(confluence_rows));

        let mut mover_rows = vec![table_row(
            &theme,
            true,
            vec![
                text_cell(t(lang, "market.symbol"), 100., false, &theme),
                text_cell(t(lang, "market.price"), 100., true, &theme),
                text_cell(t(lang, "market.change_24h"), 90., true, &theme),
                text_cell(t(lang, "market.volume_usd"), 110., true, &theme),
            ],
        )];
        for mover in intel.scanner_movers.iter().take(12) {
            mover_rows.push(table_row(
                &theme,
                false,
                vec![
                    text_cell(mover.symbol.clone(), 100., false, &theme),
                    text_cell(format!("{:.4}", mover.last_price), 100., true, &theme),
                    text_cell(format!("{:+.2}%", mover.pct_24h), 90., true, &theme),
                    text_cell(
                        format!("${:.1}M", mover.quote_volume / 1_000_000.0),
                        110.,
                        true,
                        &theme,
                    ),
                ],
            ));
        }
        content = content.child(div().flex().flex_col().w_full().children(mover_rows));

        if !intel.cross_scans.is_empty() {
            let mut cross_rows = vec![table_row(
                &theme,
                true,
                vec![
                    text_cell(t(lang, "market.instrument"), 120., false, &theme),
                    text_cell(t(lang, "market.pair"), 90., false, &theme),
                    text_cell(t(lang, "market.abs_spread"), 100., true, &theme),
                    text_cell(t(lang, "market.rel_spread"), 100., true, &theme),
                ],
            )];
            for cross in intel.cross_scans.iter().take(10) {
                cross_rows.push(table_row(
                    &theme,
                    false,
                    vec![
                        text_cell(cross.instrument.clone(), 120., false, &theme),
                        text_cell(cross.pair.clone(), 90., false, &theme),
                        text_cell(format!("{:.2}", cross.abs_spread), 100., true, &theme),
                        text_cell(format!("{:.3}%", cross.rel_spread_pct), 100., true, &theme),
                    ],
                ));
            }
            content = content.child(div().flex().flex_col().w_full().children(cross_rows));
        }

        content = content.child(
            div()
                .text_size(px(11.))
                .text_color(theme.muted)
                .child(format!(
                    "{} · {} · {}",
                    t(lang, "market.alerts")
                        .replace("{}", &intel.alert_evaluation.matched_events.to_string()),
                    t(lang, "market.extract_eligible")
                        .replace("{}", &intel.platform.news_extract_eligible.to_string()),
                    t(lang, "market.retention")
                        .replace("{}", &intel.platform.retention_days.to_string())
                )),
        );
        for reconcile in intel.platform.reconcile.iter().take(4) {
            content = content.child(
                div().text_size(px(11.)).text_color(theme.muted).child(
                    t(lang, "market.reconcile")
                        .replacen("{}", &reconcile.symbol, 1)
                        .replacen("{}", &reconcile.timeframe, 1)
                        .replacen("{}", &reconcile.verdict, 1)
                        .replacen("{}", &reconcile.checked.to_string(), 1)
                        .replacen("{}", &reconcile.mismatched.to_string(), 1)
                        .replacen("{}", &reconcile.missing_local.to_string(), 1),
                ),
            );
        }
        for series in intel.macro_series.iter().take(4) {
            content = content.child(
                div().text_size(px(11.)).text_color(theme.muted).child(
                    t(lang, "market.macro_row")
                        .replacen("{}", &series.series_id, 1)
                        .replacen("{}", &series.date, 1)
                        .replacen("{}", &series.name, 1)
                        .replacen("{}", &series.value.to_string(), 1)
                        .replacen("{}", &series.unit, 1),
                ),
            );
        }
        content.into_any_element()
    }

    fn signals_screen(&mut self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let theme = *theme;
        let lang = self.settings.language;
        let mut body = div().flex().flex_col().gap(px(16.)).w_full();
        body = body.child(self.page_title(&theme));
        if let Some(error) = &self.research_error {
            body = body.child(alert::banner(
                alert::AlertKind::Danger,
                Some(t(lang, "common.error").into()),
                t(lang, "error.failed").replace("{}", error),
                &theme,
            ));
        }
        let list = self.research_events.clone();
        let total = list.as_ref().map_or(0, Vec::len);
        let fresh = list.as_ref().map_or(0, |events| {
            events
                .iter()
                .filter(|event| event.freshness == ResearchFreshnessDto::Fresh)
                .count()
        });
        let table = match list {
            None => div()
                .text_size(px(12.))
                .text_color(theme.muted)
                .child(t(lang, "common.loading"))
                .into_any_element(),
            Some(events) if events.is_empty() => empty_state::view(
                Icon::Rocket,
                t(lang, "empty.signals"),
                t(lang, "desc.signals"),
                None,
                &theme,
            )
            .into_any_element(),
            Some(events) => {
                let mut rows: Vec<AnyElement> = vec![
                    table_row(
                        &theme,
                        true,
                        vec![
                            text_cell(t(lang, "signals.symbol"), 90., false, &theme),
                            text_cell(t(lang, "signals.event"), 150., false, &theme),
                            text_cell(t(lang, "signals.timeframe"), 70., false, &theme),
                            text_cell(t(lang, "signals.direction"), 100., false, &theme),
                            text_cell(t(lang, "signals.score"), 65., true, &theme),
                            text_cell(t(lang, "signals.quality"), 85., false, &theme),
                            text_cell(t(lang, "signals.freshness"), 85., false, &theme),
                            text_cell(t(lang, "signals.detected"), 85., false, &theme),
                        ],
                    )
                    .into_any_element(),
                ];
                for (index, event) in events.iter().take(30).enumerate() {
                    let event_id = event.id.clone();
                    let direction = direction_label(event.direction, lang);
                    let direction_color = match event.direction {
                        1 => theme.success,
                        -1 => theme.danger,
                        _ => theme.muted,
                    };
                    let row = div()
                        .id(("signal-row", index))
                        .role(Role::Button)
                        .cursor_pointer()
                        .rounded(theme.r(6.))
                        .hover(move |style| style.bg(theme.surface_hover))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                            this.open_research(event_id.clone(), cx);
                        }))
                        .child(table_row(
                            &theme,
                            false,
                            vec![
                                text_cell(event.symbol.clone(), 90., false, &theme),
                                text_cell(event.event_type.clone(), 150., false, &theme),
                                text_cell(event.timeframe.clone(), 70., false, &theme),
                                div()
                                    .w(px(100.))
                                    .flex_none()
                                    .child(widgets::badge(
                                        direction,
                                        direction_color,
                                        theme.surface_hover,
                                        &theme,
                                    ))
                                    .into_any_element(),
                                text_cell(format!("{:.2}", event.score), 65., true, &theme),
                                text_cell(
                                    quality_label(event.quality_state, lang),
                                    85.,
                                    false,
                                    &theme,
                                ),
                                div()
                                    .w(px(85.))
                                    .flex_none()
                                    .child(widgets::badge(
                                        if event.freshness == ResearchFreshnessDto::Fresh {
                                            t(lang, "signals.fresh")
                                        } else {
                                            t(lang, "signals.stale")
                                        },
                                        if event.freshness == ResearchFreshnessDto::Fresh {
                                            theme.success
                                        } else {
                                            theme.warning
                                        },
                                        theme.surface_hover,
                                        &theme,
                                    ))
                                    .into_any_element(),
                                text_cell(format_time(&event.detected_at), 85., false, &theme),
                            ],
                        ));
                    rows.push(row.into_any_element());
                }
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .children(rows)
                    .into_any_element()
            }
        };
        body = body.child(panel(
            &theme,
            t(lang, "signals.title"),
            Some(
                t(lang, "signals.summary")
                    .replacen("{}", &total.to_string(), 1)
                    .replacen("{}", &fresh.to_string(), 1),
            ),
            None,
            table,
        ));
        body.into_any_element()
    }

    fn news_screen(&mut self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let theme = *theme;
        let lang = self.settings.language;
        let mut body = div().flex().flex_col().gap(px(16.)).w_full();
        body = body.child(self.page_title(&theme));
        if let Some(error) = &self.news_error {
            body = body.child(alert::banner(
                alert::AlertKind::Danger,
                Some(t(lang, "common.error").into()),
                t(lang, "error.failed").replace("{}", error),
                &theme,
            ));
        }
        let news_table = match self.news_items.clone() {
            None => div()
                .text_size(px(12.))
                .text_color(theme.muted)
                .child(t(lang, "common.loading"))
                .into_any_element(),
            Some(items) if items.is_empty() => empty_state::view(
                Icon::FileText,
                t(lang, "empty.news"),
                t(lang, "desc.news"),
                None,
                &theme,
            )
            .into_any_element(),
            Some(items) => {
                let mut rows = vec![
                    table_row(
                        &theme,
                        true,
                        vec![
                            text_cell(t(lang, "news.headline"), 400., false, &theme),
                            text_cell(t(lang, "news.source"), 110., false, &theme),
                            text_cell(t(lang, "news.level"), 70., false, &theme),
                            text_cell(t(lang, "news.direction"), 80., false, &theme),
                            text_cell(t(lang, "news.score"), 60., true, &theme),
                            text_cell(t(lang, "news.published"), 90., false, &theme),
                            text_cell(t(lang, "news.freshness"), 80., false, &theme),
                        ],
                    )
                    .into_any_element(),
                ];
                for (index, item) in items.iter().take(30).enumerate() {
                    let news_id = item.id.clone();
                    let direction_color = match item.direction {
                        NewsDirectionDto::Pos => theme.success,
                        NewsDirectionDto::Neg => theme.danger,
                        NewsDirectionDto::Flat => theme.muted,
                    };
                    let level_color = match item.level {
                        NewsLevelDto::High => theme.danger,
                        NewsLevelDto::Med => theme.warning,
                        NewsLevelDto::Low => theme.muted,
                    };
                    let row = div()
                        .id(("news-row", index))
                        .role(Role::Button)
                        .cursor_pointer()
                        .rounded(theme.r(6.))
                        .hover(move |style| style.bg(theme.surface_hover))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                            this.open_news(news_id.clone(), cx);
                        }))
                        .child(table_row(
                            &theme,
                            false,
                            vec![
                                div()
                                    .w(px(400.))
                                    .flex_none()
                                    .truncate()
                                    .text_size(px(12.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.text)
                                    .child(item.title.clone())
                                    .into_any_element(),
                                text_cell(item.source_id.clone(), 110., false, &theme),
                                div()
                                    .w(px(70.))
                                    .flex_none()
                                    .child(widgets::badge(
                                        news_level_label(item.level, lang),
                                        level_color,
                                        theme.surface_hover,
                                        &theme,
                                    ))
                                    .into_any_element(),
                                div()
                                    .w(px(80.))
                                    .flex_none()
                                    .child(widgets::badge(
                                        news_direction_label(item.direction, lang),
                                        direction_color,
                                        theme.surface_hover,
                                        &theme,
                                    ))
                                    .into_any_element(),
                                text_cell(format!("{:.2}", item.score), 60., true, &theme),
                                text_cell(format_time(&item.ingested_at), 90., false, &theme),
                                div()
                                    .w(px(80.))
                                    .flex_none()
                                    .child(widgets::badge(
                                        if item.freshness == NewsFreshnessDto::Fresh {
                                            t(lang, "signals.fresh")
                                        } else {
                                            t(lang, "signals.stale")
                                        },
                                        if item.freshness == NewsFreshnessDto::Fresh {
                                            theme.success
                                        } else {
                                            theme.warning
                                        },
                                        theme.surface_hover,
                                        &theme,
                                    ))
                                    .into_any_element(),
                            ],
                        ));
                    rows.push(row.into_any_element());
                }
                let total = items.len();
                let fresh = items
                    .iter()
                    .filter(|item| item.freshness == NewsFreshnessDto::Fresh)
                    .count();
                let sources = self.news_sources.as_ref().map_or(0, Vec::len);
                panel(
                    &theme,
                    t(lang, "news.title"),
                    Some(
                        t(lang, "news.summary")
                            .replacen("{}", &total.to_string(), 1)
                            .replacen("{}", &fresh.to_string(), 1)
                            .replacen("{}", &sources.to_string(), 1),
                    ),
                    None,
                    div().flex().flex_col().w_full().children(rows),
                )
                .into_any_element()
            }
        };
        body = body.child(news_table);

        let sources_body = match &self.news_sources {
            None => div()
                .text_size(px(12.))
                .text_color(theme.muted)
                .child(t(lang, "common.loading"))
                .into_any_element(),
            Some(sources) if sources.is_empty() => div()
                .text_size(px(12.))
                .text_color(theme.muted)
                .child(t(lang, "common.empty"))
                .into_any_element(),
            Some(sources) => {
                let mut rows = vec![table_row(
                    &theme,
                    true,
                    vec![
                        text_cell(t(lang, "news.source"), 160., false, &theme),
                        text_cell(t(lang, "news.health"), 90., false, &theme),
                        text_cell(t(lang, "news.transport"), 100., false, &theme),
                        text_cell(t(lang, "news.trust"), 80., false, &theme),
                        text_cell(t(lang, "news.last_ok"), 100., false, &theme),
                    ],
                )];
                for source in sources.iter().take(15) {
                    let health_color = match source.health_state {
                        NewsHealthStateDto::Ok => theme.success,
                        NewsHealthStateDto::Degraded => theme.warning,
                        NewsHealthStateDto::Down => theme.danger,
                        NewsHealthStateDto::Unknown => theme.muted,
                    };
                    rows.push(table_row(
                        &theme,
                        false,
                        vec![
                            text_cell(source.id.clone(), 160., false, &theme),
                            div()
                                .w(px(90.))
                                .flex_none()
                                .child(widgets::badge(
                                    news_health_label(source.health_state, lang),
                                    health_color,
                                    theme.surface_hover,
                                    &theme,
                                ))
                                .into_any_element(),
                            text_cell(source.transport.clone(), 100., false, &theme),
                            text_cell(source.trust_tier.clone(), 80., false, &theme),
                            text_cell(
                                source
                                    .last_ok_at
                                    .as_ref()
                                    .map_or_else(|| "—".to_owned(), format_time),
                                100.,
                                false,
                                &theme,
                            ),
                        ],
                    ));
                }
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .children(rows)
                    .into_any_element()
            }
        };
        body = body.child(panel(
            &theme,
            t(lang, "news.sources_title"),
            None,
            None,
            sources_body,
        ));

        let clusters_body = match &self.news_clusters {
            None => div()
                .text_size(px(12.))
                .text_color(theme.muted)
                .child(t(lang, "common.loading"))
                .into_any_element(),
            Some(clusters) if clusters.is_empty() => div()
                .text_size(px(12.))
                .text_color(theme.muted)
                .child(t(lang, "common.empty"))
                .into_any_element(),
            Some(clusters) => {
                let mut rows = Vec::new();
                for cluster in clusters.iter().take(12) {
                    rows.push(table_row(
                        &theme,
                        false,
                        vec![
                            text_cell(cluster.market_group.clone(), 140., false, &theme),
                            text_cell(cluster.item_count.to_string(), 70., true, &theme),
                            text_cell(cluster.tokens.join(", "), 360., false, &theme),
                        ],
                    ));
                }
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .children(rows)
                    .into_any_element()
            }
        };
        body = body.child(panel(
            &theme,
            t(lang, "news.clusters_title"),
            None,
            None,
            clusters_body,
        ));
        body.into_any_element()
    }

    fn briefings_screen(&mut self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let theme = *theme;
        let lang = self.settings.language;
        let mut body = div().flex().flex_col().gap(px(16.)).w_full();
        body = body.child(self.page_title(&theme));
        if let Some(error) = &self.briefings_error {
            body = body.child(alert::banner(
                alert::AlertKind::Danger,
                Some(t(lang, "common.error").into()),
                t(lang, "error.failed").replace("{}", error),
                &theme,
            ));
        }
        if let Some(error) = &self.ai_jobs_error {
            body = body.child(alert::banner(
                alert::AlertKind::Warning,
                Some(t(lang, "common.error").into()),
                t(lang, "error.failed").replace("{}", error),
                &theme,
            ));
        }
        let briefings_body = match self.briefings.clone() {
            None => div()
                .text_size(px(12.))
                .text_color(theme.muted)
                .child(t(lang, "common.loading"))
                .into_any_element(),
            Some(list) if list.is_empty() => empty_state::view(
                Icon::Book,
                t(lang, "empty.briefings"),
                t(lang, "briefings.subtitle"),
                None,
                &theme,
            )
            .into_any_element(),
            Some(list) => {
                let mut rows: Vec<AnyElement> = vec![
                    table_row(
                        &theme,
                        true,
                        vec![
                            text_cell(t(lang, "briefings.task"), 160., false, &theme),
                            text_cell(t(lang, "briefings.provider"), 130., false, &theme),
                            text_cell(t(lang, "briefings.model"), 160., false, &theme),
                            text_cell(t(lang, "briefings.generated"), 110., false, &theme),
                        ],
                    )
                    .into_any_element(),
                ];
                for (index, briefing) in list.iter().take(25).enumerate() {
                    let id = briefing.id.clone();
                    let row = div()
                        .id(("briefing-row", index))
                        .role(Role::Button)
                        .cursor_pointer()
                        .rounded(theme.r(6.))
                        .hover(move |style| style.bg(theme.surface_hover))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                            this.open_briefing(id.clone(), cx);
                        }))
                        .child(table_row(
                            &theme,
                            false,
                            vec![
                                text_cell(
                                    briefing_task_label(briefing.task, lang),
                                    160.,
                                    false,
                                    &theme,
                                ),
                                text_cell(briefing.provider_id.clone(), 130., false, &theme),
                                text_cell(briefing.model_id.clone(), 160., false, &theme),
                                text_cell(format_time(&briefing.generated_at), 110., false, &theme),
                            ],
                        ));
                    rows.push(row.into_any_element());
                }
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .children(rows)
                    .into_any_element()
            }
        };
        body = body.child(panel(
            &theme,
            t(lang, "briefings.list_title"),
            None,
            None,
            briefings_body,
        ));
        let jobs_body = match self.ai_jobs.clone() {
            None => div()
                .text_size(px(12.))
                .text_color(theme.muted)
                .child(t(lang, "common.loading"))
                .into_any_element(),
            Some(jobs) if jobs.is_empty() => div()
                .text_size(px(12.))
                .text_color(theme.muted)
                .child(t(lang, "common.empty"))
                .into_any_element(),
            Some(jobs) => {
                let mut rows = vec![table_row(
                    &theme,
                    true,
                    vec![
                        text_cell(t(lang, "briefings.status"), 120., false, &theme),
                        text_cell(t(lang, "briefings.attempt"), 70., true, &theme),
                        text_cell(t(lang, "briefings.requested"), 110., false, &theme),
                        text_cell(t(lang, "briefings.model"), 160., false, &theme),
                    ],
                )];
                for job in jobs.iter().take(20) {
                    let status_color = match job.status {
                        AiJobStatusDto::Succeeded => theme.success,
                        AiJobStatusDto::Failed | AiJobStatusDto::Expired => theme.danger,
                        _ => theme.warning,
                    };
                    rows.push(table_row(
                        &theme,
                        false,
                        vec![
                            div()
                                .w(px(120.))
                                .flex_none()
                                .child(widgets::badge(
                                    ai_job_status_label(job.status, lang),
                                    status_color,
                                    theme.surface_hover,
                                    &theme,
                                ))
                                .into_any_element(),
                            text_cell(job.attempt.to_string(), 70., true, &theme),
                            text_cell(format_time(&job.requested_at), 110., false, &theme),
                            text_cell(
                                job.briefing_id.clone().unwrap_or_else(|| "—".to_owned()),
                                160.,
                                false,
                                &theme,
                            ),
                        ],
                    ));
                }
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .children(rows)
                    .into_any_element()
            }
        };
        body = body.child(panel(
            &theme,
            t(lang, "briefings.jobs_title"),
            None,
            None,
            jobs_body,
        ));
        body.into_any_element()
    }

    fn providers_screen(&mut self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let theme = *theme;
        let lang = self.settings.language;
        let mut body = div().flex().flex_col().gap(px(16.)).w_full();
        body = body.child(self.page_title(&theme));
        if let Some(error) = &self.providers_error {
            body = body.child(alert::banner(
                alert::AlertKind::Danger,
                Some(t(lang, "common.error").into()),
                t(lang, "error.failed").replace("{}", error),
                &theme,
            ));
        }
        if let Some(error) = &self.provider_test_error {
            body = body.child(alert::banner(
                alert::AlertKind::Danger,
                Some(t(lang, "common.error").into()),
                error.clone(),
                &theme,
            ));
        }
        let profiles_body = match self.providers.clone() {
            None => div()
                .text_size(px(12.))
                .text_color(theme.muted)
                .child(t(lang, "common.loading"))
                .into_any_element(),
            Some(profiles) if profiles.is_empty() => empty_state::view(
                Icon::Blocks,
                t(lang, "empty.providers"),
                t(lang, "desc.providers"),
                None,
                &theme,
            )
            .into_any_element(),
            Some(profiles) => {
                let mut rows = vec![table_row(
                    &theme,
                    true,
                    vec![
                        text_cell(t(lang, "providers.id"), 110., false, &theme),
                        text_cell(t(lang, "providers.kind"), 80., false, &theme),
                        text_cell(t(lang, "providers.display_name"), 150., false, &theme),
                        text_cell(t(lang, "providers.health"), 100., false, &theme),
                        text_cell(t(lang, "providers.default_model"), 160., false, &theme),
                        text_cell(t(lang, "common.edit"), 90., false, &theme),
                    ],
                )];
                for (index, profile) in profiles.iter().enumerate() {
                    let id_test = profile.id.clone();
                    let id_delete = profile.id.clone();
                    let name_delete = profile.display_name.clone();
                    let health_color = match profile.health_state.as_str() {
                        "HEALTHY" => theme.success,
                        "DEGRADED" => theme.warning,
                        _ => theme.muted,
                    };
                    let testing = self.testing_provider_id.as_deref() == Some(profile.id.as_str());
                    rows.push(table_row(
                        &theme,
                        false,
                        vec![
                            text_cell(profile.id.clone(), 110., false, &theme),
                            text_cell(profile.kind.clone(), 80., false, &theme),
                            text_cell(profile.display_name.clone(), 150., false, &theme),
                            div()
                                .w(px(100.))
                                .flex_none()
                                .child(widgets::badge(
                                    profile.health_state.clone(),
                                    health_color,
                                    theme.surface_hover,
                                    &theme,
                                ))
                                .into_any_element(),
                            text_cell(profile.default_model.clone(), 160., false, &theme),
                            div()
                                .flex()
                                .items_center()
                                .gap(px(4.))
                                .child(
                                    widgets::icon_button(
                                        ("provider-test", index),
                                        Icon::RefreshCw,
                                        t(lang, "common.test"),
                                        &theme,
                                    )
                                    .when(!testing, |btn| {
                                        btn.on_click(cx.listener(
                                            move |this, _: &ClickEvent, _w, _cx| {
                                                this.testing_provider_id = Some(id_test.clone());
                                                this.provider_test_error = None;
                                                this.send(WorkerCommand::TestProvider {
                                                    id: id_test.clone(),
                                                });
                                            },
                                        ))
                                    })
                                    .into_any_element(),
                                )
                                .child(
                                    widgets::icon_button(
                                        ("provider-delete", index),
                                        Icon::Trash2,
                                        t(lang, "common.delete"),
                                        &theme,
                                    )
                                    .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                                        this.open_dialog(
                                            DialogKind::DeleteProvider {
                                                id: id_delete.clone(),
                                            },
                                            "dialog.delete_provider_title",
                                            "dialog.delete_provider_body",
                                            Some(&name_delete),
                                            "common.delete",
                                            true,
                                            cx,
                                        );
                                    }))
                                    .into_any_element(),
                                )
                                .into_any_element(),
                        ],
                    ));
                }
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .children(rows)
                    .into_any_element()
            }
        };
        let provider_form = div()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap(px(10.))
            .items_end()
            .child(labeled_input(
                &theme,
                t(lang, "providers.id"),
                self.provider_id_input.clone(),
            ))
            .child(labeled_input(
                &theme,
                t(lang, "providers.kind"),
                self.provider_kind_input.clone(),
            ))
            .child(labeled_input(
                &theme,
                t(lang, "providers.display_name"),
                self.provider_display_input.clone(),
            ))
            .child(
                labeled_input(
                    &theme,
                    t(lang, "providers.base_url"),
                    self.provider_base_url_input.clone(),
                )
                .min_w(px(360.)),
            )
            .child(
                labeled_input(
                    &theme,
                    t(lang, "providers.default_model"),
                    self.provider_default_model_input.clone(),
                )
                .min_w(px(200.)),
            )
            .child(
                labeled_input(
                    &theme,
                    t(lang, "providers.api_key_env"),
                    self.provider_api_key_env_input.clone(),
                )
                .min_w(px(170.)),
            )
            .child(
                widgets::button("provider-create", t(lang, "providers.add_provider"), &theme)
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.create_provider(window, cx);
                    })),
            );
        body = body.child(panel(
            &theme,
            t(lang, "providers.profiles"),
            None,
            None,
            div()
                .flex()
                .flex_col()
                .gap(px(14.))
                .w_full()
                .child(profiles_body)
                .child(provider_form),
        ));

        if let Some(error) = &self.models_error {
            body = body.child(alert::banner(
                alert::AlertKind::Danger,
                Some(t(lang, "common.error").into()),
                t(lang, "error.failed").replace("{}", error),
                &theme,
            ));
        }
        if let Some(error) = &self.model_test_error {
            body = body.child(alert::banner(
                alert::AlertKind::Danger,
                Some(t(lang, "common.error").into()),
                error.clone(),
                &theme,
            ));
        }
        let models_body = match self.models.clone() {
            None => div()
                .text_size(px(12.))
                .text_color(theme.muted)
                .child(t(lang, "common.loading"))
                .into_any_element(),
            Some(models) if models.is_empty() => empty_state::view(
                Icon::Package,
                t(lang, "empty.models"),
                t(lang, "desc.providers"),
                None,
                &theme,
            )
            .into_any_element(),
            Some(models) => {
                let mut rows = vec![table_row(
                    &theme,
                    true,
                    vec![
                        text_cell(t(lang, "providers.id"), 110., false, &theme),
                        text_cell(t(lang, "providers.provider"), 120., false, &theme),
                        text_cell(t(lang, "providers.model_id"), 150., false, &theme),
                        text_cell(t(lang, "providers.display_name"), 150., false, &theme),
                        text_cell(t(lang, "providers.health"), 100., false, &theme),
                        text_cell(t(lang, "common.edit"), 90., false, &theme),
                    ],
                )];
                for (index, model) in models.iter().enumerate() {
                    let id_test = model.id.clone();
                    let id_delete = model.id.clone();
                    let name_delete = model.display_name.clone();
                    let testing = self.testing_model_id.as_deref() == Some(model.id.as_str());
                    let health_color = match model.health_state.as_str() {
                        "HEALTHY" => theme.success,
                        "DEGRADED" => theme.warning,
                        _ => theme.muted,
                    };
                    rows.push(table_row(
                        &theme,
                        false,
                        vec![
                            text_cell(model.id.clone(), 110., false, &theme),
                            text_cell(model.provider_id.clone(), 120., false, &theme),
                            text_cell(model.model_id.clone(), 150., false, &theme),
                            text_cell(model.display_name.clone(), 150., false, &theme),
                            div()
                                .w(px(100.))
                                .flex_none()
                                .child(widgets::badge(
                                    model.health_state.clone(),
                                    health_color,
                                    theme.surface_hover,
                                    &theme,
                                ))
                                .into_any_element(),
                            div()
                                .flex()
                                .items_center()
                                .gap(px(4.))
                                .child(
                                    widgets::icon_button(
                                        ("model-test", index),
                                        Icon::RefreshCw,
                                        t(lang, "common.test"),
                                        &theme,
                                    )
                                    .when(!testing, |btn| {
                                        btn.on_click(cx.listener(
                                            move |this, _: &ClickEvent, _w, _cx| {
                                                this.testing_model_id = Some(id_test.clone());
                                                this.model_test_error = None;
                                                this.send(WorkerCommand::TestModel {
                                                    id: id_test.clone(),
                                                });
                                            },
                                        ))
                                    })
                                    .into_any_element(),
                                )
                                .child(
                                    widgets::icon_button(
                                        ("model-delete", index),
                                        Icon::Trash2,
                                        t(lang, "common.delete"),
                                        &theme,
                                    )
                                    .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                                        this.open_dialog(
                                            DialogKind::DeleteModel {
                                                id: id_delete.clone(),
                                            },
                                            "dialog.delete_model_title",
                                            "dialog.delete_model_body",
                                            Some(&name_delete),
                                            "common.delete",
                                            true,
                                            cx,
                                        );
                                    }))
                                    .into_any_element(),
                                )
                                .into_any_element(),
                        ],
                    ));
                }
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .children(rows)
                    .into_any_element()
            }
        };
        let model_form = div()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap(px(10.))
            .items_end()
            .child(labeled_input(
                &theme,
                t(lang, "providers.provider"),
                self.model_provider_input.clone(),
            ))
            .child(labeled_input(
                &theme,
                t(lang, "providers.id"),
                self.model_id_input.clone(),
            ))
            .child(labeled_input(
                &theme,
                t(lang, "providers.model_id"),
                self.model_model_id_input.clone(),
            ))
            .child(labeled_input(
                &theme,
                t(lang, "providers.display_name"),
                self.model_display_input.clone(),
            ))
            .child(
                widgets::button("model-create", t(lang, "providers.add_model"), &theme).on_click(
                    cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.create_model(window, cx);
                    }),
                ),
            );
        body = body.child(panel(
            &theme,
            t(lang, "providers.models"),
            None,
            None,
            div()
                .flex()
                .flex_col()
                .gap(px(14.))
                .w_full()
                .child(models_body)
                .child(model_form),
        ));

        if let Some(error) = &self.routes_error {
            body = body.child(alert::banner(
                alert::AlertKind::Danger,
                Some(t(lang, "common.error").into()),
                t(lang, "error.failed").replace("{}", error),
                &theme,
            ));
        }
        let routes_body = match self.routes.clone() {
            None => div()
                .text_size(px(12.))
                .text_color(theme.muted)
                .child(t(lang, "common.loading"))
                .into_any_element(),
            Some(routes) if routes.is_empty() => empty_state::view(
                Icon::Rocket,
                t(lang, "empty.routes"),
                t(lang, "desc.providers"),
                None,
                &theme,
            )
            .into_any_element(),
            Some(routes) => {
                let mut rows = vec![table_row(
                    &theme,
                    true,
                    vec![
                        text_cell(t(lang, "briefings.task"), 160., false, &theme),
                        text_cell(t(lang, "providers.primary"), 120., false, &theme),
                        text_cell(t(lang, "providers.fallbacks"), 220., false, &theme),
                        text_cell(t(lang, "providers.timeout"), 90., true, &theme),
                        text_cell(t(lang, "common.edit"), 60., false, &theme),
                    ],
                )];
                for (index, route) in routes.iter().enumerate() {
                    let task = route.task.clone();
                    rows.push(table_row(
                        &theme,
                        false,
                        vec![
                            text_cell(route.task.clone(), 160., false, &theme),
                            text_cell(route.primary.clone(), 120., false, &theme),
                            text_cell(route.fallbacks.join(", "), 220., false, &theme),
                            text_cell(route.timeout_ms.to_string(), 90., true, &theme),
                            div()
                                .flex()
                                .items_center()
                                .gap(px(4.))
                                .child(
                                    widgets::icon_button(
                                        ("route-delete", index),
                                        Icon::Trash2,
                                        t(lang, "common.delete"),
                                        &theme,
                                    )
                                    .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                                        this.open_dialog(
                                            DialogKind::DeleteRoute { task: task.clone() },
                                            "dialog.delete_route_title",
                                            "dialog.delete_route_body",
                                            Some(&task),
                                            "common.delete",
                                            true,
                                            cx,
                                        );
                                    }))
                                    .into_any_element(),
                                )
                                .into_any_element(),
                        ],
                    ));
                }
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .children(rows)
                    .into_any_element()
            }
        };
        let route_form = div()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap(px(10.))
            .items_end()
            .child(labeled_input(
                &theme,
                t(lang, "briefings.task"),
                self.route_task_input.clone(),
            ))
            .child(labeled_input(
                &theme,
                t(lang, "providers.primary"),
                self.route_primary_input.clone(),
            ))
            .child(labeled_input(
                &theme,
                t(lang, "providers.fallbacks"),
                self.route_fallbacks_input.clone(),
            ))
            .child(
                widgets::button("route-create", t(lang, "providers.add_route"), &theme).on_click(
                    cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.create_route(window, cx);
                    }),
                ),
            );
        body = body.child(panel(
            &theme,
            t(lang, "providers.routes"),
            None,
            None,
            div()
                .flex()
                .flex_col()
                .gap(px(14.))
                .w_full()
                .child(routes_body)
                .child(route_form),
        ));
        body.into_any_element()
    }

    fn notifications_screen(&mut self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let theme = *theme;
        let lang = self.settings.language;
        let mut body = div().flex().flex_col().gap(px(16.)).w_full();
        body = body.child(self.page_title(&theme));
        for error in [
            self.outbox_error.as_ref(),
            self.notification_logs_error.as_ref(),
            self.notification_summary_error.as_ref(),
        ]
        .into_iter()
        .flatten()
        {
            body = body.child(alert::banner(
                alert::AlertKind::Danger,
                Some(t(lang, "common.error").into()),
                t(lang, "error.failed").replace("{}", error),
                &theme,
            ));
        }
        let summary_text = self.notification_summary.as_ref().map_or_else(
            || {
                if self.notification_summary_error.is_some() {
                    t(lang, "common.empty").to_owned()
                } else {
                    t(lang, "common.loading").to_owned()
                }
            },
            |summary| {
                t(lang, "notifications.summary")
                    .replacen("{}", &summary.queued.to_string(), 1)
                    .replacen("{}", &summary.sent.to_string(), 1)
                    .replacen("{}", &summary.accepted.to_string(), 1)
                    .replacen("{}", &summary.failed.to_string(), 1)
                    .replacen("{}", &summary.dead.to_string(), 1)
            },
        );
        let chat = self.notification_chat_input.clone();
        let message = self.notification_message_input.clone();
        let test_form = div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .w_full()
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme.muted)
                    .child(summary_text),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(px(10.))
                    .items_end()
                    .child(labeled_input(
                        &theme,
                        t(lang, "notifications.chat_id"),
                        self.notification_chat_input.clone(),
                    ))
                    .child(labeled_input(
                        &theme,
                        t(lang, "notifications.message"),
                        self.notification_message_input.clone(),
                    ))
                    .child(
                        widgets::button(
                            "notif-test-send",
                            t(lang, "notifications.send_test"),
                            &theme,
                        )
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, _w, cx| {
                                let chat_value = chat.read(cx).content().trim().to_owned();
                                let message_value = message.read(cx).content().trim().to_owned();
                                this.open_dialog(
                                    DialogKind::TestNotification {
                                        chat_id: (!chat_value.is_empty()).then_some(chat_value),
                                        message: (!message_value.is_empty())
                                            .then_some(message_value),
                                    },
                                    "dialog.test_notification_title",
                                    "dialog.test_notification_body",
                                    None,
                                    "notifications.send_test",
                                    false,
                                    cx,
                                );
                            },
                        )),
                    ),
            );
        if let Some(response) = &self.test_notification_response {
            body = body.child(alert::banner(
                alert::AlertKind::Success,
                Some(t(lang, "notifications.test_ok").into()),
                format!(
                    "ok={} accepted={} message_id={}",
                    response.ok,
                    response.accepted,
                    response
                        .message_id
                        .clone()
                        .unwrap_or_else(|| "—".to_owned())
                ),
                &theme,
            ));
        }
        if let Some(error) = &self.test_notification_error {
            body = body.child(alert::banner(
                alert::AlertKind::Danger,
                Some(t(lang, "common.error").into()),
                t(lang, "notifications.test_failed").replace("{}", error),
                &theme,
            ));
        }
        body = body.child(panel(
            &theme,
            t(lang, "notifications.test_title"),
            None,
            None,
            test_form,
        ));

        let outbox_body = match &self.outbox {
            None => div()
                .text_size(px(12.))
                .text_color(theme.muted)
                .child(t(lang, "common.loading"))
                .into_any_element(),
            Some(items) if items.is_empty() => div()
                .text_size(px(12.))
                .text_color(theme.muted)
                .child(t(lang, "common.empty"))
                .into_any_element(),
            Some(items) => {
                let mut rows = vec![table_row(
                    &theme,
                    true,
                    vec![
                        text_cell(t(lang, "notifications.kind"), 120., false, &theme),
                        text_cell(t(lang, "notifications.channel"), 100., false, &theme),
                        text_cell(t(lang, "notifications.priority"), 90., false, &theme),
                        text_cell(t(lang, "notifications.state"), 90., false, &theme),
                        text_cell(t(lang, "notifications.attempts"), 70., true, &theme),
                        text_cell(t(lang, "notifications.at"), 90., false, &theme),
                    ],
                )];
                for item in items.iter().take(20) {
                    rows.push(table_row(
                        &theme,
                        false,
                        vec![
                            text_cell(item.kind.clone(), 120., false, &theme),
                            text_cell(
                                notification_channel_label(item.channel, lang),
                                100.,
                                false,
                                &theme,
                            ),
                            text_cell(
                                notification_priority_label(item.priority, lang),
                                90.,
                                false,
                                &theme,
                            ),
                            text_cell(
                                notification_state_label(item.state, lang),
                                90.,
                                false,
                                &theme,
                            ),
                            text_cell(item.attempts.to_string(), 70., true, &theme),
                            text_cell(format_time(&item.at), 90., false, &theme),
                        ],
                    ));
                }
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .children(rows)
                    .into_any_element()
            }
        };
        body = body.child(panel(
            &theme,
            t(lang, "notifications.outbox"),
            None,
            None,
            outbox_body,
        ));

        let logs_body = match &self.notification_logs {
            None => div()
                .text_size(px(12.))
                .text_color(theme.muted)
                .child(t(lang, "common.loading"))
                .into_any_element(),
            Some(logs) if logs.is_empty() => div()
                .text_size(px(12.))
                .text_color(theme.muted)
                .child(t(lang, "common.empty"))
                .into_any_element(),
            Some(logs) => {
                let mut rows = vec![table_row(
                    &theme,
                    true,
                    vec![
                        text_cell(t(lang, "notifications.kind"), 120., false, &theme),
                        text_cell(t(lang, "notifications.title_col"), 220., false, &theme),
                        text_cell(t(lang, "notifications.delivered"), 140., false, &theme),
                        text_cell(t(lang, "notifications.sent_at"), 90., false, &theme),
                    ],
                )];
                for log in logs.iter().take(20) {
                    rows.push(table_row(
                        &theme,
                        false,
                        vec![
                            text_cell(log.kind.clone(), 120., false, &theme),
                            text_cell(
                                log.title.clone().unwrap_or_else(|| "—".to_owned()),
                                220.,
                                false,
                                &theme,
                            ),
                            text_cell(
                                log.delivered
                                    .iter()
                                    .map(|channel| notification_channel_label(*channel, lang))
                                    .collect::<Vec<_>>()
                                    .join(", "),
                                140.,
                                false,
                                &theme,
                            ),
                            text_cell(format_time(&log.sent_at), 90., false, &theme),
                        ],
                    ));
                }
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .children(rows)
                    .into_any_element()
            }
        };
        body = body.child(panel(
            &theme,
            t(lang, "notifications.logs"),
            None,
            None,
            logs_body,
        ));
        body.into_any_element()
    }

    fn diagnostics_screen(&mut self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let theme = *theme;
        let lang = self.settings.language;
        let mut body = div().flex().flex_col().gap(px(16.)).w_full();
        body = body.child(self.page_title(&theme));
        if let Some(error) = &self.diagnostics_error {
            body = body.child(alert::banner(
                alert::AlertKind::Danger,
                Some(t(lang, "common.error").into()),
                t(lang, "error.failed").replace("{}", error),
                &theme,
            ));
        }
        if let Some(error) = &self.bundle_error {
            body = body.child(alert::banner(
                alert::AlertKind::Danger,
                Some(t(lang, "common.error").into()),
                error.clone(),
                &theme,
            ));
        }
        let diag_body = match &self.diagnostics {
            None => div()
                .text_size(px(12.))
                .text_color(theme.muted)
                .child(if self.diagnostics_error.is_some() {
                    t(lang, "common.empty")
                } else {
                    t(lang, "common.loading")
                })
                .into_any_element(),
            Some(diag) => {
                let mut content = div().flex().flex_col().gap(px(10.)).w_full();
                content = content.child(kv_row(
                    &theme,
                    t(lang, "diagnostics.version"),
                    format!(
                        "{} · {} · {}",
                        diag.version.api_version,
                        diag.version.contract_version,
                        diag.version.service_version
                    ),
                ));
                content = content.child(kv_row(
                    &theme,
                    t(lang, "diagnostics.os"),
                    format!("{} · {}", diag.os, diag.arch),
                ));
                content = content.child(kv_row(
                    &theme,
                    t(lang, "diagnostics.uptime"),
                    t(lang, "diagnostics.seconds").replacen(
                        "{}",
                        &diag.uptime_seconds.to_string(),
                        1,
                    ),
                ));
                content = content.child(kv_row(
                    &theme,
                    t(lang, "diagnostics.storage"),
                    t(lang, "diagnostics.storage_detail")
                        .replacen("{}", &diag.storage.storage_kind, 1)
                        .replacen(
                            "{}",
                            if diag.storage.connected {
                                t(lang, "common.yes")
                            } else {
                                t(lang, "common.no")
                            },
                            1,
                        )
                        .replacen(
                            "{}",
                            diag.storage.database_name.as_deref().unwrap_or("—"),
                            1,
                        ),
                ));
                content = content.child(kv_row(
                    &theme,
                    t(lang, "diagnostics.notifications"),
                    format!(
                        "{} · {}",
                        t(lang, "diagnostics.telegram").replace(
                            "{}",
                            if diag.notifications.telegram_configured {
                                t(lang, "common.yes")
                            } else {
                                t(lang, "common.no")
                            }
                        ),
                        t(lang, "diagnostics.outbox")
                            .replacen("{}", &diag.notifications.outbox_queued.to_string(), 1)
                            .replacen("{}", &diag.notifications.outbox_dead.to_string(), 1)
                    ),
                ));
                let mut worker_rows = vec![table_row(
                    &theme,
                    true,
                    vec![
                        text_cell(t(lang, "diagnostics.worker"), 200., false, &theme),
                        text_cell(t(lang, "diagnostics.state"), 100., false, &theme),
                        text_cell(t(lang, "diagnostics.readiness"), 110., false, &theme),
                        text_cell(t(lang, "diagnostics.alive"), 90., false, &theme),
                        text_cell(t(lang, "diagnostics.restarts"), 70., true, &theme),
                    ],
                )];
                for worker in &diag.workers {
                    worker_rows.push(table_row(
                        &theme,
                        false,
                        vec![
                            text_cell(worker.service_instance_id.clone(), 200., false, &theme),
                            text_cell(
                                observed_state_label(&worker.observed_state, lang),
                                100.,
                                false,
                                &theme,
                            ),
                            text_cell(
                                readiness_string_label(&worker.readiness, lang),
                                110.,
                                false,
                                &theme,
                            ),
                            text_cell(
                                if worker.process_alive {
                                    t(lang, "common.yes")
                                } else {
                                    t(lang, "common.no")
                                },
                                90.,
                                false,
                                &theme,
                            ),
                            text_cell(worker.restart_count.to_string(), 70., true, &theme),
                        ],
                    ));
                }
                content = content.child(div().flex().flex_col().w_full().children(worker_rows));
                content.into_any_element()
            }
        };
        let generate = widgets::button(
            "diagnostics-generate",
            t(lang, "diagnostics.generate_bundle"),
            &theme,
        )
        .when(!self.bundle_generating, |btn| {
            btn.on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                this.open_dialog(
                    DialogKind::GenerateSupportBundle,
                    "diagnostics.bundle_confirm_title",
                    "diagnostics.bundle_confirm_body",
                    None,
                    "diagnostics.generate_bundle",
                    false,
                    cx,
                );
            }))
        });
        let mut bundle_content = div().flex().flex_col().gap(px(10.)).w_full().child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(generate)
                .when(self.bundle_generating, |row| {
                    row.child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme.muted)
                            .child(t(lang, "common.working")),
                    )
                }),
        );
        if let Some(bundle) = &self.support_bundle {
            bundle_content = bundle_content
                .child(
                    div()
                        .text_size(px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.text)
                        .child(
                            t(lang, "diagnostics.bundle_ready")
                                .replacen("{}", &bundle.bundle_id, 1)
                                .replacen("{}", &bundle.snapshot_count.to_string(), 1),
                        ),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(theme.muted)
                        .child(format!(
                            "{}: {}",
                            t(lang, "diagnostics.bundle_summary"),
                            bundle.redacted_summary
                        )),
                );
        }
        body = body.child(panel(
            &theme,
            t(lang, "diagnostics.title"),
            None,
            None,
            diag_body,
        ));
        body = body.child(panel(
            &theme,
            t(lang, "diagnostics.bundle"),
            None,
            None,
            bundle_content,
        ));
        body.into_any_element()
    }

    fn watchlists_screen(&mut self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let theme = *theme;
        let lang = self.settings.language;
        let mut body = div().flex().flex_col().gap(px(16.)).w_full();
        body = body.child(self.page_title(&theme));
        if let Some(error) = &self.watchlist_error {
            body = body.child(alert::banner(
                alert::AlertKind::Danger,
                Some(t(lang, "common.error").into()),
                t(lang, "error.failed").replace("{}", error),
                &theme,
            ));
        }
        let create_form = div()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap(px(10.))
            .items_end()
            .child(labeled_input(
                &theme,
                t(lang, "watchlists.name"),
                self.watchlist_name_input.clone(),
            ))
            .child(labeled_input(
                &theme,
                t(lang, "watchlists.symbols"),
                self.watchlist_symbols_input.clone(),
            ))
            .child(
                widgets::button("watchlist-create", t(lang, "common.create"), &theme).on_click(
                    cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.create_watchlist(window, cx);
                    }),
                ),
            );
        body = body.child(panel(
            &theme,
            t(lang, "watchlists.create"),
            None,
            None,
            create_form,
        ));
        if let Some(edit_id) = self.watchlist_edit_id.clone() {
            let name = self
                .watchlists
                .iter()
                .find(|watchlist| watchlist.id == edit_id)
                .map_or_else(|| edit_id.clone(), |watchlist| watchlist.name.clone());
            let edit_form = div()
                .flex()
                .flex_col()
                .gap(px(10.))
                .w_full()
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(theme.text)
                        .child(t(lang, "watchlists.edit_body").replace("{}", &name)),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap(px(10.))
                        .items_end()
                        .child(labeled_input(
                            &theme,
                            t(lang, "watchlists.symbols"),
                            self.watchlist_symbols_input.clone(),
                        ))
                        .child(
                            widgets::button("watchlist-save", t(lang, "common.save"), &theme)
                                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                    this.save_watchlist_symbols(window, cx);
                                })),
                        )
                        .child(
                            widgets::secondary_button(
                                "watchlist-cancel",
                                t(lang, "common.cancel"),
                                &theme,
                            )
                            .on_click(cx.listener(
                                |this, _: &ClickEvent, window, cx| {
                                    this.watchlist_edit_id = None;
                                    this.watchlist_symbols_input
                                        .update(cx, |input, cx| input.clear(window, cx));
                                    cx.notify();
                                },
                            )),
                        ),
                );
            body = body.child(panel(
                &theme,
                t(lang, "watchlists.edit_title"),
                None,
                None,
                edit_form,
            ));
        }
        if self.watchlists.is_empty() {
            body = body.child(empty_state::view(
                Icon::List,
                t(lang, "empty.watchlists"),
                t(lang, "empty.watchlists_hint"),
                None,
                &theme,
            ));
        } else {
            let mut cards = div().flex().flex_col().gap(px(10.)).w_full();
            for (index, watchlist) in self.watchlists.iter().enumerate() {
                let mut chips = div().flex().flex_row().flex_wrap().gap(px(6.));
                for symbol in &watchlist.symbols {
                    chips = chips.child(widgets::badge(
                        symbol.clone(),
                        theme.text,
                        theme.surface_hover,
                        &theme,
                    ));
                }
                let id_edit = watchlist.id.clone();
                let symbols_edit = watchlist.symbols.clone();
                let id_delete = watchlist.id.clone();
                let name_delete = watchlist.name.clone();
                let header = div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.text)
                                    .child(watchlist.name.clone()),
                            )
                            .when(watchlist.is_default, |row| {
                                row.child(widgets::badge(
                                    t(lang, "watchlists.default"),
                                    theme.accent,
                                    theme.accent_bg(),
                                    &theme,
                                ))
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .child(
                                widgets::icon_button(
                                    ("watchlist-edit", index),
                                    Icon::Wrench,
                                    t(lang, "watchlists.edit_symbols"),
                                    &theme,
                                )
                                .on_click(cx.listener(
                                    move |this, _: &ClickEvent, window, cx| {
                                        this.begin_edit_watchlist(
                                            id_edit.clone(),
                                            symbols_edit.clone(),
                                            window,
                                            cx,
                                        );
                                    },
                                )),
                            )
                            .child(
                                widgets::icon_button(
                                    ("watchlist-delete", index),
                                    Icon::Trash2,
                                    t(lang, "common.delete"),
                                    &theme,
                                )
                                .on_click(cx.listener(
                                    move |this, _: &ClickEvent, _w, cx| {
                                        this.open_dialog(
                                            DialogKind::DeleteWatchlist {
                                                id: id_delete.clone(),
                                            },
                                            "watchlists.delete_title",
                                            "watchlists.delete_body",
                                            Some(&name_delete),
                                            "common.delete",
                                            true,
                                            cx,
                                        );
                                    },
                                )),
                            ),
                    );
                cards = cards.child(
                    div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .p(px(14.))
                        .rounded(theme.r(10.))
                        .bg(theme.surface)
                        .border_1()
                        .border_color(theme.border)
                        .child(header)
                        .child(chips),
                );
            }
            body = body.child(cards);
        }
        body.into_any_element()
    }

    fn settings_screen(&mut self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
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
            .child(kv_row(&theme, t(lang, "settings.api_url"), api_url))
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
        body.into_any_element()
    }

    fn slideover_body(
        &self,
        kind: &SlideoverKind,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *theme;
        let lang = self.settings.language;
        match kind {
            SlideoverKind::Terms => div()
                .text_size(px(12.))
                .line_height(px(19.))
                .text_color(theme.text)
                .child(t(lang, "terms.body"))
                .into_any_element(),
            SlideoverKind::Security => div()
                .text_size(px(12.))
                .line_height(px(19.))
                .text_color(theme.text)
                .child(t(lang, "security.body"))
                .into_any_element(),
            SlideoverKind::Research(_) => {
                if let Some(error) = &self.research_detail_error {
                    return alert::banner(
                        alert::AlertKind::Danger,
                        Some(t(lang, "common.error").into()),
                        t(lang, "error.failed").replace("{}", error),
                        &theme,
                    )
                    .into_any_element();
                }
                let Some(event) = self.research_detail.as_ref() else {
                    return div()
                        .text_size(px(12.))
                        .text_color(theme.muted)
                        .child(t(lang, "common.loading"))
                        .into_any_element();
                };
                let mut content = div().flex().flex_col().gap(px(8.)).w_full();
                content = content
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .text_size(px(15.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.text)
                                    .child(format!("{} · {}", event.symbol, event.event_type)),
                            )
                            .child(widgets::badge(
                                direction_label(event.direction, lang),
                                match event.direction {
                                    1 => theme.success,
                                    -1 => theme.danger,
                                    _ => theme.muted,
                                },
                                theme.surface_hover,
                                &theme,
                            )),
                    )
                    .child(kv_row(
                        &theme,
                        t(lang, "signals.timeframe"),
                        event.timeframe.clone(),
                    ))
                    .child(kv_row(
                        &theme,
                        t(lang, "signals.score"),
                        format!("{:.4}", event.score),
                    ))
                    .child(kv_row(
                        &theme,
                        t(lang, "signals.quality"),
                        quality_label(event.quality_state, lang),
                    ))
                    .child(kv_row(
                        &theme,
                        t(lang, "signals.freshness"),
                        freshness_label(event.freshness, lang),
                    ))
                    .child(kv_row(
                        &theme,
                        t(lang, "signals.method"),
                        format!("{} v{}", event.method, event.method_version),
                    ))
                    .child(kv_row(
                        &theme,
                        t(lang, "signals.observed"),
                        format_datetime(&event.observed_at),
                    ))
                    .child(kv_row(
                        &theme,
                        t(lang, "signals.detected"),
                        format_datetime(&event.detected_at),
                    ))
                    .child(kv_row(
                        &theme,
                        t(lang, "signals.source"),
                        format!("{} / {}", event.source_id, event.provider_method),
                    ))
                    .child(kv_row(
                        &theme,
                        t(lang, "signals.producer"),
                        format!("{} · {}", event.producer_version, event.schema_version),
                    ))
                    .child(kv_row(
                        &theme,
                        t(lang, "signals.input_snapshot"),
                        event.input_snapshot_id.clone(),
                    ));
                if !event.context.is_empty() {
                    let mut context_text = Vec::new();
                    for (key, value) in &event.context {
                        context_text.push(format!("{key}={value}"));
                    }
                    content = content.child(kv_row(
                        &theme,
                        t(lang, "signals.context"),
                        context_text.join(" · "),
                    ));
                }
                if !event.evidence.is_empty() {
                    let mut evidence_text = Vec::new();
                    for (key, value) in &event.evidence {
                        evidence_text.push(format!("{key}={value:.4}"));
                    }
                    content = content.child(kv_row(
                        &theme,
                        t(lang, "signals.evidence"),
                        evidence_text.join(" · "),
                    ));
                }
                if !event.quality_reasons.is_empty() {
                    content = content.child(kv_row(
                        &theme,
                        t(lang, "signals.quality_reasons"),
                        event.quality_reasons.join(" · "),
                    ));
                }
                let event_id = event.id.clone();
                content = content.child(
                    div().pt(px(4.)).child(
                        widgets::button(
                            "research-request-briefing",
                            t(lang, "signals.request_briefing"),
                            &theme,
                        )
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, _w, cx| {
                                this.send(WorkerCommand::RequestBriefing {
                                    research_event_id: event_id.clone(),
                                });
                                cx.notify();
                            },
                        )),
                    ),
                );
                content.into_any_element()
            }
            SlideoverKind::News(_) => {
                if let Some(error) = &self.news_detail_error {
                    return alert::banner(
                        alert::AlertKind::Danger,
                        Some(t(lang, "common.error").into()),
                        t(lang, "error.failed").replace("{}", error),
                        &theme,
                    )
                    .into_any_element();
                }
                let Some(item) = self.news_detail.as_ref() else {
                    return div()
                        .text_size(px(12.))
                        .text_color(theme.muted)
                        .child(t(lang, "common.loading"))
                        .into_any_element();
                };
                let mut content = div().flex().flex_col().gap(px(8.)).w_full();
                content = content
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.text)
                            .child(item.title.clone()),
                    )
                    .child(kv_row(
                        &theme,
                        t(lang, "news.source"),
                        item.source_id.clone(),
                    ))
                    .child(kv_row(
                        &theme,
                        t(lang, "news.market_group"),
                        item.market_group.clone(),
                    ))
                    .child(kv_row(
                        &theme,
                        t(lang, "news.level"),
                        news_level_label(item.level, lang),
                    ))
                    .child(kv_row(
                        &theme,
                        t(lang, "news.direction"),
                        news_direction_label(item.direction, lang),
                    ))
                    .child(kv_row(
                        &theme,
                        t(lang, "news.score"),
                        format!("{:.4}", item.score),
                    ))
                    .child(kv_row(
                        &theme,
                        t(lang, "news.published"),
                        item.published_at
                            .as_ref()
                            .map_or_else(|| "—".to_owned(), format_datetime),
                    ))
                    .child(kv_row(
                        &theme,
                        t(lang, "news.freshness"),
                        freshness_label_news(item.freshness, lang),
                    ))
                    .child(kv_row(
                        &theme,
                        t(lang, "news.tags"),
                        if item.tags.is_empty() {
                            "—".to_owned()
                        } else {
                            item.tags.join(", ")
                        },
                    ))
                    .child(kv_row(&theme, t(lang, "news.open_link"), item.url.clone()))
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme.muted)
                            .child(format!("{}:", t(lang, "news.excerpt"))),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .line_height(px(18.))
                            .text_color(theme.text)
                            .child(item.excerpt.clone()),
                    );
                content.into_any_element()
            }
            SlideoverKind::Briefing(_) => {
                if let Some(error) = &self.briefing_detail_error {
                    return alert::banner(
                        alert::AlertKind::Danger,
                        Some(t(lang, "common.error").into()),
                        t(lang, "error.failed").replace("{}", error),
                        &theme,
                    )
                    .into_any_element();
                }
                let Some(briefing) = self.briefing_detail.as_ref() else {
                    return div()
                        .text_size(px(12.))
                        .text_color(theme.muted)
                        .child(t(lang, "common.loading"))
                        .into_any_element();
                };
                let mut content = div().flex().flex_col().gap(px(8.)).w_full();
                content = content
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.text)
                            .child(briefing_task_label(briefing.task, lang)),
                    )
                    .child(kv_row(
                        &theme,
                        t(lang, "briefings.provider"),
                        briefing.provider_id.clone(),
                    ))
                    .child(kv_row(
                        &theme,
                        t(lang, "briefings.model"),
                        briefing.model_id.clone(),
                    ))
                    .child(kv_row(
                        &theme,
                        t(lang, "briefings.generated"),
                        format_datetime(&briefing.generated_at),
                    ));
                for (title_key, items) in [
                    ("briefings.facts", &briefing.facts),
                    ("briefings.interpretations", &briefing.interpretations),
                    ("briefings.uncertainties", &briefing.uncertainties),
                    ("briefings.missing_inputs", &briefing.missing_inputs),
                    ("briefings.stale_inputs", &briefing.stale_inputs),
                ] {
                    let lines = if items.is_empty() {
                        "—".to_owned()
                    } else {
                        items.join("\n")
                    };
                    content = content
                        .child(
                            div()
                                .text_size(px(11.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.muted)
                                .child(t(lang, title_key)),
                        )
                        .child(
                            div()
                                .text_size(px(12.))
                                .line_height(px(18.))
                                .text_color(theme.text)
                                .child(lines),
                        );
                }
                if !briefing.references.is_empty() {
                    let refs = briefing
                        .references
                        .iter()
                        .map(|reference| format!("{:?}: {}", reference.kind, reference.value))
                        .collect::<Vec<_>>()
                        .join("\n");
                    content = content
                        .child(
                            div()
                                .text_size(px(11.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.muted)
                                .child(t(lang, "briefings.references")),
                        )
                        .child(
                            div()
                                .text_size(px(12.))
                                .line_height(px(18.))
                                .text_color(theme.text)
                                .child(refs),
                        );
                }
                content.into_any_element()
            }
        }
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

        root
    }
}

fn is_dark(appearance: WindowAppearance) -> bool {
    matches!(
        appearance,
        WindowAppearance::Dark | WindowAppearance::VibrantDark
    )
}

fn panel(
    theme: &Theme,
    title: impl Into<SharedString>,
    meta: Option<String>,
    actions: Option<AnyElement>,
    body: impl IntoElement,
) -> gpui::Div {
    let theme = *theme;
    let title: SharedString = title.into();
    let mut head = div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.))
        .px(px(16.))
        .py(px(10.))
        .border_b_1()
        .border_color(theme.border)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .min_w(px(0.))
                .child(
                    div()
                        .truncate()
                        .text_size(px(11.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.muted)
                        .child(title),
                )
                .when_some(meta, |row, meta| {
                    row.child(div().text_size(px(10.)).text_color(theme.muted).child(meta))
                }),
        );
    if let Some(actions) = actions {
        head = head.child(div().flex_none().child(actions));
    }
    div()
        .w_full()
        .min_w(px(0.))
        .rounded(theme.r(10.))
        .bg(theme.surface)
        .border_1()
        .border_color(theme.border)
        .overflow_hidden()
        .child(head)
        .child(div().p(px(14.)).child(body))
}

fn table_row(theme: &Theme, header: bool, columns: Vec<AnyElement>) -> gpui::Div {
    let theme = *theme;
    div()
        .flex()
        .w_full()
        .items_center()
        .gap(px(8.))
        .px(px(4.))
        .py(px(6.))
        .text_size(px(11.))
        .when(header, |style| {
            style
                .border_b_1()
                .border_color(theme.border)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.muted)
        })
        .when(!header, |style| {
            style.border_b_1().border_color(theme.border.opacity(0.5))
        })
        .children(columns)
}

fn text_cell(text: impl Into<SharedString>, width: f32, right: bool, theme: &Theme) -> AnyElement {
    let theme = *theme;
    div()
        .w(px(width))
        .flex_none()
        .truncate()
        .text_size(px(11.))
        .text_color(theme.text)
        .when(right, |style| style.text_right())
        .child(text.into())
        .into_any_element()
}

fn labeled_input(
    theme: &Theme,
    label: impl Into<SharedString>,
    input: Entity<TextInput>,
) -> gpui::Div {
    let theme = *theme;
    div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .flex_1()
        .min_w(px(140.))
        .child(
            div()
                .text_size(px(10.))
                .text_color(theme.muted)
                .child(label.into()),
        )
        .child(input)
}

fn setting_row(theme: &Theme, label: impl Into<SharedString>, control: AnyElement) -> gpui::Div {
    let theme = *theme;
    div()
        .flex()
        .items_start()
        .justify_between()
        .gap(px(16.))
        .w_full()
        .child(
            div()
                .w(px(180.))
                .flex_none()
                .text_size(px(12.))
                .text_color(theme.text)
                .child(label.into()),
        )
        .child(div().flex_1().min_w(px(0.)).child(control))
}

fn kv_row(
    theme: &Theme,
    label: impl Into<SharedString>,
    value: impl Into<SharedString>,
) -> gpui::Div {
    let theme = *theme;
    div()
        .flex()
        .items_start()
        .gap(px(12.))
        .w_full()
        .text_size(px(12.))
        .child(
            div()
                .w(px(150.))
                .flex_none()
                .text_color(theme.muted)
                .child(label.into()),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .text_color(theme.text)
                .child(value.into()),
        )
}

pub fn parse_symbols(raw: &str) -> Vec<String> {
    raw.split(',')
        .map(|part| part.trim().to_owned())
        .filter(|part| !part.is_empty())
        .collect()
}

fn format_number(value: Option<f64>) -> String {
    value.map_or_else(|| "—".to_owned(), |value| format!("{value:.4}"))
}

fn format_percent(value: Option<f64>) -> String {
    value.map_or_else(|| "—".to_owned(), |value| format!("{value:+.2}%"))
}

fn format_time(dt: &chrono::DateTime<chrono::Utc>) -> String {
    dt.with_timezone(&Local).format("%H:%M:%S").to_string()
}

fn format_datetime(dt: &chrono::DateTime<chrono::Utc>) -> String {
    dt.with_timezone(&Local)
        .format("%Y-%m-%d %H:%M:%S")
        .to_string()
}

fn short_service_name(definition_id: &str) -> String {
    definition_id.replace('-', " ")
}

fn direction_label(direction: i8, lang: Language) -> SharedString {
    match direction {
        1 => t(lang, "signals.bullish"),
        -1 => t(lang, "signals.bearish"),
        _ => t(lang, "signals.neutral"),
    }
    .into()
}

fn market_state_key(state: MarketStateDto) -> &'static str {
    match state {
        MarketStateDto::Ok => "market.state_ok",
        MarketStateDto::Partial => "market.state_partial",
        MarketStateDto::Stale => "market.state_stale",
        MarketStateDto::Empty => "market.state_empty",
    }
}

fn market_state_color(theme: &Theme, state: MarketStateDto) -> Hsla {
    match state {
        MarketStateDto::Ok => theme.success,
        MarketStateDto::Partial => theme.warning,
        MarketStateDto::Stale => theme.warning,
        MarketStateDto::Empty => theme.muted,
    }
}

fn readiness_color(theme: &Theme, readiness: ReadinessDto) -> Hsla {
    match readiness {
        ReadinessDto::Ready => theme.success,
        ReadinessDto::Degraded => theme.warning,
        ReadinessDto::NotReady => theme.danger,
        ReadinessDto::Unknown => theme.muted,
    }
}

fn observed_state_color(theme: &Theme, state: &str) -> Hsla {
    match state {
        "RUNNING" => theme.success,
        "STARTING" | "STOPPING" => theme.warning,
        "FAILED" => theme.danger,
        _ => theme.muted,
    }
}

fn status_color(theme: &Theme, status: OperationStatusDto) -> Hsla {
    match status {
        OperationStatusDto::Succeeded => theme.success,
        OperationStatusDto::Failed | OperationStatusDto::Expired => theme.danger,
        OperationStatusDto::Cancelled => theme.muted,
        _ => theme.warning,
    }
}

fn ai_job_status_label(status: AiJobStatusDto, lang: Language) -> &'static str {
    t(
        lang,
        match status {
            AiJobStatusDto::Queued => "job.queued",
            AiJobStatusDto::Claimed => "job.claimed",
            AiJobStatusDto::Succeeded => "job.succeeded",
            AiJobStatusDto::Failed => "job.failed",
            AiJobStatusDto::Expired => "job.expired",
            AiJobStatusDto::OutcomeUnknown => "job.outcome_unknown",
        },
    )
}

fn quality_label(quality: ResearchQualityDto, lang: Language) -> &'static str {
    t(
        lang,
        match quality {
            ResearchQualityDto::Complete => "quality.complete",
            ResearchQualityDto::Partial => "quality.partial",
            ResearchQualityDto::Unknown => "quality.unknown",
        },
    )
}

fn freshness_label(freshness: ResearchFreshnessDto, lang: Language) -> &'static str {
    t(
        lang,
        match freshness {
            ResearchFreshnessDto::Fresh => "signals.fresh",
            ResearchFreshnessDto::Stale => "signals.stale",
        },
    )
}

fn freshness_label_news(freshness: NewsFreshnessDto, lang: Language) -> &'static str {
    t(
        lang,
        match freshness {
            NewsFreshnessDto::Fresh => "signals.fresh",
            NewsFreshnessDto::Stale => "signals.stale",
        },
    )
}

fn news_level_label(level: NewsLevelDto, lang: Language) -> &'static str {
    t(
        lang,
        match level {
            NewsLevelDto::High => "news.level_high",
            NewsLevelDto::Med => "news.level_med",
            NewsLevelDto::Low => "news.level_low",
        },
    )
}

fn news_direction_label(direction: NewsDirectionDto, lang: Language) -> &'static str {
    t(
        lang,
        match direction {
            NewsDirectionDto::Pos => "news.dir_pos",
            NewsDirectionDto::Neg => "news.dir_neg",
            NewsDirectionDto::Flat => "news.dir_flat",
        },
    )
}

fn news_health_label(health: NewsHealthStateDto, lang: Language) -> &'static str {
    t(
        lang,
        match health {
            NewsHealthStateDto::Ok => "news.health_ok",
            NewsHealthStateDto::Degraded => "news.health_degraded",
            NewsHealthStateDto::Down => "news.health_down",
            NewsHealthStateDto::Unknown => "news.health_unknown",
        },
    )
}

fn notification_channel_label(channel: NotificationChannelDto, lang: Language) -> &'static str {
    t(
        lang,
        match channel {
            NotificationChannelDto::Telegram => "notification.channel_telegram",
            NotificationChannelDto::WebPush => "notification.channel_web_push",
            NotificationChannelDto::Electron => "notification.channel_electron",
        },
    )
}

fn notification_priority_label(priority: NotificationPriorityDto, lang: Language) -> &'static str {
    t(
        lang,
        match priority {
            NotificationPriorityDto::Info => "notification.priority_info",
            NotificationPriorityDto::Normal => "notification.priority_normal",
            NotificationPriorityDto::Important => "notification.priority_important",
            NotificationPriorityDto::Critical => "notification.priority_critical",
        },
    )
}

fn notification_state_label(state: NotificationStateDto, lang: Language) -> &'static str {
    t(
        lang,
        match state {
            NotificationStateDto::Queued => "notification.state_queued",
            NotificationStateDto::Sent => "notification.state_sent",
            NotificationStateDto::Accepted => "notification.state_accepted",
            NotificationStateDto::Failed => "notification.state_failed",
        },
    )
}

fn briefing_task_label(task: AiBriefingTaskDto, lang: Language) -> &'static str {
    t(
        lang,
        match task {
            AiBriefingTaskDto::NewsClassification => "briefings.task_news_classification",
            AiBriefingTaskDto::NewsSummary => "briefings.task_news_summary",
            AiBriefingTaskDto::MarketBriefing => "briefings.task_market_briefing",
            AiBriefingTaskDto::ResearchExplanation => "briefings.task_research_explanation",
            AiBriefingTaskDto::DailyDigest => "briefings.task_daily_digest",
        },
    )
}

fn readiness_label(readiness: ReadinessDto, lang: Language) -> &'static str {
    t(
        lang,
        match readiness {
            ReadinessDto::Ready => "readiness.ready",
            ReadinessDto::Degraded => "readiness.degraded",
            ReadinessDto::NotReady => "readiness.not_ready",
            ReadinessDto::Unknown => "readiness.unknown",
        },
    )
}

fn readiness_string_label(readiness: &str, lang: Language) -> String {
    match readiness.to_ascii_uppercase().as_str() {
        "READY" => t(lang, "readiness.ready").to_owned(),
        "DEGRADED" => t(lang, "readiness.degraded").to_owned(),
        "NOT_READY" => t(lang, "readiness.not_ready").to_owned(),
        "UNKNOWN" => t(lang, "readiness.unknown").to_owned(),
        _ => readiness.to_owned(),
    }
}

fn observed_state_label(state: &str, lang: Language) -> String {
    match state.to_ascii_uppercase().as_str() {
        "RUNNING" => t(lang, "state.running").to_owned(),
        "STARTING" => t(lang, "state.starting").to_owned(),
        "STOPPING" => t(lang, "state.stopping").to_owned(),
        "FAILED" => t(lang, "state.failed").to_owned(),
        "STOPPED" => t(lang, "state.stopped").to_owned(),
        "UNKNOWN" => t(lang, "state.unknown").to_owned(),
        _ => state.to_owned(),
    }
}

fn operation_status_label(status: OperationStatusDto, lang: Language) -> &'static str {
    t(
        lang,
        match status {
            OperationStatusDto::Accepted => "operation.accepted",
            OperationStatusDto::Queued => "operation.queued",
            OperationStatusDto::Claimed => "operation.claimed",
            OperationStatusDto::Running => "operation.running",
            OperationStatusDto::Succeeded => "operation.succeeded",
            OperationStatusDto::Failed => "operation.failed",
            OperationStatusDto::Cancelled => "operation.cancelled",
            OperationStatusDto::Expired => "operation.expired",
        },
    )
}

fn connection_label(state: &ConnectionState, lang: Language) -> String {
    match state {
        ConnectionState::Connecting => t(lang, "status.connecting").to_owned(),
        ConnectionState::Connected => t(lang, "status.connected").to_owned(),
        ConnectionState::Disconnected(_) => t(lang, "status.disconnected").to_owned(),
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
