use runtime::{AppConfig, RunError, Runner};
#[cfg(not(target_os = "android"))]
use view::AnyView;
use view::View;

#[cfg(target_os = "android")]
pub use windowing::native::AndroidApp;

type AppRunner = Runner<impeller::ImpellerBackend, taffy_layout::TaffyEngine>;

/// Runs one window from an Android NativeActivity's `android_main`.
#[cfg(target_os = "android")]
pub fn run_android(app: AndroidApp, root: impl View, config: AppConfig) -> Result<(), RunError> {
    let mut runner = AppRunner::new(root, taffy_layout::TaffyEngine::new(), config)?;
    windowing::native::run_android(app, &mut runner)
        .map_err(|error| RunError::Platform(error.to_string()))?;
    runner.take_failure().map_or(Ok(()), Err)
}

/// Runs `root` in a desktop window, rendered by Impeller and laid out by taffy, until the
/// window closes.
///
/// On Linux with both hosts enabled, a Wayland session takes priority over X11.
/// Call it from `main` before starting other threads: it limits the Vulkan loader to the
/// compositor's GPU driver through the process environment.
#[cfg(not(target_os = "android"))]
pub fn run(root: impl View, config: AppConfig) -> Result<(), RunError> {
    run_windows(vec![(root.boxed(), config)])
}

/// Runs every `(root, config)` pair in a window of its own, until the last one closes.
///
/// Each window has its own UI: signals are not shared between them, so state that several
/// windows show lives outside the UI and reaches each through `cx.spawn`. Same threading rule
/// as [`run`].
#[cfg(not(target_os = "android"))]
pub fn run_windows(windows: Vec<(AnyView, AppConfig)>) -> Result<(), RunError> {
    let mut windows = windows.into_iter();
    let Some((root, config)) = windows.next() else {
        return Ok(());
    };
    let mut runner = AppRunner::new(root, taffy_layout::TaffyEngine::new(), config)?;
    for (root, config) in windows {
        runner = runner.with_window(root, taffy_layout::TaffyEngine::new(), config)?;
    }
    drive(&mut runner)?;
    runner.take_failure().map_or(Ok(()), Err)
}

#[cfg(all(feature = "native", not(target_os = "android")))]
fn drive(runner: &mut AppRunner) -> Result<(), RunError> {
    #[cfg(all(feature = "wayland", target_os = "linux"))]
    {
        let present = |name| std::env::var_os(name).is_some_and(|value| !value.is_empty());
        if present("WAYLAND_DISPLAY") || present("WAYLAND_SOCKET") || !present("DISPLAY") {
            return run_event_loop(runner);
        }
    }
    windowing::native::run(runner).map_err(|error| RunError::Platform(error.to_string()))
}

#[cfg(all(feature = "wayland", target_os = "linux", not(feature = "native")))]
use run_event_loop as drive;

/// Drives `app` on a Wayland event loop, rendering on the compositor's GPU, until it exits.
#[cfg(all(feature = "wayland", target_os = "linux"))]
pub(crate) fn run_event_loop(
    app: &mut impl windowing::ApplicationHandler<windowing::wayland::WaylandPlatform>,
) -> Result<(), RunError> {
    let event_loop = windowing::wayland::EventLoop::new()
        .map_err(|error| RunError::Platform(error.to_string()))?;
    if let Some(main_device) = event_loop.main_device() {
        // SAFETY: CrownUI has started no threads yet and `run` requires the app to have none.
        unsafe { impeller::select_vulkan_driver(main_device) };
    }
    event_loop
        .run_app(app)
        .map_err(|error| RunError::Platform(error.to_string()))
}
