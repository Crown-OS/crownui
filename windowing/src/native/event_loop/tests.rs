use std::{
    collections::HashSet,
    thread,
    time::{Duration, Instant},
};

use anyhow::{Context, Result, ensure};
use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
use winit::platform::x11::EventLoopBuilderExtX11;

use super::*;
use crate::WindowAttributes;

#[derive(Default)]
struct Probe {
    pending: HashSet<WindowId>,
    draws: usize,
    woke: bool,
    suspended: bool,
    deadline: Option<Instant>,
    error: Option<anyhow::Error>,
}

impl Probe {
    fn open(&mut self, platform: &mut NativePlatform<'_>) -> Result<()> {
        self.deadline = Some(Instant::now() + Duration::from_secs(10));
        for title in ["One", "Two"] {
            let id = platform.create_window(WindowAttributes::default().with_title(title))?;
            ensure!(self.pending.insert(id), "duplicate window id");
            let surface = platform.surface(id).context("missing surface")?;
            thread::spawn(move || -> Result<()> {
                ensure!(matches!(
                    surface.window_handle()?.as_raw(),
                    RawWindowHandle::Xlib(_)
                ));
                ensure!(matches!(
                    surface.display_handle()?.as_raw(),
                    RawDisplayHandle::Xlib(_)
                ));
                Ok(())
            })
            .join()
            .map_err(|_| anyhow::anyhow!("surface worker panicked"))??;
            platform
                .window_mut(id)
                .context("missing window")?
                .request_redraw();
        }
        thread::spawn(platform.waker());
        Ok(())
    }
}

impl ApplicationHandler<NativePlatform<'_>> for Probe {
    fn resumed(&mut self, platform: &mut NativePlatform<'_>) {
        if let Err(error) = self.open(platform) {
            self.error = Some(error);
            platform.exit();
        }
    }

    fn window_event(
        &mut self,
        platform: &mut NativePlatform<'_>,
        id: WindowId,
        event: WindowEvent,
    ) {
        if matches!(event, WindowEvent::RedrawRequested) && self.pending.remove(&id) {
            self.draws += 1;
            platform.close_window(id);
            assert!(platform.window(id).is_none() && platform.surface(id).is_none());
        }
    }

    fn proxy_wake_up(&mut self, _platform: &mut NativePlatform<'_>) {
        self.woke = true;
    }

    fn about_to_wait(&mut self, platform: &mut NativePlatform<'_>) {
        if self.pending.is_empty() && self.woke {
            platform.exit();
        } else if let Some(deadline) = self.deadline {
            if Instant::now() >= deadline {
                self.error = Some(anyhow::anyhow!("timed out waiting for redraw and wake"));
                platform.exit();
            } else {
                platform.set_control_flow(crate::ControlFlow::WaitUntil(deadline));
            }
        }
    }

    fn suspended(&mut self, _platform: &mut NativePlatform<'_>) {
        self.suspended = true;
    }
}

#[test]
#[ignore = "requires X11 or nested Xwayland"]
fn two_native_windows_open_redraw_and_close() -> Result<()> {
    let event_loop = EventLoop::with_user_event()
        .with_x11()
        .with_any_thread(true)
        .build()?;
    let mut app = Probe::default();
    drive(event_loop, &mut app)?;
    if let Some(error) = app.error {
        return Err(error);
    }
    assert_eq!(app.draws, 2);
    assert!(app.woke && app.suspended);
    Ok(())
}

#[test]
fn suspended_messages_coalesce_wakes_and_retain_clipboard_order() {
    let mut deferred = Deferred::default();
    let id = WindowId::from_raw(4);
    let messages = ["Olá", "Hello"].map(|text| WindowEvent::ClipboardText(text.into()));
    for message in &messages {
        deferred.push(Message::Wake);
        deferred.push(Message::Clipboard(id, message.clone()));
    }
    assert!(deferred.wake);
    assert_eq!(deferred.clipboard, messages.map(|message| (id, message)));
}
