use gpui::{AnyElement, ClickEvent, Context, FontWeight, div, prelude::*, px};

use super::super::helpers::*;
use super::super::{AppView, DialogKind};
use crate::components::icons::Icon;
use crate::components::theme::Theme;
use crate::components::{alert, empty_state, widgets};
use crate::i18n::t;

impl AppView {
    pub(in crate::app) fn watchlists_screen(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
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
}
