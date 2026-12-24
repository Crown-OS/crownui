//! A mapped window on a real compositor, to draw in from a test.

use std::{sync::mpsc, thread, time::Duration};

use anyhow::{Context as _, Result, anyhow};
use graphics::CreateRenderer;
use impeller::{ImpellerBackend, ImpellerRenderer};
use windowing::{
    ApplicationHandler, Platform, WindowAttributes, WindowEvent, WindowId,
    wayland::{EventLoop, RenderSurface, WaylandPlatform},
};

pub const SIZE: (u32, u32) = (320, 200);
const STUCK_AFTER: Duration = Duration::from_secs(30);

struct Window {
    renderer: ImpellerRenderer,
    _surface: RenderSurface,
}

struct App<F> {
    window: Option<Window>,
    check: Option<F>,
    outcome: Result<()>,
}

impl<F: FnOnce(&mut ImpellerRenderer) -> Result<()>> ApplicationHandler<WaylandPlatform>
    for App<F>
{
    fn resumed(&mut self, platform: &mut WaylandPlatform) {
        let opened = (|| {
            let id = platform.create_window(WindowAttributes::default());
            let surface = platform.surface(id).context("a new window has a surface")?;
            let renderer = ImpellerBackend::create_renderer(&surface)?;
            Ok(Window {
                renderer,
                _surface: surface,
            })
        })();
        match opened {
            Ok(window) => self.window = Some(window),
            Err(error) => {
                self.outcome = Err(error);
                platform.exit();
            }
        }
    }

    fn window_event(&mut self, platform: &mut WaylandPlatform, _: WindowId, event: WindowEvent) {
        if !matches!(event, WindowEvent::RedrawRequested) {
            return;
        }
        if let Some((window, check)) = self.window.as_mut().zip(self.check.take()) {
            self.outcome = check(&mut window.renderer);
        }
        self.window = None;
        platform.exit();
    }
}

/// Runs `check` on the renderer of a mapped window, and fails when it gets stuck.
pub fn with_window(
    check: impl FnOnce(&mut ImpellerRenderer) -> Result<()> + Send + 'static,
) -> Result<()> {
    let (done, outcome) = mpsc::channel();
    thread::spawn(move || {
        let run = || {
            let mut app = App {
                window: None,
                check: Some(check),
                outcome: Err(anyhow!("the window was never drawn")),
            };
            EventLoop::new()?.run_app(&mut app)?;
            app.outcome
        };
        let _ = done.send(run());
    });
    outcome
        .recv_timeout(STUCK_AFTER)
        .context("the renderer is stuck")?
}
