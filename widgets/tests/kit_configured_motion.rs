#![cfg(target_os = "linux")]
use std::{
    any::Any, env, error::Error, fs, io, path::PathBuf, process::Command, sync::mpsc,
    time::Duration,
};

use crowntest::TestApp;
use motion::MotionPolicy;
use view::{TaskExecutor, TaskFuture, TaskId, component};
use widgets::{
    kit::{provide_configured_motion, provide_configured_theme},
    text,
};

const CONFIG_DIR: &str = "CROWN_CONFIG_DIR";
/// Marks the process that a test starts to run its body with a config folder of its own.
const CHILD: &str = "CROWNUI_CONFIGURED_MOTION_CHILD";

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
    fn new() -> io::Result<Self> {
        let directory = env::temp_dir().join(format!("crownui-motion-{}", std::process::id()));
        fs::create_dir_all(&directory)?;
        Ok(Self(directory))
    }
}

impl Drop for ConfigDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn write_profile(profile: &str) -> Result<(), Box<dyn Error>> {
    let directory = PathBuf::from(env::var(CONFIG_DIR)?);
    fs::write(
        directory.join("appearance.ron"),
        format!("(animations: {profile})"),
    )?;
    Ok(())
}

fn policy_of(app: &mut TestApp) -> MotionPolicy {
    let policy = app.ui().cx().motion_policy();
    policy.get(app.ui().cx())
}

fn follows_the_profile(provide: fn(&mut view::Cx)) -> Result<(), Box<dyn Error>> {
    write_profile("Snappy")?;
    let mut app = TestApp::new(component(move |cx| {
        provide(cx);
        text("moving")
    }));
    assert_eq!(policy_of(&mut app), MotionPolicy::Snappy);

    let (completions, arriving) = mpsc::channel();
    app.ui()
        .set_task_executor(Box::new(ForwardingExecutor(completions)));
    for (profile, expected) in [
        ("None", MotionPolicy::None),
        ("Smooth", MotionPolicy::Smooth),
        ("Standard", MotionPolicy::Standard),
    ] {
        write_profile(profile)?;
        let (id, output) = arriving.recv_timeout(Duration::from_secs(10))?;
        app.ui().complete_task(id, output);
        app.settle();
        assert_eq!(policy_of(&mut app), expected);
    }
    Ok(())
}

#[test]
fn a_window_follows_the_animation_profile_with_or_without_the_configured_theme()
-> Result<(), Box<dyn Error>> {
    match env::var(CHILD).as_deref() {
        Ok("theme") => {
            return follows_the_profile(|cx| {
                provide_configured_theme(cx);
            });
        }
        Ok("motion") => {
            return follows_the_profile(|cx| {
                provide_configured_motion(cx);
            });
        }
        _ => {}
    }
    for provider in ["theme", "motion"] {
        let config = ConfigDir::new()?;
        let child = Command::new(env::current_exe()?)
            .env(CHILD, provider)
            .env(CONFIG_DIR, &config.0)
            .status()?;
        assert!(child.success(), "the {provider} provider failed");
    }
    Ok(())
}
