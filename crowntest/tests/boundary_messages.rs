use crowntest::{Role, TestApp, role};
use reactive::Signal;
use view::{Listeners, View, bind, component, error_boundary, keyed, show};
use widgets::{button, text, vstack};

/// A text that reads a memo which panics on its first run, so the read panics too.
fn broken_text(problem: String) -> impl View {
    component(move |cx| {
        let broken = cx.memo(move |_| -> String { panic!("{problem}") });
        text(bind(move |runtime| broken.get(runtime)))
    })
}

fn panel(is_open: Signal<bool>, problem: String) -> impl View {
    show(
        is_open,
        move || broken_text(problem.clone()),
        || text("Closed"),
    )
}

#[test]
fn the_fallback_gets_the_first_of_several_panics() {
    let mut app = TestApp::new(component(|cx| {
        let is_open = cx.signal(false);
        vstack((
            button("Open").on_click(move |cx, _| is_open.set(cx, true)),
            error_boundary(
                move || panel(is_open, "bad input".to_owned()),
                |message| text(format!("Failed: {message}")),
            ),
        ))
    }));
    app.click(role(Role::Button).name("Open"));
    let tree = app.semantics_snapshot();
    assert!(tree.contains("Failed: bad input"), "{tree}");
}

#[test]
fn a_retried_boundary_shows_the_panic_of_its_own_attempt() {
    let mut app = TestApp::new(component(|cx| {
        let is_open = cx.signal(false);
        let attempt = cx.signal(1);
        vstack((
            button("Open").on_click(move |cx, _| is_open.set(cx, true)),
            button("Retry").on_click(move |cx, _| {
                is_open.set(cx, false);
                attempt.update(cx, |attempt| *attempt += 1);
            }),
            keyed(
                move |runtime| attempt.get(runtime),
                move |_, attempt| {
                    error_boundary(
                        move || panel(is_open, format!("attempt {attempt}")),
                        |message| text(format!("Failed: {message}")),
                    )
                },
            ),
        ))
    }));
    for attempt in 1..=2 {
        app.click(role(Role::Button).name("Open"));
        let tree = app.semantics_snapshot();
        assert!(
            tree.contains(&format!("Failed: attempt {attempt}")),
            "{tree}"
        );
        app.click(role(Role::Button).name("Retry"));
        assert!(app.exists(role(Role::Text).name("Closed")));
    }
}
