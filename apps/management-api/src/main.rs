use std::process::ExitCode;
use std::sync::Arc;

use tm_trading_config::{
    AppConfig, CONFIGURATION_EXIT_CODE, CombinedSource, ConfigError, ConfigSource,
};
use tm_trading_management_api::{AppState, AuthConfig, Repositories, router};
use tm_trading_storage::{
    MongoAiBriefingRepository, MongoAiJobRepository, MongoAiModelRepository,
    MongoAiProviderProfileRepository, MongoAiTaskRouteRepository, MongoCandleRepository,
    MongoConnection, MongoNewsClusterRepository, MongoNewsItemRepository,
    MongoNewsSourceRepository, MongoNotificationLogRepository, MongoNotificationOutboxRepository,
    MongoOperationRepository, MongoProviderInstanceRepository, MongoResearchEventRepository,
    MongoServiceSnapshotRepository, MongoWatchlistRepository,
};
use tokio::net::TcpListener;

const DEFAULT_USER_SUBJECT: &str = "local-operator";
const DEFAULT_AGENT_ID: &str = "local-agent";

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("[management-api] {error}");
            if error.downcast_ref::<ConfigError>().is_some() {
                return ExitCode::from(u8::try_from(CONFIGURATION_EXIT_CODE).unwrap_or(78));
            }
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let source = CombinedSource::load()?;
    let app_config = AppConfig::from_source(&source)?;

    tm_trading_observability::init(app_config.log_format)?;

    let bind = app_config.api.bind;
    if !bind.ip().is_loopback() {
        return Err("TM_TRADING_API_BIND must be a loopback address in local mode".into());
    }

    let auth = AuthConfig {
        user_token: required_env(&source, "TM_TRADING_LOCAL_API_TOKEN")?,
        agent_token: required_env(&source, "TM_TRADING_AGENT_TOKEN")?,
        user_subject: source
            .get("TM_TRADING_LOCAL_API_SUBJECT")
            .unwrap_or_else(|| DEFAULT_USER_SUBJECT.to_owned()),
        agent_id: source
            .get("TM_TRADING_AGENT_ID")
            .unwrap_or_else(|| DEFAULT_AGENT_ID.to_owned()),
    };

    let (repositories, storage_kind, database_name) = stores(&source, app_config.database).await?;
    let mut state = AppState::with_repositories(auth, repositories);
    state.storage_kind = storage_kind;
    state.database_name = database_name;
    if let Some(token_str) = source.get("TM_TRADING_TELEGRAM_BOT_TOKEN")
        && let Ok(token) = tm_trading_telegram_client::TelegramBotToken::new(token_str)
    {
        let base_url = source.get("TM_TRADING_TELEGRAM_BASE_URL");
        if let Ok(client) =
            tm_trading_telegram_client::TelegramClient::new(token, base_url.as_deref(), None)
        {
            state.telegram_client = Some(client);
        }
    }
    state.default_telegram_chat_id = source.get("TM_TRADING_TELEGRAM_CHAT_ID");
    let shutdown_notify = Arc::clone(&state.shutdown_notify);
    let app = router(state);
    let listener = TcpListener::bind(bind).await?;
    tracing::info!(address = %bind, "management api listening");
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal(shutdown_notify))
        .await?;
    Ok(())
}

