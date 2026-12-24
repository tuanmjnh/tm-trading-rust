//! Reusable page wrapper combining a standardized header, vertical content stack,
//! and an optional bottom footer bar (analogous to `tm-ui/src/base/Page.vue`).

use gpui::{AnyElement, IntoElement, SharedString, div, prelude::*, px};

use super::breadcrumb::{self, BreadcrumbItem};
use super::page_header;
use super::theme::{Spacing, Theme};

pub struct BasePageProps {
    pub title: SharedString,
    pub subtitle: Option<SharedString>,
    pub breadcrumbs: Vec<BreadcrumbItem>,
    pub header_actions: Option<AnyElement>,
    pub footer: Option<AnyElement>,
}

impl BasePageProps {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            subtitle: None,
            breadcrumbs: Vec::new(),
            header_actions: None,
            footer: None,
        }
    }

    pub fn breadcrumbs(mut self, items: Vec<BreadcrumbItem>) -> Self {
        self.breadcrumbs = items;
        self
    }

    pub fn subtitle(mut self, subtitle: impl Into<SharedString>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    pub fn header_actions(mut self, actions: AnyElement) -> Self {
        self.header_actions = Some(actions);
        self
    }

    pub fn footer(mut self, footer: AnyElement) -> Self {
        self.footer = Some(footer);
        self
    }
}

/// Render a standardized page shell: optional breadcrumb → header → content body → optional footer bar.
pub fn render(props: BasePageProps, theme: &Theme, body: impl IntoElement) -> impl IntoElement {
    let has_crumbs = !props.breadcrumbs.is_empty();
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(Spacing::LG))
        .child(
            div()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(Spacing::SM))
                .when(has_crumbs, |this| {
                    this.child(breadcrumb::render(
                        "page-breadcrumb",
                        props.breadcrumbs,
                        theme,
                    ))
                })
                .child(page_header::render(
                    props.title,
                    props.subtitle,
                    theme,
                    props.header_actions,
                )),
        )
        .child(
            div()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(Spacing::LG))
                .child(body),
        )
        .when_some(props.footer, |this, footer_el| {
            this.child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(Spacing::SM))
                    .pt(px(Spacing::MD))
                    .border_t_1()
                    .border_color(theme.border)
                    .child(footer_el),
            )
        })
}
