//! Inline alert / callout banners for pages, modals, and forms.
//!
//! Thin adapter over the gpui-kit `Alert` element so the app keeps its own
//! semantic `AlertKind` and light/dark-aware theme colors.

use gpui::{IntoElement, SharedString, prelude::*};
use gpui_kit::component::alert::Alert;

use super::theme::Theme;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AlertKind {
    Info,
    Success,
    Warning,
    Danger,
}

fn stable_id(kind: AlertKind, title: Option<&SharedString>, message: &SharedString) -> String {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    (kind as u8).hash(&mut hasher);
    title.hash(&mut hasher);
    message.hash(&mut hasher);
    format!("app-alert-{:x}", hasher.finish())
}

/// Inline alert banner with an icon, optional title, and message body.
pub fn banner(
    kind: AlertKind,
    title: Option<SharedString>,
    message: impl Into<SharedString>,
    _theme: &Theme,
) -> impl IntoElement {
    let message: SharedString = message.into();
    let id = stable_id(kind, title.as_ref(), &message);
    let mut alert = match kind {
        AlertKind::Info => Alert::info(id, message),
        AlertKind::Success => Alert::success(id, message),
        AlertKind::Warning => Alert::warning(id, message),
        AlertKind::Danger => Alert::error(id, message),
    };
    if let Some(title) = title {
        alert = alert.title(title);
    }
    alert.w_full()
}
