use std::collections::BTreeSet;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use chrono::{TimeZone, Utc};
use tm_trading_contracts::{
    AiSummaryDto, ApiVersionInfo, BackupArchiveDto, BackupPayloadDto, DashboardSectionStatus,
    DashboardSummaryDto, MarketSummaryDto, NewsSummaryDto, NotificationDiagnosticsDto,
    NotificationsSummaryDto, ObservedStateDto, ReadinessDto, ResearchSummaryDto,
    RestoreBackupRequestDto, RestoreBackupResultDto, ServicesSummaryDto, StorageDiagnosticsDto,
    SupportBundleDto, SystemDiagnosticsDto, WatchlistDto, WorkerDiagnosticsDto,
};
use tm_trading_domain::{
    AiModel, AiProviderKind, AiProviderProfile, AiTaskKind, AiTaskRoute, NewAiModel,
    NewAiProviderProfile, NewAiTaskRoute,
};
use uuid::Uuid;

use crate::ai_models::to_dto as model_to_dto;
use crate::ai_providers::to_dto as provider_to_dto;
use crate::ai_task_routes::to_dto as route_to_dto;
use crate::auth::{AuthContext, CAPABILITY_SERVICE_CONTROL, CAPABILITY_SERVICE_READ};
use crate::error::ApiError;
use crate::state::AppState;

