#![cfg(target_os = "linux")]
use std::{any::Any, fs, path::PathBuf, sync::mpsc, time::Duration};

use crowntest::TestApp;
use reactive::Signal;
use view::{TaskExecutor, TaskFuture, TaskId, component};
use widgets::{
    kit::{ThemeMode, provide_configured_theme},
    text,
};

type Completion = (TaskId, Box<dyn Any + Send>);

struct ForwardingExecutor(mpsc::Sender<Completion>);

impl TaskExecutor for ForwardingExecutor {
    fn spawn(&mut self, id: TaskId, future: TaskFuture) {
        let completions = self.0.clone();
        std::thread::spawn(move || {
            if let Ok(runtime) = tokio::runtime::Builder::new_current_thread().build() {
                let _ = completions.send((id, runtime.block_on(future)));
            }
        });
    }

    fn cancel(&mut self, _id: TaskId) {}
}

struct ConfigDir(PathBuf);

impl ConfigDir {
    fn new() -> std::io::Result<Self> {
        let directory =
            std::env::temp_dir().join(format!("crownui-theme-edit-{}", std::process::id()));
        fs::create_dir_all(&directory)?;
        // SAFETY: this binary holds a single test, so no other thread reads the environment.
        unsafe { std::env::set_var("CROWN_CONFIG_DIR", &directory) };
        Ok(Self(directory))
    }

    fn write_appearance(&self, appearance: &str) -> std::io::Result<()> {
        fs::write(self.0.join("appearance.ron"), appearance)
    }
}

impl Drop for ConfigDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Hands the next config change to the app and says how often the theme has been read.
fn reads_after_next_change(
    app: &mut TestApp,
    completions: &mpsc::Receiver<Completion>,
    reads: Signal<u32>,
) -> Result<u32, mpsc::RecvTimeoutError> {
    let (id, output) = completions.recv_timeout(Duration::from_secs(10))?;
    app.ui().complete_task(id, output);
    app.settle();
    Ok(reads.get(app.ui().cx()))
}

#[test]
fn an_edit_no_theme_color_depends_on_restyles_nothing() {
    let config = ConfigDir::new().expect("create the config folder");
    config
        .write_appearance("(dark_mode: true, gaps_inner: 4)")
        .expect("write appearance.ron");
    let (built, handles) = mpsc::channel();
    let mut app = TestApp::new(component(move |cx| {
        let theme = provide_configured_theme(cx);
        let reads = cx.signal(0);
        cx.effect(move |runtime| {
            theme.with(runtime, |_| ());
            reads.update(runtime, |reads| *reads += 1);
        });
        let _ = built.send((theme, reads));
        text("themed")
    }));
    let (theme, reads) = handles.recv().expect("the app was built");
    let (completions, arriving) = mpsc::channel();
    app.ui()
        .set_task_executor(Box::new(ForwardingExecutor(completions)));

    config
        .write_appearance("(dark_mode: true, gaps_inner: 9)")
        .expect("write appearance.ron");
    assert_eq!(reads_after_next_change(&mut app, &arriving, reads), Ok(1));

    config
        .write_appearance("(dark_mode: false, gaps_inner: 9)")
        .expect("write appearance.ron");
    assert_eq!(reads_after_next_change(&mut app, &arriving, reads), Ok(2));
    assert_eq!(theme.get(app.ui().cx()).mode, ThemeMode::Light);
}
