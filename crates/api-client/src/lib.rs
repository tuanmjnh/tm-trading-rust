use std::time::Duration;

use reqwest::Client;
use thiserror::Error;
use tm_trading_contracts::{
    AiBriefingDto, AiBriefingListDto, AiBriefingQueryDto, AiJobDto, AiJobListDto, AiJobQueryDto,
    AiModelDto, AiModelListDto, AiProviderProfileDto, AiProviderProfileListDto, AiTaskRouteDto,
    AiTaskRouteListDto, BackupArchiveDto, CreateOperationRequest, CreateProviderInstanceRequest,
    CreateWatchlistRequest, DashboardSummaryDto, HealthResponse, MarketCandlesDto,
    MarketFundingDto, MarketIntelligenceDto, MarketLiquidationDto, MarketOverviewDto,
    MarketPulseDto, NewAiJobDto, NewAiModelDto, NewAiProviderProfileDto, NewAiTaskRouteDto,
    NewsClusterListDto, NewsClusterQueryDto, NewsItemDto, NewsListDto, NewsQueryDto,
    NewsSourceListDto, NotificationLogListDto, NotificationLogQueryDto, NotificationOutboxListDto,
    NotificationOutboxQueryDto, NotificationOutboxSummaryDto, NotificationSummaryQueryDto,
    OperationActionDto, OperationResponse, ProviderDefinitionDto, ProviderInstanceDto,
    ReplaceWatchlistSymbolsRequest, ResearchEventDto, ResearchEventListDto, ResearchEventQueryDto,
    RestoreBackupRequestDto, RestoreBackupResultDto, SendTestNotificationRequest,
    SendTestNotificationResponse, ServiceSnapshot, SupportBundleDto, SystemDiagnosticsDto,
    UpdateProviderInstanceRequest, WatchlistDto,
};

/// Typed client for the versioned Management API contract.
#[derive(Debug, Clone)]
pub struct ManagementApiClient {
    http: Client,
    base_url: String,
    token: String,
}

#[derive(Debug, Error)]
pub enum ApiClientError {
    #[error("failed to build the HTTP client: {0}")]
    Build(String),
    #[error("request to {path} failed: {message}")]
    Request { path: String, message: String },
    #[error("request to {path} returned {status}: {message}")]
    Status {
        path: String,
        status: u16,
        message: String,
    },
    #[error("response from {path} is not valid: {message}")]
    Decode { path: String, message: String },
}

impl ManagementApiClient {
    /// Builds a client for the given base URL and bearer credential.
    pub fn new(base_url: &str, token: &str) -> Result<Self, ApiClientError> {
        let http = Client::builder()
            .timeout(Duration::from_secs(15))
            .build()
            .map_err(|error| ApiClientError::Build(error.to_string()))?;
        Ok(Self {
            http,
            base_url: base_url.trim_end_matches('/').to_owned(),
            token: token.to_owned(),
        })
    }

    pub async fn health(&self) -> Result<HealthResponse, ApiClientError> {
        let path = "/api/v1/health";
        let response = self
            .http
            .get(format!("{}{path}", self.base_url))
            .bearer_auth(&self.token)
            .send()
            .await
            .map_err(|error| ApiClientError::Request {
                path: path.to_owned(),
                message: error.to_string(),
            })?;
        Self::decode(response, path).await
    }

    pub async fn dashboard_summary(&self) -> Result<DashboardSummaryDto, ApiClientError> {
        let path = "/api/v1/dashboard/summary";
        let response = self
            .http
            .get(format!("{}{path}", self.base_url))
            .bearer_auth(&self.token)
            .send()
            .await
            .map_err(|error| ApiClientError::Request {
                path: path.to_owned(),
                message: error.to_string(),
            })?;
        Self::decode(response, path).await
    }

    pub async fn system_diagnostics(&self) -> Result<SystemDiagnosticsDto, ApiClientError> {
        let path = "/api/v1/system/diagnostics";
        let response = self
            .http
            .get(format!("{}{path}", self.base_url))
            .bearer_auth(&self.token)
            .send()
            .await
            .map_err(|error| ApiClientError::Request {
                path: path.to_owned(),
                message: error.to_string(),
            })?;
        Self::decode(response, path).await
    }

