use gpui::{AnyElement, ClickEvent, Context, FontWeight, Role, div, prelude::*, px};

use super::super::AppView;
use super::super::helpers::*;
use crate::components::icons::Icon;
use crate::components::theme::Theme;
use crate::components::{alert, empty_state, widgets};
use crate::i18n::t;
use tm_trading_contracts::{NewsDirectionDto, NewsFreshnessDto, NewsHealthStateDto, NewsLevelDto};

impl AppView {
    pub(in crate::app) fn news_screen(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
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
}
