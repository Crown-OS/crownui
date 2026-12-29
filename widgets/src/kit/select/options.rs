use view::Element;

use super::kind::SelectKind;

/// How a picker presents its options. The trigger and selection stay mounted.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SelectPresentation {
    /// A sheet for narrow touch windows, an anchored list elsewhere.
    #[default]
    Automatic,
    /// Keep the list next to the trigger.
    Anchored,
    /// Attach the list to the bottom edge of the window.
    Sheet,
}

/// The options of a [`select`](super::select), chained before its listeners and modifiers.
pub trait SelectOptions: Sized {
    /// Overrides the window presentation policy.
    fn presentation(self, presentation: SelectPresentation) -> Self;

    /// The muted text shown while nothing is selected.
    fn placeholder(self, placeholder: impl Into<String>) -> Self;

    /// Mounts the select with its panel already open: for previews and documentation.
    fn start_open(self) -> Self;
}

impl SelectOptions for Element<SelectKind> {
    fn presentation(self, presentation: SelectPresentation) -> Self {
        self.configure(|kind| kind.presentation = presentation)
    }

    fn placeholder(self, placeholder: impl Into<String>) -> Self {
        self.configure(|kind| kind.placeholder = placeholder.into())
    }

    fn start_open(self) -> Self {
        self.configure(|kind| kind.start_open = true)
    }
}
