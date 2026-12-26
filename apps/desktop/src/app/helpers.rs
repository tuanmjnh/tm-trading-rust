use chrono::Local;
use gpui::{
    AnyElement, Entity, FontWeight, Hsla, SharedString, WindowAppearance, div, prelude::*, px,
};

use super::ConnectionState;
use crate::components::input::TextInput;
use crate::components::theme::Theme;
use crate::i18n::t;
use crate::services::settings::Language;
use tm_trading_contracts::{
    AiBriefingTaskDto, AiJobStatusDto, MarketStateDto, NewsDirectionDto, NewsFreshnessDto,
    NewsHealthStateDto, NewsLevelDto, NotificationChannelDto, NotificationPriorityDto,
    NotificationStateDto, OperationStatusDto, ReadinessDto, ResearchFreshnessDto,
    ResearchQualityDto,
};

pub(super) fn is_dark(appearance: WindowAppearance) -> bool {
    matches!(
        appearance,
        WindowAppearance::Dark | WindowAppearance::VibrantDark
    )
}

pub(super) fn panel(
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

pub(super) fn table_row(theme: &Theme, header: bool, columns: Vec<AnyElement>) -> gpui::Div {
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

pub(super) fn text_cell(
    text: impl Into<SharedString>,
    width: f32,
    right: bool,
    theme: &Theme,
) -> AnyElement {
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

pub(super) fn labeled_input(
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

pub(super) fn setting_row(
    theme: &Theme,
    label: impl Into<SharedString>,
    control: AnyElement,
) -> gpui::Div {
    let theme = *theme;
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(16.))
        .w_full()
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .text_size(px(12.))
                .text_color(theme.text)
                .child(label.into()),
        )
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_end()
                .gap(px(8.))
                .child(control),
        )
}

pub(super) fn kv_row(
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

pub(super) fn format_number(value: Option<f64>) -> String {
    value.map_or_else(|| "—".to_owned(), |value| format!("{value:.4}"))
}

pub(super) fn format_percent(value: Option<f64>) -> String {
    value.map_or_else(|| "—".to_owned(), |value| format!("{value:+.2}%"))
}

pub(super) fn format_time(dt: &chrono::DateTime<chrono::Utc>) -> String {
    dt.with_timezone(&Local).format("%H:%M:%S").to_string()
}

pub(super) fn format_datetime(dt: &chrono::DateTime<chrono::Utc>) -> String {
    dt.with_timezone(&Local)
        .format("%Y-%m-%d %H:%M:%S")
        .to_string()
}

pub(super) fn short_service_name(definition_id: &str) -> String {
    definition_id.replace('-', " ")
}

pub(super) fn direction_label(direction: i8, lang: Language) -> SharedString {
    match direction {
        1 => t(lang, "signals.bullish"),
        -1 => t(lang, "signals.bearish"),
        _ => t(lang, "signals.neutral"),
    }
    .into()
}

pub(super) fn market_state_key(state: MarketStateDto) -> &'static str {
    match state {
        MarketStateDto::Ok => "market.state_ok",
        MarketStateDto::Partial => "market.state_partial",
        MarketStateDto::Stale => "market.state_stale",
        MarketStateDto::Empty => "market.state_empty",
    }
}

pub(super) fn market_state_color(theme: &Theme, state: MarketStateDto) -> Hsla {
    match state {
        MarketStateDto::Ok => theme.success,
        MarketStateDto::Partial => theme.warning,
        MarketStateDto::Stale => theme.warning,
        MarketStateDto::Empty => theme.muted,
    }
}

pub(super) fn readiness_color(theme: &Theme, readiness: ReadinessDto) -> Hsla {
    match readiness {
        ReadinessDto::Ready => theme.success,
        ReadinessDto::Degraded => theme.warning,
        ReadinessDto::NotReady => theme.danger,
        ReadinessDto::Unknown => theme.muted,
    }
}

pub(super) fn observed_state_color(theme: &Theme, state: &str) -> Hsla {
    match state {
        "RUNNING" => theme.success,
        "STARTING" | "STOPPING" => theme.warning,
        "FAILED" => theme.danger,
        _ => theme.muted,
    }
}

pub(super) fn status_color(theme: &Theme, status: OperationStatusDto) -> Hsla {
    match status {
        OperationStatusDto::Succeeded => theme.success,
        OperationStatusDto::Failed | OperationStatusDto::Expired => theme.danger,
        OperationStatusDto::Cancelled => theme.muted,
        _ => theme.warning,
    }
}

pub(super) fn ai_job_status_label(status: AiJobStatusDto, lang: Language) -> &'static str {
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

pub(super) fn quality_label(quality: ResearchQualityDto, lang: Language) -> &'static str {
    t(
        lang,
        match quality {
            ResearchQualityDto::Complete => "quality.complete",
            ResearchQualityDto::Partial => "quality.partial",
            ResearchQualityDto::Unknown => "quality.unknown",
        },
    )
}

