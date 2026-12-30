use winit::{
    application::ApplicationHandler as Handler,
    event::WindowEvent as Event,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    window::WindowId as Id,
};

use super::{
    Error, NativePlatform,
    platform::{Message, State},
};
use crate::{ApplicationHandler, Platform, Visibility, WindowControl, WindowEvent, WindowId};

#[cfg(target_os = "android")]
pub use winit::platform::android::activity::AndroidApp;

/// Drives the application on the main thread. Linux uses the X11 host.
#[cfg(not(target_os = "android"))]
pub fn run(app: &mut impl for<'a> ApplicationHandler<NativePlatform<'a>>) -> Result<(), Error> {
    let mut builder = EventLoop::with_user_event();
    #[cfg(target_os = "linux")]
    {
        use winit::platform::x11::EventLoopBuilderExtX11;
        builder.with_x11();
    }
    drive(builder.build()?, app)
}

/// Drives a NativeActivity from its `android_main` entry point.
#[cfg(target_os = "android")]
pub fn run_android(
    activity: AndroidApp,
    app: &mut impl for<'a> ApplicationHandler<NativePlatform<'a>>,
) -> Result<(), Error> {
    use winit::platform::android::EventLoopBuilderExtAndroid;
    drive(
        EventLoop::with_user_event()
            .with_android_app(activity)
            .build()?,
        app,
    )
}

fn drive(
    event_loop: EventLoop<Message>,
    app: &mut impl for<'a> ApplicationHandler<NativePlatform<'a>>,
) -> Result<(), Error> {
    let state = State {
        windows: Default::default(),
        clipboard: Default::default(),
        proxy: event_loop.create_proxy(),
    };
    event_loop.run_app(&mut Adapter {
        state,
        app,
        resumed: false,
        deferred: Deferred::default(),
    })?;
    Ok(())
}

struct Adapter<'a, App> {
    state: State,
    app: &'a mut App,
    resumed: bool,
    deferred: Deferred,
}

#[derive(Default)]
struct Deferred {
    wake: bool,
    clipboard: Vec<(WindowId, WindowEvent)>,
}

impl Deferred {
    fn push(&mut self, message: Message) {
        match message {
            Message::Wake => self.wake = true,
            Message::Clipboard(id, event) => self.clipboard.push((id, event)),
        }
    }
}

impl<App: for<'a> ApplicationHandler<NativePlatform<'a>>> Handler<Message> for Adapter<'_, App> {
    fn resumed(&mut self, active: &ActiveEventLoop) {
        if std::mem::replace(&mut self.resumed, true) {
            return;
        }
        for window in self.state.windows.values_mut() {
            window.refresh();
        }
        let mut platform = NativePlatform {
            active,
            state: &mut self.state,
        };
        self.app.resumed(&mut platform);
        for (id, event) in self.deferred.clipboard.drain(..) {
            if !active.exiting() && platform.window(id).is_some() {
                self.app.window_event(&mut platform, id, event);
            }
        }
        if std::mem::take(&mut self.deferred.wake) && !active.exiting() {
            self.app.proxy_wake_up(&mut platform);
        }
    }

    fn suspended(&mut self, active: &ActiveEventLoop) {
        if std::mem::take(&mut self.resumed) {
            self.app.suspended(&mut NativePlatform {
                active,
                state: &mut self.state,
            });
            active.set_control_flow(ControlFlow::Wait);
        }
    }

    fn exiting(&mut self, active: &ActiveEventLoop) {
        self.suspended(active);
    }

    fn window_event(&mut self, active: &ActiveEventLoop, id: Id, event: Event) {
        if !self.resumed {
            return;
        }
        let id = WindowId::from_raw(id.into());
        let mut platform = NativePlatform {
            active,
            state: &mut self.state,
        };
        let Some(window) = platform.window_mut(id) else {
            return;
        };
        let event = match event {
            Event::CloseRequested | Event::Destroyed => WindowEvent::CloseRequested,
            Event::RedrawRequested => WindowEvent::RedrawRequested,
            Event::ThemeChanged(_) => return self.app.platform_event(&mut platform, ()),
            Event::Occluded(occluded) => visibility(occluded),
            Event::Resized(_) | Event::ScaleFactorChanged { .. } => {
                let configured = window.is_configured();
                let scale_changed = match event {
                    Event::Resized(size) => {
                        window.resize(size);
                        false
                    }
                    Event::ScaleFactorChanged { scale_factor, .. } => {
                        window.change_scale(scale_factor);
                        true
                    }
                    _ => return,
                };
                let restored = window.is_configured();
                let size = window.inner_size();
                let scale = window.scale_factor();
                if configured != restored {
                    self.app
                        .window_event(&mut platform, id, visibility(!restored));
                }
                if scale_changed {
                    // Android reports configuration changes, including night mode, here.
                    self.app.platform_event(&mut platform, ());
                    self.app.window_event(
                        &mut platform,
                        id,
                        WindowEvent::ScaleFactorChanged(scale),
                    );
                }
                if !restored {
                    return;
                }
                WindowEvent::Resized(size)
            }
            event => {
                let Some(event) = window.input.translate(event, window.scale_factor()) else {
                    return;
                };
                event
            }
        };
        if platform.window(id).is_some() {
            self.app.window_event(&mut platform, id, event);
        }
    }

    fn user_event(&mut self, active: &ActiveEventLoop, event: Message) {
        if !self.resumed {
            self.deferred.push(event);
            return;
        }
        let mut platform = NativePlatform {
            active,
            state: &mut self.state,
        };
        match event {
            Message::Wake => self.app.proxy_wake_up(&mut platform),
            Message::Clipboard(id, event) if platform.window(id).is_some() => {
                self.app.window_event(&mut platform, id, event)
            }
            Message::Clipboard(..) => {}
        }
    }

    fn about_to_wait(&mut self, active: &ActiveEventLoop) {
        if self.resumed {
            self.app.about_to_wait(&mut NativePlatform {
                active,
                state: &mut self.state,
            });
        }
    }
}

fn visibility(occluded: bool) -> WindowEvent {
    WindowEvent::Visibility {
        visibility: if occluded {
            Visibility::Occluded
        } else {
            Visibility::Visible
        },
        thumbnail_scale: 1.,
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests;