    pub async fn create_support_bundle(&self) -> Result<SupportBundleDto, ApiClientError> {
        let path = "/api/v1/system/support-bundle";
        let response = self
            .http
            .post(format!("{}{path}", self.base_url))
            .bearer_auth(&self.token)
            .send()
            .await
            .map_err(|error| ApiClientError::Request {
                path: path.to_owned(),
                message: error.to_string(),
            })?;
        Self::decode(response, path).await
    }

    pub async fn export_backup(&self) -> Result<BackupArchiveDto, ApiClientError> {
        let path = "/api/v1/system/backup/export";
        let response = self
            .http
            .post(format!("{}{path}", self.base_url))
            .bearer_auth(&self.token)
            .send()
            .await
            .map_err(|error| ApiClientError::Request {
                path: path.to_owned(),
                message: error.to_string(),
            })?;
        Self::decode(response, path).await
    }

    pub async fn verify_backup(
        &self,
        archive: &BackupArchiveDto,
    ) -> Result<RestoreBackupResultDto, ApiClientError> {
        let path = "/api/v1/system/backup/verify";
        let response = self
            .http
            .post(format!("{}{path}", self.base_url))
            .bearer_auth(&self.token)
            .json(archive)
            .send()
            .await
            .map_err(|error| ApiClientError::Request {
                path: path.to_owned(),
                message: error.to_string(),
            })?;
        Self::decode(response, path).await
    }

    pub async fn restore_backup(
        &self,
        request: &RestoreBackupRequestDto,
    ) -> Result<RestoreBackupResultDto, ApiClientError> {
        let path = "/api/v1/system/backup/restore";
        let response = self
            .http
            .post(format!("{}{path}", self.base_url))
            .bearer_auth(&self.token)
            .json(request)
            .send()
            .await
            .map_err(|error| ApiClientError::Request {
                path: path.to_owned(),
                message: error.to_string(),
            })?;
        Self::decode(response, path).await
    }

    pub async fn list_services(&self) -> Result<Vec<ServiceSnapshot>, ApiClientError> {
        let path = "/api/v1/services";
        let response = self
            .http
            .get(format!("{}{path}", self.base_url))
            .bearer_auth(&self.token)
            .send()
            .await
            .map_err(|error| ApiClientError::Request {
                path: path.to_owned(),
                message: error.to_string(),
            })?;
        Self::decode(response, path).await
    }

    /// Creates a durable operation for a service instance.
    pub async fn create_operation(
        &self,
        service_instance_id: &str,
        action: OperationActionDto,
        idempotency_key: &str,
    ) -> Result<OperationResponse, ApiClientError> {
        let path = format!("/api/v1/services/{service_instance_id}/operations");
        let body = CreateOperationRequest {
            service_instance_id: service_instance_id.to_owned(),
            action,
        };
        let response = self
            .http
            .post(format!("{}{path}", self.base_url))
            .bearer_auth(&self.token)
            .header("Idempotency-Key", idempotency_key)
            .json(&body)
            .send()
            .await
            .map_err(|error| ApiClientError::Request {
                path: path.clone(),
                message: error.to_string(),
            })?;
        Self::decode(response, &path).await
    }

    pub async fn get_operation(
        &self,
        operation_id: &str,
    ) -> Result<OperationResponse, ApiClientError> {
        let path = format!("/api/v1/operations/{operation_id}");
        let response = self
            .http
            .get(format!("{}{path}", self.base_url))
            .bearer_auth(&self.token)
            .send()
            .await
            .map_err(|error| ApiClientError::Request {
                path: path.clone(),
                message: error.to_string(),
            })?;
        Self::decode(response, &path).await
    }

    pub async fn list_watchlists(&self) -> Result<Vec<WatchlistDto>, ApiClientError> {
        let path = "/api/v1/watchlists";
        let response = self
            .http
            .get(format!("{}{path}", self.base_url))
            .bearer_auth(&self.token)
            .send()
            .await
            .map_err(|error| ApiClientError::Request {
                path: path.to_owned(),
                message: error.to_string(),
            })?;
        Self::decode(response, path).await
    }

