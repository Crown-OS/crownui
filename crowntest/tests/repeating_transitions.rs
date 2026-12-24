use crowntest::{Role, TestApp, role};
use geometry::rgb;
use motion::Curve;
use view::{Listeners, Styled, View, bind, component, show};
use widgets::{button, hstack, vstack};

const TURN_MILLIS: u64 = 1000;

fn turning_marker() -> impl View {
    vstack(())
        .size(16.0)
        .bg(rgb(0xff0000))
        .rotate(360.0)
        .enter(|style| style.rotate(0.0))
        .exit(|style| style.opacity(0.0))
        .transition(Curve::linear(TURN_MILLIS).repeating())
}

#[test]
fn a_node_that_turns_forever_goes_to_its_new_place_and_stays_there() {
    let mut app = TestApp::new(component(|cx| {
        let width = cx.signal(20.0_f32);
        vstack((
            button("Grow").on_click(move |cx, _| width.set(cx, 100.0)),
            hstack((
                vstack(())
                    .w(bind(move |runtime| width.get(runtime)))
                    .h(10.0),
                turning_marker(),
            )),
        ))
    }));
    app.click(role(Role::Button).name("Grow"));
    let quarter = app.advance_ms(TURN_MILLIS / 4).frame_snapshot();
    app.advance_ms(TURN_MILLIS / 2);
    assert_eq!(turned_about(&quarter), turned_about(&app.frame_snapshot()));
}

/// The centre of the marker, which a quarter and three quarters of a turn share.
fn turned_about(frame: &str) -> Option<(i32, i32)> {
    let matrix = frame
        .lines()
        .take_while(|line| !line.contains("#ff0000"))
        .filter_map(|line| line.split_once("transform [")?.1.strip_suffix(']'))
        .last()?;
    let parts: Vec<f32> = matrix
        .split(", ")
        .filter_map(|part| part.parse().ok())
        .collect();
    let [a, b, c, d, x, y] = parts[..] else {
        return None;
    };
    let centre =
        |along: f32, across: f32, offset: f32| ((along + across) * 8.0 + offset).round() as i32;
    Some((centre(a, c, x), centre(b, d, y)))
}

#[test]
fn a_removed_node_that_turns_forever_fades_out_once() {
    let mut app = TestApp::new(component(|cx| {
        let busy = cx.signal(true);
        vstack((
            button("Done").on_click(move |cx, _| busy.set(cx, false)),
            show(busy, turning_marker, || vstack(())),
        ))
    }));
    app.click(role(Role::Button).name("Done"));
    app.advance_ms(3 * TURN_MILLIS);
    assert!(!app.is_animating());
    assert!(!app.frame_snapshot().contains("#ff0000"));
}
