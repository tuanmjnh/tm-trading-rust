use std::collections::BTreeSet;
use std::time::Duration;

use chrono::Local;
use crossbeam::channel::{Receiver, unbounded};
use tm_trading_api_client::{ManagementApiClient, new_idempotency_key};
use tm_trading_contracts::{
    AiBriefingDto, AiBriefingQueryDto, AiJobDto, AiJobQueryDto, AiJobTaskDto, AiModelDto,
    AiTaskRouteDto, DashboardSummaryDto, MarketCandlesDto, MarketFundingDto, MarketIntelligenceDto,
    MarketLiquidationDto, MarketOverviewDto, MarketPulseDto, NewAiJobDto, NewAiModelDto,
    NewAiProviderProfileDto, NewAiTaskRouteDto, NewsClusterQueryDto, NewsQueryDto,
    NotificationLogQueryDto, NotificationOutboxQueryDto, NotificationOutboxSummaryDto,
    NotificationSummaryQueryDto, OperationActionDto, OperationResponse, ResearchEventDto,
    ResearchEventQueryDto, SendTestNotificationRequest, SendTestNotificationResponse,
    ServiceSnapshot, SupportBundleDto, SystemDiagnosticsDto, WatchlistDto,
};

use super::{ConnectionState, REFRESH_INTERVAL, ToastKind};

pub(super) enum WorkerCommand {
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
        timeframe: String,
    },
    LoadOlderCandles {
        symbol: String,
        timeframe: String,
        before_ms: i64,
    },
    SetSignalsFilter {
        timeframe: String,
        limit: u32,
    },
    SetMarketTimeframe(String),
}

pub(super) enum WorkerUpdate {
    Connection(ConnectionState),
    Services(Vec<ServiceSnapshot>),
    LocalProcesses(Vec<crate::services::local_stack::LocalProcessInfo>),
    Summary(Result<DashboardSummaryDto, String>),
    RefreshedAt(String),
    Watchlists(Result<Vec<WatchlistDto>, String>),
    MarketOverview(Result<MarketOverviewDto, String>),
    MarketPulse(Result<MarketPulseDto, String>),
    MarketCandles(Result<MarketCandlesDto, String>),
    OlderCandles(Result<MarketCandlesDto, String>),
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

pub(super) fn spawn_worker(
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
                // Always fetch up to 1000 bars so Ctrl+Scroll zooming and history
                // panning slice purely in memory with zero network calls.
                const CHART_CACHE_LIMIT: usize = 1000;
                let mut chart_symbol: Option<String> = None;
                let mut chart_timeframe: String = "1m".to_owned();
                let mut market_timeframe: String = "15m".to_owned();
                let mut signals_timeframe: String = "15m".to_owned();
                let mut signals_limit: usize = 50;
                loop {
                    let mut pending_select_chart: Option<(String, String)> = None;
                    let mut pending_older_chart: Option<(String, String, i64)> = None;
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
                            WorkerCommand::SelectChart { symbol, timeframe } => {
                                // Coalesce rapid timeframe/symbol switches so we only fetch
                                // the latest selection and never block behind stale requests.
                                chart_symbol = Some(symbol.clone());
                                chart_timeframe = timeframe.clone();
                                pending_select_chart = Some((symbol, timeframe));
                                pending_older_chart = None;
                            }
                            WorkerCommand::LoadOlderCandles {
                                symbol,
                                timeframe,
                                before_ms,
                            } => {
                                // Only keep the latest cursor request for the active series.
                                if chart_symbol.as_deref() == Some(symbol.as_str())
                                    && chart_timeframe == timeframe
                                {
                                    pending_older_chart = Some((symbol, timeframe, before_ms));
                                }
                            }
                            WorkerCommand::SetMarketTimeframe(tf) => {
                                market_timeframe = tf;
                            }
                            WorkerCommand::SetSignalsFilter { timeframe, limit } => {
                                signals_timeframe = timeframe;
                                signals_limit = limit.clamp(1, 200) as usize;
                                let tf_filter =
                                    if signals_timeframe.is_empty() || signals_timeframe == "all" {
                                        None
                                    } else {
                                        Some(signals_timeframe.clone())
                                    };
                                let query = ResearchEventQueryDto {
                                    timeframe: tf_filter,
                                    limit: Some(signals_limit),
                                    ..ResearchEventQueryDto::default()
                                };
                                let _ = upd_tx.send(WorkerUpdate::ResearchList(
                                    client
                                        .list_research_events(&query)
                                        .await
                                        .map(|list| list.events)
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

                    if let Some((symbol, timeframe)) = pending_select_chart.take() {
                        let _ = upd_tx.send(WorkerUpdate::MarketCandles(
                            client
                                .market_candles(&symbol, &timeframe, CHART_CACHE_LIMIT)
                                .await
                                .map_err(|e| e.to_string()),
                        ));
                    } else if let Some((symbol, timeframe, before_ms)) = pending_older_chart.take()
                    {
                        let _ = upd_tx.send(WorkerUpdate::OlderCandles(
                            client
                                .market_candles_before(
                                    &symbol,
                                    &timeframe,
                                    CHART_CACHE_LIMIT,
                                    Some(before_ms),
                                )
                                .await
                                .map_err(|e| e.to_string()),
                        ));
                    }

                    // Skip heavy polling while user just triggered a chart switch so
                    // interactive timeframe changes stay responsive.
                    let (overview, pulse) = tokio::join!(
                        client.market_overview(&symbols, &market_timeframe, 60),
                        client.market_pulse(&symbols, &market_timeframe, 60)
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
                                .market_candles(&symbol, &chart_timeframe, CHART_CACHE_LIMIT)
                                .await
                                .map_err(|e| e.to_string()),
                        ));
                    }

                    let signals_tf = if signals_timeframe.is_empty() || signals_timeframe == "all" {
                        None
                    } else {
                        Some(signals_timeframe.clone())
                    };
                    let research_query = ResearchEventQueryDto {
                        timeframe: signals_tf,
                        limit: Some(signals_limit),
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
                    if tick.is_multiple_of(5) {
                        let local_procs = tokio::task::spawn_blocking(|| {
                            crate::services::local_stack::scan_local_processes(
                                crate::services::settings::PowerShellMode::Auto,
                            )
                        })
                        .await
                        .unwrap_or_default();
                        let _ = upd_tx.send(WorkerUpdate::LocalProcesses(local_procs));
                    }
                    // Sleep up to REFRESH_INTERVAL, waking within 50ms when the UI sends a
                    // command so timeframe/symbol switches feel instant.
                    let steps = (REFRESH_INTERVAL * 1000) / 50;
                    for _ in 0..steps {
                        if !cmd_rx.is_empty() {
                            break;
                        }
                        tokio::time::sleep(Duration::from_millis(50)).await;
                    }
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