    pub async fn create_watchlist(
        &self,
        name: &str,
        symbols: &[String],
    ) -> Result<WatchlistDto, ApiClientError> {
        let path = "/api/v1/watchlists";
        let body = CreateWatchlistRequest {
            name: name.to_owned(),
            symbols: symbols.to_vec(),
        };
        let response = self
            .http
            .post(format!("{}{path}", self.base_url))
            .bearer_auth(&self.token)
            .json(&body)
            .send()
            .await
            .map_err(|error| ApiClientError::Request {
                path: path.to_owned(),
                message: error.to_string(),
            })?;
        Self::decode(response, path).await
    }

    pub async fn replace_watchlist_symbols(
        &self,
        watchlist_id: &str,
        symbols: &[String],
    ) -> Result<WatchlistDto, ApiClientError> {
        let path = format!("/api/v1/watchlists/{watchlist_id}/symbols");
        let body = ReplaceWatchlistSymbolsRequest {
            symbols: symbols.to_vec(),
        };
        let response = self
            .http
            .put(format!("{}{path}", self.base_url))
            .bearer_auth(&self.token)
            .json(&body)
            .send()
            .await
            .map_err(|error| ApiClientError::Request {
                path: path.clone(),
                message: error.to_string(),
            })?;
        Self::decode(response, &path).await
    }

    pub async fn delete_watchlist(&self, watchlist_id: &str) -> Result<(), ApiClientError> {
        let path = format!("/api/v1/watchlists/{watchlist_id}");
        let response = self
            .http
            .delete(format!("{}{path}", self.base_url))
            .bearer_auth(&self.token)
            .send()
            .await
            .map_err(|error| ApiClientError::Request {
                path: path.clone(),
                message: error.to_string(),
            })?;
        let status = response.status();
        if status.is_success() {
            Ok(())
        } else {
            Err(ApiClientError::Status {
                path,
                status: status.as_u16(),
                message: response.text().await.unwrap_or_default(),
            })
        }
    }

    pub async fn list_provider_catalog(
        &self,
    ) -> Result<Vec<ProviderDefinitionDto>, ApiClientError> {
        let path = "/api/v1/providers/catalog";
        let response = self
            .http
            .get(format!("{}{path}", self.base_url))
            .bearer_auth(&self.token)
            .send()
            .await
            .map_err(|error| ApiClientError::Request {
                path: path.to_owned(),
                message: error.to_string(),
            })?;
        Self::decode(response, path).await
    }

    pub async fn list_providers(&self) -> Result<Vec<ProviderInstanceDto>, ApiClientError> {
        let path = "/api/v1/providers";
        let response = self
            .http
            .get(format!("{}{path}", self.base_url))
            .bearer_auth(&self.token)
            .send()
            .await
            .map_err(|error| ApiClientError::Request {
                path: path.to_owned(),
                message: error.to_string(),
            })?;
        Self::decode(response, path).await
    }

    pub async fn create_provider(
        &self,
        provider_definition_id: &str,
        display_name: &str,
        base_url: Option<&str>,
        timeout_ms: Option<u64>,
    ) -> Result<ProviderInstanceDto, ApiClientError> {
        let path = "/api/v1/providers";
        let body = CreateProviderInstanceRequest {
            provider_definition_id: provider_definition_id.to_owned(),
            display_name: display_name.to_owned(),
            base_url: base_url.map(str::to_owned),
            timeout_ms,
        };
        let response = self
            .http
            .post(format!("{}{path}", self.base_url))
            .bearer_auth(&self.token)
            .json(&body)
            .send()
            .await
            .map_err(|error| ApiClientError::Request {
                path: path.to_owned(),
                message: error.to_string(),
            })?;
        Self::decode(response, path).await
    }

    pub async fn update_provider(
        &self,
        provider_instance_id: &str,
        request: UpdateProviderInstanceRequest,
    ) -> Result<ProviderInstanceDto, ApiClientError> {
        let path = format!("/api/v1/providers/{provider_instance_id}");
        let response = self
            .http
            .patch(format!("{}{path}", self.base_url))
            .bearer_auth(&self.token)
            .json(&request)
            .send()
            .await
            .map_err(|error| ApiClientError::Request {
                path: path.clone(),
                message: error.to_string(),
            })?;
        Self::decode(response, &path).await
    }