/// Requests a graceful Management API shutdown through the local control channel.
pub async fn request_shutdown(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<(StatusCode, Json<serde_json::Value>), ApiError> {
    auth.require_capability(CAPABILITY_SERVICE_CONTROL)?;
    state.shutdown_notify.notify_one();
    Ok((
        StatusCode::ACCEPTED,
        Json(serde_json::json!({"status": "shutdown_requested"})),
    ))
}

/// Returns a secret-redacted system diagnostics report.
pub async fn system_diagnostics(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<SystemDiagnosticsDto>, ApiError> {
    auth.require_capability(CAPABILITY_SERVICE_READ)?;
    let diagnostics = collect_diagnostics(&state).await?;
    Ok(Json(diagnostics))
}

/// Generates a diagnostic support bundle.
pub async fn create_support_bundle(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<SupportBundleDto>, ApiError> {
    auth.require_capability(CAPABILITY_SERVICE_READ)?;
    let now = Utc::now();
    let diagnostics = collect_diagnostics(&state).await?;
    let snapshot_count = diagnostics.workers.len();
    let bundle_id = format!("bundle_{}", Uuid::new_v4().simple());
    let redacted_summary = format!(
        "Support bundle {bundle_id} generated at {now}. Storage: {}, Workers: {snapshot_count}, Telegram: {}. Secrets and credentials strictly redacted.",
        diagnostics.storage.storage_kind,
        if diagnostics.notifications.telegram_configured {
            "configured"
        } else {
            "unconfigured"
        }
    );

    Ok(Json(SupportBundleDto {
        bundle_id,
        generated_at: now,
        diagnostics,
        snapshot_count,
        redacted_summary,
    }))
}

/// Returns aggregated high-density metrics for the Unified Dashboard.
///
/// Every count is a real repository aggregate scoped to the authenticated
/// subject. A read failure becomes an explicit `error` or `partial` status
/// with a stable error code; it never becomes a zero or a fabricated value.
pub async fn dashboard_summary(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<DashboardSummaryDto>, ApiError> {
    auth.require_capability(CAPABILITY_SERVICE_READ)?;
    let now = Utc::now();
    let past_24h = now - chrono::Duration::hours(24);
    let owner = auth.subject();

    // 1. Services Summary. `sample-worker` is diagnostic and is not a business worker.
    let services = match state.services.list().await {
        Ok(snapshots) => {
            let business: Vec<_> = snapshots
                .into_iter()
                .filter(|snapshot| snapshot.service_definition_id != "sample-worker")
                .collect();
            let mut running_services = 0;
            let mut ready_services = 0;
            let mut degraded_services = 0;
            let mut failed_services = 0;
            let mut stopped_services = 0;
            for s in &business {
                match s.observed_state {
                    ObservedStateDto::Running => running_services += 1,
                    ObservedStateDto::Failed => failed_services += 1,
                    ObservedStateDto::Stopped => stopped_services += 1,
                    _ => {}
                }
                match s.readiness {
                    ReadinessDto::Ready => ready_services += 1,
                    ReadinessDto::Degraded => degraded_services += 1,
                    ReadinessDto::NotReady | ReadinessDto::Unknown => {}
                }
            }
            let status = if business.is_empty() {
                DashboardSectionStatus::Empty
            } else {
                DashboardSectionStatus::Ok
            };
            ServicesSummaryDto {
                total: business.len(),
                running: running_services,
                ready: ready_services,
                degraded: degraded_services,
                failed: failed_services,
                stopped: stopped_services,
                status,
                error_code: None,
            }
        }
        Err(error) => {
            tracing::warn!(%error, "dashboard summary could not read service snapshots");
            ServicesSummaryDto {
                total: 0,
                running: 0,
                ready: 0,
                degraded: 0,
                failed: 0,
                stopped: 0,
                status: DashboardSectionStatus::Error,
                error_code: Some("services_unavailable".to_owned()),
            }
        }
    };

    // 2. Market Summary
    let watchlists_result = state.watchlists.list(owner).await;
    let candles_result = state.candles.stats().await;
    let tracked_symbols = match &watchlists_result {
        Ok(watchlists) => {
            let mut symbols = BTreeSet::new();
            for wl in watchlists {
                symbols.extend(wl.symbols().iter().cloned());
            }
            symbols.len()
        }
        Err(error) => {
            tracing::warn!(%error, "dashboard summary could not read watchlists");
            0
        }
    };
    let (total_candles, last_candle_at) = match &candles_result {
        Ok(stats) => (
            stats.total,
            stats
                .last_open_time_ms
                .and_then(|millis| Utc.timestamp_millis_opt(millis).single()),
        ),
        Err(error) => {
            tracing::warn!(%error, "dashboard summary could not read candle stats");
            (0, None)
        }
    };
    let market_error = match (&watchlists_result, &candles_result) {
        (Err(_), Err(_)) => Some((DashboardSectionStatus::Error, "market_unavailable")),
        (Err(_), Ok(_)) => Some((DashboardSectionStatus::Partial, "watchlists_unavailable")),
        (Ok(_), Err(_)) => Some((DashboardSectionStatus::Partial, "candles_unavailable")),
        (Ok(_), Ok(_)) if tracked_symbols == 0 && total_candles == 0 => {
            Some((DashboardSectionStatus::Empty, ""))
        }
        (Ok(_), Ok(_)) => None,
    };
    let market = MarketSummaryDto {
        tracked_symbols,
        total_candles,
        last_candle_at,
        status: market_error.map_or(DashboardSectionStatus::Ok, |(status, _)| status),
        error_code: market_error.and_then(|(_, code)| {
            if code.is_empty() {
                None
            } else {
                Some(code.to_owned())
            }
        }),
    };

    // 3. Research Summary
    let all_time_query = tm_trading_storage::ResearchEventQuery {
        owner_scope: Some(owner.to_owned()),
        limit: 1,
        ..Default::default()
    };
    let last_24h_query = tm_trading_storage::ResearchEventQuery {
        owner_scope: Some(owner.to_owned()),
        since: Some(past_24h),
        limit: 1,
        ..Default::default()
    };
    let total_events_result = state.research_events.count(&all_time_query).await;
    let events_24h_result = state.research_events.count(&last_24h_query).await;
    let last_event_result = state.research_events.list(&all_time_query).await;
    for (label, failed) in [
        ("count", total_events_result.is_err()),
        ("24h count", events_24h_result.is_err()),
        ("latest", last_event_result.is_err()),
    ] {
        if failed {
            tracing::warn!(label, "dashboard summary could not read research events");
        }
    }
    let research_error = match (
        total_events_result.is_ok(),
        events_24h_result.is_ok() && last_event_result.is_ok(),
    ) {
        (false, _) => Some((DashboardSectionStatus::Error, "research_unavailable")),
        (true, false) => Some((DashboardSectionStatus::Partial, "research_partial")),
        (true, true) if total_events_result.as_ref().is_ok_and(|count| *count == 0) => {
            Some((DashboardSectionStatus::Empty, ""))
        }
        (true, true) => None,
    };
    let research = ResearchSummaryDto {
        total_events: total_events_result.unwrap_or(0),
        events_24h: events_24h_result.unwrap_or(0),
        last_event_at: last_event_result
            .ok()
            .and_then(|list| list.first().map(|event| event.detected_at())),
        status: research_error.map_or(DashboardSectionStatus::Ok, |(status, _)| status),
        error_code: research_error.and_then(|(_, code)| {
            if code.is_empty() {
                None
            } else {
                Some(code.to_owned())
            }
        }),
    };

    // 4. News Summary
    let sources_result = state.news_sources.list().await;
    let all_news_query = tm_trading_storage::NewsItemQuery {
        limit: 1,
        ..Default::default()
    };
    let recent_news_query = tm_trading_storage::NewsItemQuery {
        since: Some(past_24h),
        limit: 1,
        ..Default::default()
    };
    let total_articles_result = state.news_items.count(&all_news_query).await;
    let articles_24h_result = state.news_items.count(&recent_news_query).await;
    let last_article_result = state.news_items.list(&all_news_query).await;
    for (label, failed) in [
        ("sources", sources_result.is_err()),
        ("count", total_articles_result.is_err()),
        ("24h count", articles_24h_result.is_err()),
        ("latest", last_article_result.is_err()),
    ] {
        if failed {
            tracing::warn!(label, "dashboard summary could not read news data");
        }
    }
    let (total_sources, active_sources) = match &sources_result {
        Ok(sources) => (
            sources.len(),
            sources.iter().filter(|s| s.enabled()).count(),
        ),
        Err(_) => (0, 0),
    };
    let news_counts_ok =
        total_articles_result.is_ok() && articles_24h_result.is_ok() && last_article_result.is_ok();
    let news_error = match (sources_result.is_ok(), news_counts_ok) {
        (false, false) => Some((DashboardSectionStatus::Error, "news_unavailable")),
        (true, false) | (false, true) => Some((DashboardSectionStatus::Partial, "news_partial")),
        (true, true)
            if total_articles_result
                .as_ref()
                .is_ok_and(|count| *count == 0)
                && total_sources == 0 =>
        {
            Some((DashboardSectionStatus::Empty, ""))
        }
        (true, true) => None,
    };
    let news = NewsSummaryDto {
        total_articles: total_articles_result.unwrap_or(0),
        articles_24h: articles_24h_result.unwrap_or(0),
        total_sources,
        active_sources,
        last_article_at: last_article_result
            .ok()
            .and_then(|list| list.first().map(|item| item.ingested_at())),
        status: news_error.map_or(DashboardSectionStatus::Ok, |(status, _)| status),
        error_code: news_error.and_then(|(_, code)| {
            if code.is_empty() {
                None
            } else {
                Some(code.to_owned())
            }
        }),
    };

    // 5. AI Summary
    let job_counts_result = state.ai_jobs.status_counts(owner).await;
    let briefing_count_result = state.ai_briefings.count(owner).await;
    let latest_briefing_result = state
        .ai_briefings
        .list(&tm_trading_storage::AiBriefingQuery {
            owner_scope: owner.to_owned(),
            limit: 1,
            ..Default::default()
        })
        .await;
    for (label, failed) in [
        ("job counts", job_counts_result.is_err()),
        ("briefing count", briefing_count_result.is_err()),
        ("latest briefing", latest_briefing_result.is_err()),
    ] {
        if failed {
            tracing::warn!(label, "dashboard summary could not read AI data");
        }
    }
    let job_counts_ok = job_counts_result.is_ok();
    let ai_queries_ok = briefing_count_result.is_ok() && latest_briefing_result.is_ok();
    let job_counts = job_counts_result.unwrap_or_default();
    let total_briefings = briefing_count_result.unwrap_or(0);
    let ai_error = match (job_counts_ok, ai_queries_ok) {
        (false, false) => Some((DashboardSectionStatus::Error, "ai_unavailable")),
        (true, false) | (false, true) => Some((DashboardSectionStatus::Partial, "ai_partial")),
        (true, true)
            if total_briefings == 0
                && job_counts.queued == 0
                && job_counts.claimed == 0
                && job_counts.succeeded == 0
                && job_counts.failed == 0
                && job_counts.expired == 0
                && job_counts.outcome_unknown == 0 =>
        {
            Some((DashboardSectionStatus::Empty, ""))
        }
        (true, true) => None,
    };
    let ai = AiSummaryDto {
        queued_jobs: job_counts.queued,
        running_jobs: job_counts.claimed,
        completed_jobs: job_counts.succeeded,
        failed_jobs: job_counts.failed,
        total_briefings,
        last_briefing_at: latest_briefing_result
            .ok()
            .and_then(|list| list.first().map(|briefing| briefing.generated_at())),
        status: ai_error.map_or(DashboardSectionStatus::Ok, |(status, _)| status),
        error_code: ai_error.and_then(|(_, code)| {
            if code.is_empty() {
                None
            } else {
                Some(code.to_owned())
            }
        }),
    };

    // 6. Notifications Summary
    let notifications = match state.notification_outbox.summary(Some(owner), now).await {
        Ok(summary) => {
            let empty = summary.queued == 0
                && summary.sent == 0
                && summary.accepted == 0
                && summary.failed == 0
                && summary.dead == 0;
            NotificationsSummaryDto {
                queued: summary.queued + summary.accepted,
                sent: summary.sent,
                failed: summary.failed,
                last_sent_at: summary.last_sent_at,
                telegram_configured: state.telegram_client.is_some()
                    || std::env::var("TM_TRADING_TELEGRAM_BOT_TOKEN")
                        .is_ok_and(|value| !value.trim().is_empty()),
                status: if empty {
                    DashboardSectionStatus::Empty
                } else {
                    DashboardSectionStatus::Ok
                },
                error_code: None,
            }
        }
        Err(error) => {
            tracing::warn!(%error, "dashboard summary could not read the notification outbox");
            NotificationsSummaryDto {
                queued: 0,
                sent: 0,
                failed: 0,
                last_sent_at: None,
                telegram_configured: state.telegram_client.is_some()
                    || std::env::var("TM_TRADING_TELEGRAM_BOT_TOKEN")
                        .is_ok_and(|value| !value.trim().is_empty()),
                status: DashboardSectionStatus::Error,
                error_code: Some("notifications_unavailable".to_owned()),
            }
        }
    };

    Ok(Json(DashboardSummaryDto {
        generated_at: now,
        services,
        market,
        research,
        news,
        ai,
        notifications,
    }))
}

/// Exports system configuration snapshot into a signed/checksummed backup archive.
pub async fn export_backup(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<BackupArchiveDto>, ApiError> {
    auth.require_capability(CAPABILITY_SERVICE_READ)?;

    let watchlists_domain = state
        .watchlists
        .list(auth.subject())
        .await
        .map_err(ApiError::from)?;
    let watchlists: Vec<WatchlistDto> = watchlists_domain
        .into_iter()
        .map(WatchlistDto::from)
        .collect();

    let profiles_domain = state
        .ai_provider_profiles
        .list()
        .await
        .map_err(ApiError::from)?;
    let ai_provider_profiles = profiles_domain.iter().map(provider_to_dto).collect();

    let routes_domain = state.ai_task_routes.list().await.map_err(ApiError::from)?;
    let ai_task_routes = routes_domain.iter().map(route_to_dto).collect();

    let models_domain = state.ai_models.list().await.map_err(ApiError::from)?;
    let ai_models = models_domain.iter().map(model_to_dto).collect();

    let payload = BackupPayloadDto {
        watchlists,
        ai_provider_profiles,
        ai_models,
        ai_task_routes,
    };

    let archive = BackupArchiveDto::new(
        ApiVersionInfo::current(),
        state.storage_kind.clone(),
        payload,
    )
    .map_err(|e| ApiError::Internal(format!("failed to compute backup checksum: {e}")))?;

    Ok(Json(archive))
}

/// Validates the integrity and checksum of a backup archive without applying changes.
pub async fn verify_backup(
    State(_state): State<AppState>,
    auth: AuthContext,
    Json(archive): Json<BackupArchiveDto>,
) -> Result<Json<RestoreBackupResultDto>, ApiError> {
    auth.require_capability(CAPABILITY_SERVICE_READ)?;

    let checksum_verified = archive.verify_integrity();
    let message = if checksum_verified {
        format!(
            "Integrity verified. Backup contains {} watchlists, {} AI profiles, {} AI models, {} AI routes.",
            archive.payload.watchlists.len(),
            archive.payload.ai_provider_profiles.len(),
            archive.payload.ai_models.len(),
            archive.payload.ai_task_routes.len()
        )
    } else {
        "Backup integrity verification failed: SHA-256 checksum mismatch.".to_owned()
    };

    Ok(Json(RestoreBackupResultDto {
        restored_at: Utc::now(),
        checksum_verified,
        watchlists_restored: archive.payload.watchlists.len(),
        ai_provider_profiles_restored: archive.payload.ai_provider_profiles.len(),
        ai_models_restored: archive.payload.ai_models.len(),
        ai_task_routes_restored: archive.payload.ai_task_routes.len(),
        message,
    }))
}

/// Restores configurations from a verified backup archive.
pub async fn restore_backup(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(request): Json<RestoreBackupRequestDto>,
) -> Result<Json<RestoreBackupResultDto>, ApiError> {
    auth.require_capability(CAPABILITY_SERVICE_CONTROL)?;

    if !request.archive.verify_integrity() {
        return Err(ApiError::BadRequest(
            "Backup archive failed integrity check: SHA-256 checksum mismatch".to_owned(),
        ));
    }

    let mut watchlists_restored = 0;
    let existing_watchlists = state
        .watchlists
        .list(auth.subject())
        .await
        .map_err(ApiError::from)?;

    for wl in request.archive.payload.watchlists {
        if let Some(existing) = existing_watchlists
            .iter()
            .find(|e| e.name() == wl.name || e.id() == wl.id)
        {
            if request.overwrite_existing {
                state
                    .watchlists
                    .replace_symbols(auth.subject(), existing.id(), &wl.symbols, Utc::now())
                    .await
                    .map_err(ApiError::from)?;
                watchlists_restored += 1;
            }
        } else {
            state
                .watchlists
                .create(auth.subject(), &wl.name, &wl.symbols, Utc::now())
                .await
                .map_err(ApiError::from)?;
            watchlists_restored += 1;
        }
    }

    // 1. Restore AI Provider Profiles first so model references resolve
    let mut profiles_restored = 0;
    for p in request.archive.payload.ai_provider_profiles {
        if let Some(kind) = AiProviderKind::parse(&p.kind)
            && let Ok(profile) = AiProviderProfile::new(NewAiProviderProfile {
                id: p.id,
                kind,
                display_name: p.display_name,
                base_url: p.base_url,
                default_model: p.default_model,
                timeout_ms: p.timeout_ms,
                api_key_env: p.api_key_env,
                created_at: Utc::now(),
            })
        {
            state
                .ai_provider_profiles
                .upsert(&profile)
                .await
                .map_err(ApiError::from)?;
            profiles_restored += 1;
        }
    }

    // 2. Restore AI Models second
    let mut models_restored = 0;
    for m in request.archive.payload.ai_models {
        if let Ok(model) = AiModel::new(NewAiModel {
            id: m.id,
            provider_id: m.provider_id,
            model_id: m.model_id,
            display_name: m.display_name,
            context_window: m.context_window,
            max_output_tokens: m.max_output_tokens,
            supports_streaming: m.supports_streaming,
            supports_json_mode: m.supports_json_mode,
            supports_tools: m.supports_tools,
            supports_vision: m.supports_vision,
            created_at: Utc::now(),
        }) {
            state
                .ai_models
                .upsert(&model)
                .await
                .map_err(ApiError::from)?;
            models_restored += 1;
        }
    }

    // 3. Restore AI Task Routes
    let mut routes_restored = 0;
    for r in request.archive.payload.ai_task_routes {
        if let Some(task) = AiTaskKind::parse(&r.task)
            && let Ok(route) = AiTaskRoute::new(NewAiTaskRoute {
                task,
                primary: r.primary,
                fallbacks: r.fallbacks,
                timeout_ms: r.timeout_ms,
                max_attempts: r.max_attempts,
                concurrency: r.concurrency,
                max_output_tokens: r.max_output_tokens,
                created_at: Utc::now(),
            })
        {
            state
                .ai_task_routes
                .upsert(&route)
                .await
                .map_err(ApiError::from)?;
            routes_restored += 1;
        }
    }

    let message = format!(
        "Restore completed successfully: {watchlists_restored} watchlists, {profiles_restored} AI profiles, {models_restored} AI models, and {routes_restored} AI task routes restored."
    );

    Ok(Json(RestoreBackupResultDto {
        restored_at: Utc::now(),
        checksum_verified: true,
        watchlists_restored,
        ai_provider_profiles_restored: profiles_restored,
        ai_models_restored: models_restored,
        ai_task_routes_restored: routes_restored,
        message,
    }))
}

async fn collect_diagnostics(state: &AppState) -> Result<SystemDiagnosticsDto, ApiError> {
    let now = Utc::now();
    let uptime_seconds = (now - state.start_time).num_seconds().max(0) as u64;

    let snapshots = state.services.list().await.map_err(ApiError::from)?;
    let workers = snapshots
        .into_iter()
        .map(|s| WorkerDiagnosticsDto {
            service_instance_id: s.service_instance_id,
            observed_state: s.observed_state.as_str().to_owned(),
            readiness: s.readiness.as_str().to_owned(),
            process_alive: s.process_alive.unwrap_or(false),
            restart_count: s.restart_count,
            last_heartbeat_at: s.last_heartbeat_at,
        })
        .collect();

    let outbox_summary = state
        .notification_outbox
        .summary(None, now)
        .await
        .map_err(ApiError::from)?;

    Ok(SystemDiagnosticsDto {
        generated_at: now,
        version: ApiVersionInfo::current(),
        os: std::env::consts::OS.to_owned(),
        arch: std::env::consts::ARCH.to_owned(),
        uptime_seconds,
        storage: StorageDiagnosticsDto {
            storage_kind: state.storage_kind.clone(),
            connected: true,
            database_name: state.database_name.clone(),
        },
        workers,
        notifications: NotificationDiagnosticsDto {
            telegram_configured: state.telegram_client.is_some(),
            outbox_queued: outbox_summary.queued,
            outbox_dead: outbox_summary.dead,
        },
    })
}
