mod chrome;
mod content;
mod drawn_text;
mod editor;
mod kind;
mod metrics;
mod options;
mod shape;

#[cfg(target_os = "linux")]
pub(crate) use chrome::mount_chrome;
#[cfg(target_os = "linux")]
pub(crate) use metrics::{DEFAULT_WIDTH, FIELD_HEIGHT};

pub(crate) use kind::FieldWidth;
pub use kind::{TextInputKind, text_input};
pub use options::{ClearButton, TextInputOptions};
pub use shape::FieldShape;