    pub async fn delete_provider(&self, provider_instance_id: &str) -> Result<(), ApiClientError> {
        let path = format!("/api/v1/providers/{provider_instance_id}");
        let response = self
            .http
            .delete(format!("{}{path}", self.base_url))
            .bearer_auth(&self.token)
            .send()
            .await
            .map_err(|error| ApiClientError::Request {
                path: path.clone(),
                message: error.to_string(),
            })?;
        let status = response.status();
        if status.is_success() {
            Ok(())
        } else {
            Err(ApiClientError::Status {
                path,
                status: status.as_u16(),
                message: response.text().await.unwrap_or_default(),
            })
        }
    }

    pub async fn test_provider(
        &self,
        provider_instance_id: &str,
    ) -> Result<ProviderInstanceDto, ApiClientError> {
        let path = format!("/api/v1/providers/{provider_instance_id}/test");
        let response = self
            .http
            .post(format!("{}{path}", self.base_url))
            .bearer_auth(&self.token)
            .send()
            .await
            .map_err(|error| ApiClientError::Request {
                path: path.clone(),
                message: error.to_string(),
            })?;
        Self::decode(response, &path).await
    }

    pub async fn market_overview(
        &self,
        symbols: &[String],
        timeframe: &str,
        bars: usize,
    ) -> Result<MarketOverviewDto, ApiClientError> {
        self.get_market("/api/v1/market/overview", symbols, timeframe, bars)
            .await
    }

    pub async fn market_pulse(
        &self,
        symbols: &[String],
        timeframe: &str,
        bars: usize,
    ) -> Result<MarketPulseDto, ApiClientError> {
        self.get_market("/api/v1/market/pulse", symbols, timeframe, bars)
            .await
    }

    /// Closed candles for one symbol, oldest first, for the chart on the Market screen.
    pub async fn market_candles(
        &self,
        symbol: &str,
        timeframe: &str,
        limit: usize,
    ) -> Result<MarketCandlesDto, ApiClientError> {
        self.market_candles_before(symbol, timeframe, limit, None)
            .await
    }

    /// Closed candles strictly older than `before_ms` (Unix epoch ms) when provided.
    pub async fn market_candles_before(
        &self,
        symbol: &str,
        timeframe: &str,
        limit: usize,
        before_ms: Option<i64>,
    ) -> Result<MarketCandlesDto, ApiClientError> {
        let path = "/api/v1/market/candles";
        let mut params = vec![
            ("symbol", symbol.to_owned()),
            ("timeframe", timeframe.to_owned()),
            ("limit", limit.to_string()),
        ];
        if let Some(before) = before_ms {
            params.push(("before", before.to_string()));
        }
        let response = self
            .http
            .get(format!("{}{path}", self.base_url))
            .bearer_auth(&self.token)
            .query(&params)
            .send()
            .await
            .map_err(|error| ApiClientError::Request {
                path: path.to_owned(),
                message: error.to_string(),
            })?;
        Self::decode(response, path).await
    }

    pub async fn market_funding(&self) -> Result<MarketFundingDto, ApiClientError> {
        let path = "/api/v1/market/funding";
        let response = self
            .http
            .get(format!("{}{path}", self.base_url))
            .bearer_auth(&self.token)
            .send()
            .await
            .map_err(|error| ApiClientError::Request {
                path: path.to_owned(),
                message: error.to_string(),
            })?;
        Self::decode(response, path).await
    }

    pub async fn market_liquidation(
        &self,
        symbol: &str,
    ) -> Result<MarketLiquidationDto, ApiClientError> {
        let path = "/api/v1/market/liquidation";
        let response = self
            .http
            .get(format!("{}{path}", self.base_url))
            .bearer_auth(&self.token)
            .query(&[("symbol", symbol)])
            .send()
            .await
            .map_err(|error| ApiClientError::Request {
                path: path.to_owned(),
                message: error.to_string(),
            })?;
        Self::decode(response, path).await
    }

