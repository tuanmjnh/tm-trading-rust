use gpui::{AnyElement, ClickEvent, Context, FontWeight, div, prelude::*, px};

use super::super::helpers::*;
use super::super::worker::WorkerCommand;
use super::super::{AppView, SlideoverKind};
use crate::components::theme::Theme;
use crate::components::{alert, widgets};
use crate::i18n::t;

impl AppView {
    pub(in crate::app) fn slideover_body(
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
