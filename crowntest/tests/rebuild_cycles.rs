use crowntest::{Role, TestApp, role};
use view::{Listeners, component, keyed};
use widgets::{button, text, vstack};

#[test]
fn a_branch_that_retriggers_its_own_rebuild_does_not_hang_the_window() {
    let mut app = TestApp::new(component(|cx| {
        let step = cx.signal(0_u64);
        let presses = cx.signal(0);
        vstack((
            keyed(
                move |runtime| step.get(runtime),
                move |cx, value| {
                    step.set(cx, value + 1);
                    text("Step")
                },
            ),
            button("Press").on_click(move |cx, _| presses.update(cx, |presses| *presses += 1)),
            keyed(
                move |runtime| presses.get(runtime),
                |_, presses| text(format!("Pressed {presses}")),
            ),
        ))
    }));
    app.click(role(Role::Button).name("Press"));
    assert!(app.exists(role(Role::Text).name("Pressed 1")));
}