    pub async fn market_intelligence(&self) -> Result<MarketIntelligenceDto, ApiClientError> {
        let path = "/api/v1/market/intelligence";
        let response = self
            .http
            .get(format!("{}{path}", self.base_url))
            .bearer_auth(&self.token)
            .send()
            .await
            .map_err(|error| ApiClientError::Request {
                path: path.to_owned(),
                message: error.to_string(),
            })?;
        Self::decode(response, path).await
    }

    pub async fn list_research_events(
        &self,
        query: &ResearchEventQueryDto,
    ) -> Result<ResearchEventListDto, ApiClientError> {
        let path = "/api/v1/research/events";
        let response = self
            .http
            .get(format!("{}{path}", self.base_url))
            .bearer_auth(&self.token)
            .query(query)
            .send()
            .await
            .map_err(|error| ApiClientError::Request {
                path: path.to_owned(),
                message: error.to_string(),
            })?;
        Self::decode(response, path).await
    }

    pub async fn get_research_event(
        &self,
        event_id: &str,
    ) -> Result<ResearchEventDto, ApiClientError> {
        let path = format!("/api/v1/research/events/{event_id}");
        let response = self
            .http
            .get(format!("{}{path}", self.base_url))
            .bearer_auth(&self.token)
            .send()
            .await
            .map_err(|error| ApiClientError::Request {
                path: path.clone(),
                message: error.to_string(),
            })?;
        Self::decode(response, &path).await
    }

    pub async fn list_news(&self, query: &NewsQueryDto) -> Result<NewsListDto, ApiClientError> {
        let path = "/api/v1/news";
        let response = self
            .http
            .get(format!("{}{path}", self.base_url))
            .bearer_auth(&self.token)
            .query(query)
            .send()
            .await
            .map_err(|error| ApiClientError::Request {
                path: path.to_owned(),
                message: error.to_string(),
            })?;
        Self::decode(response, path).await
    }

    pub async fn get_news_item(&self, news_id: &str) -> Result<NewsItemDto, ApiClientError> {
        let path = format!("/api/v1/news/{news_id}");
        let response = self
            .http
            .get(format!("{}{path}", self.base_url))
            .bearer_auth(&self.token)
            .send()
            .await
            .map_err(|error| ApiClientError::Request {
                path: path.clone(),
                message: error.to_string(),
            })?;
        Self::decode(response, &path).await
    }

    pub async fn list_news_sources(&self) -> Result<NewsSourceListDto, ApiClientError> {
        let path = "/api/v1/news/sources";
        let response = self
            .http
            .get(format!("{}{path}", self.base_url))
            .bearer_auth(&self.token)
            .send()
            .await
            .map_err(|error| ApiClientError::Request {
                path: path.to_owned(),
                message: error.to_string(),
            })?;
        Self::decode(response, path).await
    }

    pub async fn list_news_clusters(
        &self,
        query: &NewsClusterQueryDto,
    ) -> Result<NewsClusterListDto, ApiClientError> {
        let path = "/api/v1/news/clusters";
        let response = self
            .http
            .get(format!("{}{path}", self.base_url))
            .bearer_auth(&self.token)
            .query(query)
            .send()
            .await
            .map_err(|error| ApiClientError::Request {
                path: path.to_owned(),
                message: error.to_string(),
            })?;
        Self::decode(response, path).await
    }

    pub async fn list_ai_provider_profiles(
        &self,
    ) -> Result<AiProviderProfileListDto, ApiClientError> {
        let path = "/api/v1/ai-providers";
        let response = self
            .http
            .get(format!("{}{}", self.base_url, path))
            .bearer_auth(&self.token)
            .send()
            .await
            .map_err(|error| ApiClientError::Request {
                path: path.to_owned(),
                message: error.to_string(),
            })?;
        Self::decode(response, path).await
    }

    pub async fn test_ai_provider_profile(
        &self,
        id: &str,
    ) -> Result<AiProviderProfileDto, ApiClientError> {
        let path = format!("/api/v1/ai-providers/{}/test", id);
        let response = self
            .http
            .post(format!("{}{}", self.base_url, path))
            .bearer_auth(&self.token)
            .send()
            .await
            .map_err(|error| ApiClientError::Request {
                path: path.clone(),
                message: error.to_string(),
            })?;
        Self::decode(response, &path).await
    }

