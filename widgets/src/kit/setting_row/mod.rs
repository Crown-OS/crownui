mod kind;

pub use kind::SettingRowKind;

use view::{Element, Semantic, Styled, View};

use kind::{GAP, PADDING_VERTICAL};

/// A settings row: `label` on the left, `control` on the right.
pub fn setting_row<C: View>(label: impl Into<String>, control: C) -> Element<SettingRowKind<C>> {
    let label = label.into();
    Element::new(SettingRowKind {
        label: label.clone(),
        control,
    })
    .justify_between()
    .gap(GAP)
    .py(PADDING_VERTICAL)
    .label(label)
}
