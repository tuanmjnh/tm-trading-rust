use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// Truth state of one dashboard section.
///
/// `OK` means every query succeeded and data exists. `EMPTY` means every query
/// succeeded and the dataset is truly empty. `PARTIAL` means at least one query
/// failed while another succeeded. `ERROR` means the section could not be read.
/// `STALE` is reserved for data older than its documented freshness threshold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum DashboardSectionStatus {
    Ok,
    Partial,
    Empty,
    Stale,
    Error,
}

/// High-density aggregated metrics for the Desktop Unified Dashboard.
///
/// Every count is a real repository aggregate. `generated_at` records when the
/// API assembled this response and is not a data timestamp.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct DashboardSummaryDto {
    pub generated_at: DateTime<Utc>,
    pub services: ServicesSummaryDto,
    pub market: MarketSummaryDto,
    pub research: ResearchSummaryDto,
    pub news: NewsSummaryDto,
    pub ai: AiSummaryDto,
    pub notifications: NotificationsSummaryDto,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ServicesSummaryDto {
    /// Business worker snapshots reported by the Agent (diagnostic sample-worker excluded).
    pub total: usize,
    pub running: usize,
    pub ready: usize,
    pub degraded: usize,
    pub failed: usize,
    pub stopped: usize,
    pub status: DashboardSectionStatus,
    pub error_code: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct MarketSummaryDto {
    /// Distinct symbols across the authenticated owner's watchlists.
    pub tracked_symbols: usize,
    /// All-time count of stored closed candles.
    pub total_candles: usize,
    /// Open time of the newest stored closed candle.
    pub last_candle_at: Option<DateTime<Utc>>,
    pub status: DashboardSectionStatus,
    pub error_code: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ResearchSummaryDto {
    /// All-time count of research events for the authenticated owner scope.
    pub total_events: usize,
    /// Research events detected in the last 24 hours.
    pub events_24h: usize,
    pub last_event_at: Option<DateTime<Utc>>,
    pub status: DashboardSectionStatus,
    pub error_code: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct NewsSummaryDto {
    /// All-time count of stored news items.
    pub total_articles: usize,
    /// News items ingested in the last 24 hours.
    pub articles_24h: usize,
    pub total_sources: usize,
    pub active_sources: usize,
    /// Ingestion time of the newest stored news item.
    pub last_article_at: Option<DateTime<Utc>>,
    pub status: DashboardSectionStatus,
    pub error_code: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct AiSummaryDto {
    pub queued_jobs: usize,
    pub running_jobs: usize,
    pub completed_jobs: usize,
    pub failed_jobs: usize,
    /// All-time count of briefings for the authenticated owner scope.
    pub total_briefings: usize,
    pub last_briefing_at: Option<DateTime<Utc>>,
    pub status: DashboardSectionStatus,
    pub error_code: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct NotificationsSummaryDto {
    pub queued: usize,
    pub sent: usize,
    pub failed: usize,
    /// Outcome time of the newest confirmed delivery (sent or accepted).
    pub last_sent_at: Option<DateTime<Utc>>,
    pub telegram_configured: bool,
    pub status: DashboardSectionStatus,
    pub error_code: Option<String>,
}
