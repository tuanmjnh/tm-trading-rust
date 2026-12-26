use gpui::{AnyElement, ClickEvent, Context, div, prelude::*, px};

use super::super::helpers::*;
use super::super::worker::WorkerCommand;
use super::super::{AppView, DialogKind};
use crate::components::icons::Icon;
use crate::components::theme::Theme;
use crate::components::{alert, empty_state, widgets};
use crate::i18n::t;

impl AppView {
    pub(in crate::app) fn providers_screen(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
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
}