/// Builds the operation and service-snapshot stores selected by `TM_TRADING_STORE`.
///
/// Local development defaults to the in-memory stores so a developer does not need a
/// database. Production fails closed instead of losing durable operations on restart.
async fn stores(
    source: &CombinedSource,
    db_config: tm_trading_config::DatabaseConfig,
) -> Result<(Repositories, String, Option<String>), Box<dyn std::error::Error>> {
    let store = source
        .get("TM_TRADING_STORE")
        .unwrap_or_else(|| "memory".to_owned());
    let environment = source
        .get("TM_ENVIRONMENT")
        .unwrap_or_else(|| "development".to_owned());
    let is_remote_or_prod = environment == "production" || environment == "staging";

    if is_remote_or_prod && store != "mongodb" {
        return Err(format!(
            "TM_TRADING_STORE must be explicitly 'mongodb' when TM_ENVIRONMENT='{environment}'. In-memory storage is forbidden in non-development environments to prevent silent data loss."
        ).into());
    }

    match store.as_str() {
        "memory" => {
            tracing::info!(
                "Storage initialized using ephemeral in-memory repositories (development only)."
            );
            Ok((Repositories::in_memory(), "memory".to_owned(), None))
        }
        "mongodb" => {
            let connection = MongoConnection::connect(db_config.uri(), &db_config.name).await?;
            let db_name = connection.database().name().to_owned();
            tracing::info!(database = %db_name, "Storage initialized using durable MongoDB repositories.");
            Ok((
                Repositories {
                    operations: Arc::new(
                        MongoOperationRepository::new(connection.database()).await?,
                    ),
                    services: Arc::new(
                        MongoServiceSnapshotRepository::new(connection.database()).await?,
                    ),
                    watchlists: Arc::new(
                        MongoWatchlistRepository::new(connection.database()).await?,
                    ),
                    providers: Arc::new(
                        MongoProviderInstanceRepository::new(connection.database()).await?,
                    ),
                    ai_provider_profiles: Arc::new(
                        MongoAiProviderProfileRepository::new(connection.database()).await?,
                    ),
                    ai_models: Arc::new(MongoAiModelRepository::new(connection.database()).await?),
                    ai_task_routes: Arc::new(
                        MongoAiTaskRouteRepository::new(connection.database()).await?,
                    ),
                    ai_briefings: Arc::new(
                        MongoAiBriefingRepository::new(connection.database()).await?,
                    ),
                    ai_jobs: Arc::new(MongoAiJobRepository::new(connection.database()).await?),
                    candles: Arc::new(MongoCandleRepository::new(connection.database()).await?),
                    research_events: Arc::new(
                        MongoResearchEventRepository::new(connection.database()).await?,
                    ),
                    news_sources: Arc::new(
                        MongoNewsSourceRepository::new(connection.database()).await?,
                    ),
                    news_items: Arc::new(
                        MongoNewsItemRepository::new(connection.database()).await?,
                    ),
                    news_clusters: Arc::new(
                        MongoNewsClusterRepository::new(connection.database()).await?,
                    ),
                    notification_outbox: Arc::new(
                        MongoNotificationOutboxRepository::new(connection.database()).await?,
                    ),
                    notification_logs: Arc::new(
                        MongoNotificationLogRepository::new(connection.database()).await?,
                    ),
                },
                "mongodb".to_owned(),
                Some(db_name),
            ))
        }
        other => {
            Err(format!("TM_TRADING_STORE must be 'mongodb' or 'memory', got '{other}'").into())
        }
    }
}

fn required_env(source: &CombinedSource, name: &str) -> Result<String, Box<dyn std::error::Error>> {
    let value = source
        .get(name)
        .ok_or_else(|| format!("{name} must be set"))?;
    if value.trim().is_empty() {
        return Err(format!("{name} must not be empty").into());
    }
    Ok(value)
}

async fn shutdown_signal(shutdown_notify: Arc<tokio::sync::Notify>) {
    let ctrl_c = async {
        tokio::signal::ctrl_c()
            .await
            .expect("failed to install Ctrl+C handler");
    };
    let control = shutdown_notify.notified();

    #[cfg(unix)]
    {
        let terminate = async {
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
                .expect("failed to install SIGTERM handler")
                .recv()
                .await;
        };
        tokio::select! {
            () = ctrl_c => {},
            () = terminate => {},
            () = control => {},
        }
    }

    #[cfg(not(unix))]
    {
        tokio::select! {
            () = ctrl_c => {},
            () = control => {},
        }
    }
}
