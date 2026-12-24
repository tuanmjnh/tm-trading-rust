//! Radio button adapter over the gpui-kit `Radio` element.

use gpui::SharedString;
use gpui_kit::component::radio::Radio;

/// Controlled radio option. The caller updates its selection in
/// `on_click(&bool, &mut Window, &mut App)`.
pub fn radio(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    checked: bool,
    aria_label: impl Into<SharedString>,
) -> Radio {
    let label: SharedString = label.into();
    Radio::new(id)
        .label(label)
        .checked(checked)
        .accessibility_label(aria_label)
}
