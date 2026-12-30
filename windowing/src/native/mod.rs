//! Native application windows on Windows, macOS, X11 and Android.
//! The active event loop is borrowed only for the duration of each callback.

mod clipboard;
mod event_loop;
mod frame_timer;
mod input;
mod keyboard;
#[cfg(target_os = "macos")]
mod metal;
mod platform;
mod surface;
mod window;

#[cfg(not(target_os = "android"))]
pub use event_loop::run;
#[cfg(target_os = "android")]
pub use event_loop::{AndroidApp, run_android};
pub use platform::{Error, NativePlatform};
pub use surface::NativeSurface;
pub use window::NativeWindow;
