use std::collections::HashMap;
use winit::event_loop::{ActiveEventLoop, ControlFlow as Flow, EventLoopProxy};

use super::{
    NativeSurface, NativeWindow,
    clipboard::{Clipboard, plain_text},
};
use crate::{
    Capabilities, ClipboardReadId, ControlFlow, Platform, Waker, WindowAttributes, WindowControl,
    WindowEvent, WindowId,
};

/// Native event loop or window creation failed.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    EventLoop(#[from] winit::error::EventLoopError),
    #[error(transparent)]
    Window(#[from] winit::error::OsError),
    #[cfg(target_os = "macos")]
    #[error("could not attach the Metal layer to the content view")]
    Metal,
    #[cfg(target_os = "android")]
    #[error("Android supports one application window per activity")]
    MultipleWindows,
}

pub(super) enum Message {
    Wake,
    Clipboard(WindowId, WindowEvent),
}

pub(super) struct State {
    pub windows: HashMap<WindowId, NativeWindow>,
    pub clipboard: Clipboard,
    pub proxy: EventLoopProxy<Message>,
}

/// Owns a temporary borrow of the system's active event loop.
pub struct NativePlatform<'a> {
    pub(super) active: &'a ActiveEventLoop,
    pub(super) state: &'a mut State,
}

impl NativePlatform<'_> {
    fn reply(&self, event: WindowEvent) {
        if let Some(window) = self.state.windows.values().find(|window| window.focused()) {
            let _ = self
                .state
                .proxy
                .send_event(Message::Clipboard(window.id(), event));
        }
    }
}

impl Platform for NativePlatform<'_> {
    type Window = NativeWindow;
    type Surface = NativeSurface;
    type Error = Error;
    type Event = ();

    fn create_window(&mut self, attributes: WindowAttributes) -> Result<WindowId, Error> {
        #[cfg(target_os = "android")]
        if !self.state.windows.is_empty() {
            return Err(Error::MultipleWindows);
        }
        let window = NativeWindow::new(self.active, attributes)?;
        let id = window.id();
        self.state.windows.insert(id, window);
        Ok(id)
    }
    fn window(&self, id: WindowId) -> Option<&Self::Window> {
        self.state.windows.get(&id)
    }
    fn window_mut(&mut self, id: WindowId) -> Option<&mut Self::Window> {
        self.state.windows.get_mut(&id)
    }
    fn close_window(&mut self, id: WindowId) {
        self.state.windows.remove(&id);
    }
    fn surface(&mut self, id: WindowId) -> Option<Self::Surface> {
        self.window(id).map(NativeWindow::surface)
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            fractional_scale: true,
            text_input: true,
            visibility_hints: cfg!(target_os = "macos"),
            ..Capabilities::default()
        }
    }
    fn set_control_flow(&mut self, control_flow: ControlFlow) {
        self.active.set_control_flow(match control_flow {
            ControlFlow::Wait => Flow::Wait,
            ControlFlow::Poll => Flow::Poll,
            ControlFlow::WaitUntil(time) => Flow::WaitUntil(time),
        });
    }
    fn exit(&mut self) {
        self.active.exit();
    }
    fn waker(&self) -> Waker {
        let proxy = self.state.proxy.clone();
        Box::new(move || {
            let _ = proxy.send_event(Message::Wake);
        })
    }
    fn set_clipboard_text(&mut self, text: String) {
        self.state.clipboard.set(text);
    }
    fn request_clipboard_text(&mut self) {
        let text = self.state.clipboard.text().unwrap_or_default();
        self.reply(WindowEvent::ClipboardText(text));
    }
    fn set_clipboard(&mut self, items: Vec<(String, Vec<u8>)>) {
        if let Some(text) = items.into_iter().find_map(|(mime, bytes)| {
            if plain_text(&mime) {
                String::from_utf8(bytes).ok()
            } else {
                None
            }
        }) {
            self.set_clipboard_text(text);
        }
    }
    fn read_clipboard(&mut self, request: ClipboardReadId, mime_types: Vec<String>) {
        let data = self.state.clipboard.read(mime_types);
        self.reply(WindowEvent::ClipboardRead { request, data });
    }
}