pub(super) fn freshness_label(freshness: ResearchFreshnessDto, lang: Language) -> &'static str {
    t(
        lang,
        match freshness {
            ResearchFreshnessDto::Fresh => "signals.fresh",
            ResearchFreshnessDto::Stale => "signals.stale",
        },
    )
}

pub(super) fn freshness_label_news(freshness: NewsFreshnessDto, lang: Language) -> &'static str {
    t(
        lang,
        match freshness {
            NewsFreshnessDto::Fresh => "signals.fresh",
            NewsFreshnessDto::Stale => "signals.stale",
        },
    )
}

pub(super) fn news_level_label(level: NewsLevelDto, lang: Language) -> &'static str {
    t(
        lang,
        match level {
            NewsLevelDto::High => "news.level_high",
            NewsLevelDto::Med => "news.level_med",
            NewsLevelDto::Low => "news.level_low",
        },
    )
}

pub(super) fn news_direction_label(direction: NewsDirectionDto, lang: Language) -> &'static str {
    t(
        lang,
        match direction {
            NewsDirectionDto::Pos => "news.dir_pos",
            NewsDirectionDto::Neg => "news.dir_neg",
            NewsDirectionDto::Flat => "news.dir_flat",
        },
    )
}

pub(super) fn news_health_label(health: NewsHealthStateDto, lang: Language) -> &'static str {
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

pub(super) fn notification_channel_label(
    channel: NotificationChannelDto,
    lang: Language,
) -> &'static str {
    t(
        lang,
        match channel {
            NotificationChannelDto::Telegram => "notification.channel_telegram",
            NotificationChannelDto::WebPush => "notification.channel_web_push",
            NotificationChannelDto::Electron => "notification.channel_electron",
        },
    )
}

pub(super) fn notification_priority_label(
    priority: NotificationPriorityDto,
    lang: Language,
) -> &'static str {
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

pub(super) fn notification_state_label(
    state: NotificationStateDto,
    lang: Language,
) -> &'static str {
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

pub(super) fn briefing_task_label(task: AiBriefingTaskDto, lang: Language) -> &'static str {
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

pub(super) fn readiness_label(readiness: ReadinessDto, lang: Language) -> &'static str {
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

pub(super) fn readiness_string_label(readiness: &str, lang: Language) -> String {
    match readiness.to_ascii_uppercase().as_str() {
        "READY" => t(lang, "readiness.ready").to_owned(),
        "DEGRADED" => t(lang, "readiness.degraded").to_owned(),
        "NOT_READY" => t(lang, "readiness.not_ready").to_owned(),
        "UNKNOWN" => t(lang, "readiness.unknown").to_owned(),
        _ => readiness.to_owned(),
    }
}

pub(super) fn observed_state_label(state: &str, lang: Language) -> String {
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

pub(super) fn operation_status_label(status: OperationStatusDto, lang: Language) -> &'static str {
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

pub(super) fn connection_label(state: &ConnectionState, lang: Language) -> String {
    match state {
        ConnectionState::Connecting => t(lang, "status.connecting").to_owned(),
        ConnectionState::Connected => t(lang, "status.connected").to_owned(),
        ConnectionState::Disconnected(_) => t(lang, "status.disconnected").to_owned(),
    }
}
