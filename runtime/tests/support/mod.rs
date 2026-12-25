//! The headless platform with a surface whose frame callbacks come only when a test sends them.

use std::{
    convert::Infallible,
    sync::{
        Arc, Weak,
        atomic::{AtomicUsize, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
    },
    time::{Duration, Instant},
};

use windowing::{
    Capabilities, ClipboardReadId, ControlFlow, FrameTiming, FrameWaitStopper, Platform,
    PlatformSurface, SurfaceError, SurfaceState, Waker, WindowAttributes, WindowId,
    headless::{HeadlessPlatform, HeadlessWindow},
};

pub struct ThrottledSurface {
    callbacks: Receiver<bool>,
    stopper: Sender<bool>,
    presented: Arc<AtomicUsize>,
    waits: Arc<AtomicUsize>,
    pending: bool,
    _alive: Arc<()>,
}

impl PlatformSurface for ThrottledSurface {
    fn pre_present_notify(&mut self) {
        self.presented.fetch_add(1, Ordering::Relaxed);
        self.pending = true;
    }

    fn wait_for_frame(&mut self) -> Result<FrameTiming, SurfaceError> {
        self.wait_for_frame_within(Duration::MAX)
            .map(Option::unwrap_or_default)
    }

    fn wait_for_frame_within(
        &mut self,
        limit: Duration,
    ) -> Result<Option<FrameTiming>, SurfaceError> {
        self.waits.fetch_add(1, Ordering::Relaxed);
        if !self.pending {
            return Ok(Some(FrameTiming::default()));
        }
        match self.callbacks.recv_timeout(limit) {
            Ok(true) => {
                self.pending = false;
                Ok(Some(FrameTiming::default()))
            }
            Err(RecvTimeoutError::Timeout) => Ok(None),
            Ok(false) | Err(RecvTimeoutError::Disconnected) => Err(SurfaceError::Stopped),
        }
    }

    fn apply(&mut self, _: &SurfaceState) {}

    fn take_frame_wait_stopper(&mut self) -> FrameWaitStopper {
        let stopper = self.stopper.clone();
        Box::new(move || {
            let _ = stopper.send(false);
        })
    }
}

/// Opens one window; its surface can be taken once.
pub struct ThrottledPlatform {
    inner: HeadlessPlatform,
    surface: Option<ThrottledSurface>,
    surface_alive: Weak<()>,
    callback: Sender<bool>,
    presented: Arc<AtomicUsize>,
    waits: Arc<AtomicUsize>,
    wakes: Arc<AtomicUsize>,
    /// For each closed window, whether its render thread still had the surface.
    pub closed_while_drawing: Vec<bool>,
}

impl Default for ThrottledPlatform {
    fn default() -> Self {
        let (callback, callbacks) = mpsc::channel();
        let presented = Arc::new(AtomicUsize::new(0));
        let waits = Arc::new(AtomicUsize::new(0));
        let alive = Arc::new(());
        Self {
            inner: HeadlessPlatform::default(),
            surface_alive: Arc::downgrade(&alive),
            surface: Some(ThrottledSurface {
                callbacks,
                stopper: callback.clone(),
                presented: presented.clone(),
                waits: waits.clone(),
                pending: false,
                _alive: alive,
            }),
            callback,
            presented,
            waits,
            wakes: Arc::default(),
            closed_while_drawing: Vec::new(),
        }
    }
}

impl ThrottledPlatform {
    pub fn send_frame_callback(&self) -> anyhow::Result<()> {
        Ok(self.callback.send(true)?)
    }

    pub fn presented(&self) -> usize {
        self.presented.load(Ordering::Relaxed)
    }

    /// How often the render thread started to wait for a frame callback.
    pub fn waits(&self) -> usize {
        self.waits.load(Ordering::Relaxed)
    }

    pub fn wakes(&self) -> usize {
        self.wakes.load(Ordering::Relaxed)
    }
}

impl Platform for ThrottledPlatform {
    type Window = HeadlessWindow;
    type Surface = ThrottledSurface;
    type Event = ();
    type Error = Infallible;

    fn create_window(&mut self, attributes: WindowAttributes) -> Result<WindowId, Self::Error> {
        self.inner.create_window(attributes)
    }

    fn window(&self, id: WindowId) -> Option<&HeadlessWindow> {
        self.inner.window(id)
    }

    fn window_mut(&mut self, id: WindowId) -> Option<&mut HeadlessWindow> {
        self.inner.window_mut(id)
    }

    fn close_window(&mut self, id: WindowId) {
        self.closed_while_drawing
            .push(self.surface_alive.strong_count() > 0);
        self.inner.close_window(id);
    }

    fn surface(&mut self, _: WindowId) -> Option<ThrottledSurface> {
        self.surface.take()
    }

    fn capabilities(&self) -> Capabilities {
        self.inner.capabilities()
    }

    fn set_control_flow(&mut self, control_flow: ControlFlow) {
        self.inner.set_control_flow(control_flow);
    }

    fn exit(&mut self) {
        self.inner.exit();
    }

    fn waker(&self) -> Waker {
        let wakes = self.wakes.clone();
        Box::new(move || {
            wakes.fetch_add(1, Ordering::Relaxed);
        })
    }

    fn set_clipboard_text(&mut self, _: String) {}

    fn request_clipboard_text(&mut self) {}

    fn set_clipboard(&mut self, _: Vec<(String, Vec<u8>)>) {}

    fn read_clipboard(&mut self, _: ClipboardReadId, _: Vec<String>) {}
}

pub fn wait_until(mut done: impl FnMut() -> bool) -> bool {
    let started = Instant::now();
    while !done() {
        if started.elapsed() > Duration::from_secs(20) {
            return false;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    true
}