    pub async fn create_ai_provider_profile(
        &self,
        request: &NewAiProviderProfileDto,
    ) -> Result<AiProviderProfileDto, ApiClientError> {
        let path = "/api/v1/ai-providers";
        let response = self
            .http
            .post(format!("{}{}", self.base_url, path))
            .bearer_auth(&self.token)
            .json(request)
            .send()
            .await
            .map_err(|error| ApiClientError::Request {
                path: path.to_owned(),
                message: error.to_string(),
            })?;
        Self::decode(response, path).await
    }

    pub async fn delete_ai_provider_profile(&self, id: &str) -> Result<(), ApiClientError> {
        let path = format!("/api/v1/ai-providers/{id}");
        let response = self
            .http
            .delete(format!("{}{path}", self.base_url))
            .bearer_auth(&self.token)
            .send()
            .await
            .map_err(|error| ApiClientError::Request {
                path: path.clone(),
                message: error.to_string(),
            })?;
        let status = response.status();
        if status.is_success() {
            Ok(())
        } else {
            Err(ApiClientError::Status {
                path,
                status: status.as_u16(),
                message: response.text().await.unwrap_or_default(),
            })
        }
    }

    pub async fn list_ai_models(&self) -> Result<AiModelListDto, ApiClientError> {
        let path = "/api/v1/ai-models";
        let response = self
            .http
            .get(format!("{}{}", self.base_url, path))
            .bearer_auth(&self.token)
            .send()
            .await
            .map_err(|error| ApiClientError::Request {
                path: path.to_owned(),
                message: error.to_string(),
            })?;
        Self::decode(response, path).await
    }

    pub async fn test_ai_model(&self, id: &str) -> Result<AiModelDto, ApiClientError> {
        let path = format!("/api/v1/ai-models/{}/test", id);
        let response = self
            .http
            .post(format!("{}{}", self.base_url, path))
            .bearer_auth(&self.token)
            .send()
            .await
            .map_err(|error| ApiClientError::Request {
                path: path.clone(),
                message: error.to_string(),
            })?;
        Self::decode(response, &path).await
    }

    pub async fn create_ai_model(
        &self,
        provider_id: &str,
        request: &NewAiModelDto,
    ) -> Result<AiModelDto, ApiClientError> {
        let path = format!("/api/v1/ai-providers/{provider_id}/models");
        let response = self
            .http
            .post(format!("{}{}", self.base_url, path))
            .bearer_auth(&self.token)
            .json(request)
            .send()
            .await
            .map_err(|error| ApiClientError::Request {
                path: path.clone(),
                message: error.to_string(),
            })?;
        Self::decode(response, &path).await
    }

    pub async fn delete_ai_model(&self, id: &str) -> Result<(), ApiClientError> {
        let path = format!("/api/v1/ai-models/{id}");
        let response = self
            .http
            .delete(format!("{}{path}", self.base_url))
            .bearer_auth(&self.token)
            .send()
            .await
            .map_err(|error| ApiClientError::Request {
                path: path.clone(),
                message: error.to_string(),
            })?;
        let status = response.status();
        if status.is_success() {
            Ok(())
        } else {
            Err(ApiClientError::Status {
                path,
                status: status.as_u16(),
                message: response.text().await.unwrap_or_default(),
            })
        }
    }

    pub async fn list_ai_task_routes(&self) -> Result<AiTaskRouteListDto, ApiClientError> {
        let path = "/api/v1/ai-task-routes";
        let response = self
            .http
            .get(format!("{}{}", self.base_url, path))
            .bearer_auth(&self.token)
            .send()
            .await
            .map_err(|error| ApiClientError::Request {
                path: path.to_owned(),
                message: error.to_string(),
            })?;
        Self::decode(response, path).await
    }

    pub async fn create_ai_task_route(
        &self,
        request: &NewAiTaskRouteDto,
    ) -> Result<AiTaskRouteDto, ApiClientError> {
        let path = "/api/v1/ai-task-routes";
        let response = self
            .http
            .post(format!("{}{}", self.base_url, path))
            .bearer_auth(&self.token)
            .json(request)
            .send()
            .await
            .map_err(|error| ApiClientError::Request {
                path: path.to_owned(),
                message: error.to_string(),
            })?;
        Self::decode(response, path).await
    }

