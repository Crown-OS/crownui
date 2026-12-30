use view::Ui;
use windowing::Waker;

use crate::config::AppConfig;

/// Optional connections to the outside world: async tasks, MCP agents, screen readers.
#[derive(Default)]
pub(crate) struct Bridges {
    #[cfg(feature = "tokio")]
    tasks: Option<crossbeam_channel::Receiver<crate::executor::TaskOutput>>,
    #[cfg(all(target_os = "linux", feature = "mcp"))]
    mcp: Option<crate::mcp_bridge::McpBridge>,
    #[cfg(all(target_os = "linux", feature = "accessibility"))]
    accessibility: Option<crate::accessibility_bridge::AccessibilityBridge>,
}

impl Bridges {
    pub(crate) fn start(&mut self, config: &AppConfig, ui: &mut Ui, waker: &dyn Fn() -> Waker) {
        #[cfg(feature = "tokio")]
        {
            match crate::executor::TokioExecutor::start(waker()) {
                Ok((executor, outputs)) => {
                    ui.set_task_executor(Box::new(executor));
                    self.tasks = Some(outputs);
                }
                Err(error) => tracing::error!("CUI0407: task executor unavailable: {error}"),
            }
        }
        #[cfg(all(target_os = "linux", feature = "accessibility"))]
        if config.accessibility {
            self.accessibility = Some(crate::accessibility_bridge::AccessibilityBridge::start(
                &config.title,
                ui,
                waker(),
            ));
        }
        #[cfg(not(target_os = "linux"))]
        if config.mcp {
            tracing::warn!("The CrownOS MCP service is unavailable on this host");
        }
        let _ = (config, ui, waker);
    }

    /// Starts the MCP server (after the platform granted agent access, or when it has no gate).
    #[cfg(all(target_os = "linux", feature = "mcp"))]
    pub(crate) fn start_mcp(&mut self, title: &str, waker: Waker) {
        if self.mcp.is_none() {
            self.mcp = crate::mcp_bridge::McpBridge::start(title, waker);
        }
    }

    /// Without the `mcp` feature there is no server to start.
    #[cfg(not(all(target_os = "linux", feature = "mcp")))]
    pub(crate) fn start_mcp(&mut self, _title: &str, _waker: Waker) {}

    /// Stops the MCP server and removes its socket.
    pub(crate) fn stop_mcp(&mut self) {
        #[cfg(all(target_os = "linux", feature = "mcp"))]
        {
            self.mcp = None;
        }
    }

    pub(crate) fn poll(&mut self, ui: &mut Ui) {
        #[cfg(feature = "tokio")]
        if let Some(outputs) = &self.tasks {
            for (id, output) in outputs.try_iter() {
                match output {
                    Ok(output) => ui.complete_task(id, output),
                    Err(error) => {
                        tracing::error!("CUI0409: {error}");
                        ui.discard_task(id);
                    }
                }
            }
        }
        #[cfg(all(target_os = "linux", feature = "mcp"))]
        if let Some(mcp) = &mut self.mcp {
            mcp.poll(ui);
        }
        #[cfg(all(target_os = "linux", feature = "accessibility"))]
        if let Some(accessibility) = &mut self.accessibility {
            accessibility.poll(ui);
        }
        let _ = ui;
    }

    pub(crate) fn after_frame(&mut self, ui: &mut Ui) {
        #[cfg(all(target_os = "linux", feature = "mcp"))]
        if let Some(mcp) = &mut self.mcp {
            mcp.after_frame(ui);
        }
        #[cfg(all(target_os = "linux", feature = "accessibility"))]
        if let Some(accessibility) = &mut self.accessibility {
            accessibility.after_frame(ui);
        }
        let _ = ui;
    }

    pub(crate) fn set_scale(&mut self, scale: f64) {
        #[cfg(all(target_os = "linux", feature = "accessibility"))]
        if let Some(accessibility) = &mut self.accessibility {
            accessibility.set_scale(scale);
        }
        let _ = scale;
    }

    pub(crate) fn set_frames(&mut self, frames: &crate::frame_stats::FrameHistory) {
        #[cfg(all(target_os = "linux", feature = "mcp"))]
        if let Some(mcp) = &mut self.mcp {
            mcp.set_frames(frames.snapshot());
        }
        let _ = frames;
    }

    pub(crate) fn set_window_focused(&mut self, focused: bool) {
        #[cfg(all(target_os = "linux", feature = "accessibility"))]
        if let Some(accessibility) = &mut self.accessibility {
            accessibility.set_window_focused(focused);
        }
        let _ = focused;
    }
}

#[cfg(all(test, feature = "tokio"))]
mod tests {
    use std::{fmt::Debug, sync::mpsc, time::Duration};

    use tracing::{Event, Level, Metadata, Subscriber, field::Field, span};
    use view::component;

    use super::*;

    const PATIENCE: Duration = Duration::from_secs(5);

    struct ErrorLog(mpsc::Sender<String>);

    impl Subscriber for ErrorLog {
        fn enabled(&self, metadata: &Metadata<'_>) -> bool {
            *metadata.level() == Level::ERROR
        }

        fn event(&self, event: &Event<'_>) {
            event.record(&mut |_: &Field, value: &dyn Debug| {
                let _ = self.0.send(format!("{value:?}"));
            });
        }

        fn new_span(&self, _span: &span::Attributes<'_>) -> span::Id {
            span::Id::from_u64(1)
        }

        fn record(&self, _span: &span::Id, _values: &span::Record<'_>) {}

        fn record_follows_from(&self, _span: &span::Id, _follows: &span::Id) {}

        fn enter(&self, _span: &span::Id) {}

        fn exit(&self, _span: &span::Id) {}
    }

    #[test]
    fn a_task_that_panics_is_logged_and_forgotten_and_the_next_one_runs() -> anyhow::Result<()> {
        let (woken, wakes) = mpsc::channel();
        let config = AppConfig {
            accessibility: false,
            ..AppConfig::default()
        };
        let mut ui = Ui::new(component(|_| widgets::text("Loading")));
        let mut bridges = Bridges::default();
        bridges.start(&config, &mut ui, &|| {
            let woken = woken.clone();
            Box::new(move || {
                let _ = woken.send(());
            })
        });
        let (log, errors) = mpsc::channel();
        let (done, outputs) = mpsc::channel();

        let never_done = done.clone();
        ui.cx().spawn(
            async { panic!("the task failed") },
            move |_, output: i32| {
                let _ = never_done.send(output);
            },
        );
        wakes.recv_timeout(PATIENCE)?;
        tracing::subscriber::with_default(ErrorLog(log), || bridges.poll(&mut ui));
        assert_eq!(ui.pending_tasks(), 0);
        let errors: Vec<String> = errors.try_iter().collect();
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].starts_with("CUI0409"), "{errors:?}");
        assert!(errors[0].contains("the task failed"), "{errors:?}");

        ui.cx().spawn(async { 7 }, move |_, output| {
            let _ = done.send(output);
        });
        wakes.recv_timeout(PATIENCE)?;
        bridges.poll(&mut ui);
        assert_eq!(outputs.try_iter().collect::<Vec<_>>(), vec![7]);
        Ok(())
    }
}
