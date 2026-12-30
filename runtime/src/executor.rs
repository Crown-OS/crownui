use std::{any::Any, collections::HashMap};

use crossbeam_channel::Receiver;
use tokio::task::JoinError;
use view::{TaskExecutor, TaskFuture, TaskId};
use windowing::Waker;

enum TaskCommand {
    Spawn(TaskId, TaskFuture),
    Cancel(TaskId),
    Finished(TaskId),
}

/// A finished task's output, or its panic, waiting to be handled on the UI thread.
pub(crate) type TaskOutput = (TaskId, Result<Box<dyn Any + Send>, JoinError>);

/// Runs `cx.spawn` futures on a current-thread tokio runtime in its own thread.
///
/// Dropping the executor closes its command channel: the thread then drops every future it still
/// holds and ends. The thread is not joined, so a future that blocks inside `poll` cannot stall
/// the UI thread that closes the window.
pub(crate) struct TokioExecutor {
    commands: tokio::sync::mpsc::UnboundedSender<TaskCommand>,
}

impl TokioExecutor {
    /// Starts the runtime thread; finished outputs arrive on the returned receiver and `wake`
    /// is called after each one.
    pub(crate) fn start(wake: Waker) -> std::io::Result<(Self, Receiver<TaskOutput>)> {
        let (commands, mut incoming) = tokio::sync::mpsc::unbounded_channel::<TaskCommand>();
        let (outputs, finished) = crossbeam_channel::unbounded::<TaskOutput>();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        let loopback = commands.downgrade();
        std::thread::Builder::new()
            .name("crownui-tasks".into())
            .spawn(move || {
                runtime.block_on(async move {
                    let mut running: HashMap<TaskId, tokio::task::AbortHandle> = HashMap::new();
                    while let Some(command) = incoming.recv().await {
                        match command {
                            TaskCommand::Spawn(id, future) => {
                                let outputs = outputs.clone();
                                let loopback = loopback.clone();
                                let task = tokio::spawn(future);
                                running.insert(id, task.abort_handle());
                                tokio::spawn(async move {
                                    let output = task.await;
                                    if output.as_ref().is_err_and(JoinError::is_cancelled) {
                                        return;
                                    }
                                    let _ = outputs.send((id, output));
                                    if let Some(commands) = loopback.upgrade() {
                                        let _ = commands.send(TaskCommand::Finished(id));
                                    }
                                });
                            }
                            TaskCommand::Cancel(id) => {
                                if let Some(handle) = running.remove(&id) {
                                    handle.abort();
                                }
                            }
                            TaskCommand::Finished(id) => {
                                running.remove(&id);
                                wake();
                            }
                        }
                    }
                });
                runtime.shutdown_background();
            })?;
        Ok((Self { commands }, finished))
    }
}

impl TaskExecutor for TokioExecutor {
    fn spawn(&mut self, id: TaskId, future: TaskFuture) {
        let _ = self.commands.send(TaskCommand::Spawn(id, future));
    }

    fn cancel(&mut self, id: TaskId) {
        let _ = self.commands.send(TaskCommand::Cancel(id));
    }
}

#[cfg(test)]
mod tests {
    use std::{sync::mpsc, time::Duration};

    use super::*;

    const PATIENCE: Duration = Duration::from_secs(5);

    type TestExecutor = (TokioExecutor, Receiver<TaskOutput>, mpsc::Receiver<()>);

    fn start() -> std::io::Result<TestExecutor> {
        let (woken, wakes) = mpsc::channel();
        let wake = Box::new(move || {
            let _ = woken.send(());
        });
        let (executor, outputs) = TokioExecutor::start(wake)?;
        Ok((executor, outputs, wakes))
    }

    #[test]
    fn a_task_that_panics_wakes_the_window() -> std::io::Result<()> {
        let (mut executor, _outputs, wakes) = start()?;
        executor.spawn(TaskId(2), Box::pin(async { panic!("the task failed") }));
        assert!(
            wakes.recv_timeout(PATIENCE).is_ok(),
            "a panicking task never reports back"
        );
        Ok(())
    }

    #[test]
    fn a_cancelled_task_reports_nothing() -> std::io::Result<()> {
        let (mut executor, outputs, wakes) = start()?;
        executor.spawn(TaskId(1), Box::pin(std::future::pending()));
        executor.cancel(TaskId(1));
        executor.spawn(TaskId(2), Box::pin(async { Box::new(()) as _ }));
        assert!(wakes.recv_timeout(PATIENCE).is_ok());
        let reported: Vec<TaskId> = outputs.try_iter().map(|(id, _)| id).collect();
        assert_eq!(reported, vec![TaskId(2)]);
        Ok(())
    }
}