    pub async fn delete_ai_task_route(&self, task: &str) -> Result<(), ApiClientError> {
        let path = format!("/api/v1/ai-task-routes/{task}");
        let response = self
            .http
            .delete(format!("{}{path}", self.base_url))
            .bearer_auth(&self.token)
            .send()
            .await
            .map_err(|error| ApiClientError::Request {
                path: path.clone(),
                message: error.to_string(),
            })?;
        let status = response.status();
        if status.is_success() {
            Ok(())
        } else {
            Err(ApiClientError::Status {
                path,
                status: status.as_u16(),
                message: response.text().await.unwrap_or_default(),
            })
        }
    }

    pub async fn list_ai_briefings(
        &self,
        query: &AiBriefingQueryDto,
    ) -> Result<AiBriefingListDto, ApiClientError> {
        let path = "/api/v1/ai/briefings";
        let response = self
            .http
            .get(format!("{}{}", self.base_url, path))
            .bearer_auth(&self.token)
            .query(query)
            .send()
            .await
            .map_err(|error| ApiClientError::Request {
                path: path.to_owned(),
                message: error.to_string(),
            })?;
        Self::decode(response, path).await
    }

    pub async fn get_ai_briefing(
        &self,
        briefing_id: &str,
    ) -> Result<AiBriefingDto, ApiClientError> {
        let path = format!("/api/v1/ai/briefings/{briefing_id}");
        let response = self
            .http
            .get(format!("{}{}", self.base_url, path))
            .bearer_auth(&self.token)
            .send()
            .await
            .map_err(|error| ApiClientError::Request {
                path: path.clone(),
                message: error.to_string(),
            })?;
        Self::decode(response, &path).await
    }

    pub async fn list_ai_jobs(
        &self,
        query: &AiJobQueryDto,
    ) -> Result<AiJobListDto, ApiClientError> {
        let path = "/api/v1/ai/jobs";
        let response = self
            .http
            .get(format!("{}{}", self.base_url, path))
            .bearer_auth(&self.token)
            .query(query)
            .send()
            .await
            .map_err(|error| ApiClientError::Request {
                path: path.to_owned(),
                message: error.to_string(),
            })?;
        Self::decode(response, path).await
    }

    pub async fn create_ai_job(&self, body: &NewAiJobDto) -> Result<AiJobDto, ApiClientError> {
        let path = "/api/v1/ai/jobs";
        let response = self
            .http
            .post(format!("{}{}", self.base_url, path))
            .bearer_auth(&self.token)
            .json(body)
            .send()
            .await
            .map_err(|error| ApiClientError::Request {
                path: path.to_owned(),
                message: error.to_string(),
            })?;
        Self::decode(response, path).await
    }

    pub async fn get_ai_job(&self, job_id: &str) -> Result<AiJobDto, ApiClientError> {
        let path = format!("/api/v1/ai/jobs/{job_id}");
        let response = self
            .http
            .get(format!("{}{}", self.base_url, path))
            .bearer_auth(&self.token)
            .send()
            .await
            .map_err(|error| ApiClientError::Request {
                path: path.clone(),
                message: error.to_string(),
            })?;
        Self::decode(response, &path).await
    }

    pub async fn list_notification_outbox(
        &self,
        query: &NotificationOutboxQueryDto,
    ) -> Result<NotificationOutboxListDto, ApiClientError> {
        let path = "/api/v1/notifications/outbox";
        let mut request = self
            .http
            .get(format!("{}{path}", self.base_url))
            .bearer_auth(&self.token);
        if let Some(owner) = &query.owner_id {
            request = request.query(&[("owner_id", owner)]);
        }
        if let Some(channel) = &query.channel {
            request = request.query(&[(
                "channel",
                serde_json::to_string(channel)
                    .unwrap_or_default()
                    .trim_matches('"'),
            )]);
        }
        if let Some(state) = &query.state {
            request = request.query(&[(
                "state",
                serde_json::to_string(state)
                    .unwrap_or_default()
                    .trim_matches('"'),
            )]);
        }
        if let Some(dead) = query.dead {
            request = request.query(&[("dead", dead.to_string())]);
        }
        if let Some(limit) = query.limit {
            request = request.query(&[("limit", limit.to_string())]);
        }
        let response = request
            .send()
            .await
            .map_err(|error| ApiClientError::Request {
                path: path.to_owned(),
                message: error.to_string(),
            })?;
        Self::decode(response, path).await
    }

