use crowntest::{Role, TestApp, role};
use view::{Listeners, Styled, bind, component};
use widgets::{button, text, vstack};

/// The frame drawn after a click sets the padding of a text in a box of fixed size to `padding`.
fn frame_after_click(initial: f32, padding: f32) -> String {
    let mut app = TestApp::new(component(move |cx| {
        let inset = cx.signal(initial);
        vstack((
            text("one two three four five six")
                .w(300.0)
                .h(200.0)
                .p(bind(move |runtime| inset.get(runtime))),
            button("pad").on_click(move |cx, _| inset.set(cx, padding)),
        ))
    }));
    app.click(role(Role::Button).name("pad"));
    app.settle();
    app.frame_snapshot()
}

#[test]
fn a_text_moves_when_the_padding_of_its_fixed_box_changes() {
    assert_eq!(frame_after_click(0.0, 10.0), frame_after_click(10.0, 10.0));
}