    pub async fn notification_outbox_summary(
        &self,
        query: &NotificationSummaryQueryDto,
    ) -> Result<NotificationOutboxSummaryDto, ApiClientError> {
        let path = "/api/v1/notifications/outbox/summary";
        let mut request = self
            .http
            .get(format!("{}{path}", self.base_url))
            .bearer_auth(&self.token);
        if let Some(owner) = &query.owner_id {
            request = request.query(&[("owner_id", owner)]);
        }
        let response = request
            .send()
            .await
            .map_err(|error| ApiClientError::Request {
                path: path.to_owned(),
                message: error.to_string(),
            })?;
        Self::decode(response, path).await
    }

    pub async fn list_notification_logs(
        &self,
        query: &NotificationLogQueryDto,
    ) -> Result<NotificationLogListDto, ApiClientError> {
        let path = "/api/v1/notifications/logs";
        let mut request = self
            .http
            .get(format!("{}{path}", self.base_url))
            .bearer_auth(&self.token);
        if let Some(owner) = &query.owner_id {
            request = request.query(&[("owner_id", owner)]);
        }
        if let Some(kind) = &query.kind {
            request = request.query(&[("kind", kind)]);
        }
        if let Some(priority) = &query.priority {
            request = request.query(&[(
                "priority",
                serde_json::to_string(priority)
                    .unwrap_or_default()
                    .trim_matches('"'),
            )]);
        }
        if let Some(limit) = query.limit {
            request = request.query(&[("limit", limit.to_string())]);
        }
        let response = request
            .send()
            .await
            .map_err(|error| ApiClientError::Request {
                path: path.to_owned(),
                message: error.to_string(),
            })?;
        Self::decode(response, path).await
    }

    pub async fn send_test_notification(
        &self,
        payload: &SendTestNotificationRequest,
    ) -> Result<SendTestNotificationResponse, ApiClientError> {
        let path = "/api/v1/notifications/test";
        let response = self
            .http
            .post(format!("{}{path}", self.base_url))
            .bearer_auth(&self.token)
            .json(payload)
            .send()
            .await
            .map_err(|error| ApiClientError::Request {
                path: path.to_owned(),
                message: error.to_string(),
            })?;
        Self::decode(response, path).await
    }

    async fn get_market<TResponse>(
        &self,
        path: &str,
        symbols: &[String],
        timeframe: &str,
        bars: usize,
    ) -> Result<TResponse, ApiClientError>
    where
        TResponse: for<'de> serde::Deserialize<'de>,
    {
        let response = self
            .http
            .get(format!("{}{path}", self.base_url))
            .bearer_auth(&self.token)
            .query(&[
                ("symbols", symbols.join(",")),
                ("timeframe", timeframe.to_owned()),
                ("bars", bars.to_string()),
            ])
            .send()
            .await
            .map_err(|error| ApiClientError::Request {
                path: path.to_owned(),
                message: error.to_string(),
            })?;
        Self::decode(response, path).await
    }

    async fn decode<TResponse>(
        response: reqwest::Response,
        path: &str,
    ) -> Result<TResponse, ApiClientError>
    where
        TResponse: for<'de> serde::Deserialize<'de>,
    {
        let status = response.status();
        if !status.is_success() {
            let message = response.text().await.unwrap_or_default();
            return Err(ApiClientError::Status {
                path: path.to_owned(),
                status: status.as_u16(),
                message,
            });
        }
        response
            .json()
            .await
            .map_err(|error| ApiClientError::Decode {
                path: path.to_owned(),
                message: error.to_string(),
            })
    }
}

/// Generates an idempotency key for one user-initiated operation.
#[must_use]
pub fn new_idempotency_key() -> String {
    uuid::Uuid::new_v4().to_string()
}
