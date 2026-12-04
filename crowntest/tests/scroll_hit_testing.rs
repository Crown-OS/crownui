use crowntest::{TestApp, role};
use geometry::Vector;
use input::{WheelDelta, WheelSource};
use semantics::Role;
use view::{Listeners, Semantic, Styled, bind, component};
use widgets::{button, scroll_view, text, vstack};

const ROW_HEIGHT: f32 = 20.0;
const VIEWPORT_HEIGHT: f32 = 100.0;

/// Fifty button rows in a five-row-tall scroll view; the text below reports the last row
/// clicked and the last row the pointer entered.
fn list_of_buttons() -> TestApp {
    TestApp::with_size(
        component(|cx| {
            let clicked = cx.signal(None::<usize>);
            let entered = cx.signal(None::<usize>);
            let rows: Vec<_> = (0..50)
                .map(|index| {
                    button(format!("Row {index}"))
                        .h(ROW_HEIGHT)
                        .on_click(move |cx, _| clicked.set(cx, Some(index)))
                        .on_pointer_enter(move |cx, _| entered.set(cx, Some(index)))
                })
                .collect();
            vstack((
                scroll_view(vstack(rows))
                    .h(VIEWPORT_HEIGHT)
                    .role(Role::ScrollView),
                text(bind(move |runtime| {
                    let report = |label: &str, value: Option<usize>| {
                        value
                            .map_or_else(|| format!("{label} none"), |row| format!("{label} {row}"))
                    };
                    format!(
                        "{} / {}",
                        report("clicked", clicked.get(runtime)),
                        report("entered", entered.get(runtime))
                    )
                })),
            ))
        }),
        300.0,
        200.0,
    )
}

#[test]
fn a_click_after_scrolling_lands_on_the_row_that_moved_under_the_pointer() {
    let mut app = list_of_buttons();
    app.pointer_down(50.0, 10.0).pointer_up(50.0, 10.0);
    assert_eq!(app.text_of(role(Role::Text)), "clicked 0 / entered none");

    app.scroll(role(Role::ScrollView), 5.0 * ROW_HEIGHT);
    app.pointer_down(50.0, 10.0).pointer_up(50.0, 10.0);
    assert_eq!(app.text_of(role(Role::Text)), "clicked 5 / entered none");

    let bounds = app.find(role(Role::Button).name("Row 5")).bounds;
    assert!(
        bounds.min_y().abs() < 0.5,
        "the fifth row should sit at the top after scrolling five rows: {bounds:?}"
    );
}

#[test]
fn hovering_after_scrolling_follows_the_moved_rows() {
    let mut app = list_of_buttons();
    app.scroll(role(Role::ScrollView), 10.0 * ROW_HEIGHT);
    app.pointer_move(50.0, 30.0);
    assert_eq!(app.text_of(role(Role::Text)), "clicked none / entered 11");
}

/// Two hundred text rows in a tall scroll view, for wheel and touchpad scrolling.
fn tall_list(viewport_height: f32) -> TestApp {
    TestApp::with_size(
        component(move |_cx| {
            let rows: Vec<_> = (0..200)
                .map(|index| text(format!("Row {index}")).h(ROW_HEIGHT))
                .collect();
            scroll_view(vstack(rows))
                .h(viewport_height)
                .role(Role::ScrollView)
        }),
        300.0,
        viewport_height,
    )
}

fn top_row_offset(app: &mut TestApp) -> f32 {
    -app.find(role(Role::Text).name("Row 0")).bounds.min_y()
}

#[test]
fn a_wheel_notch_scrolls_a_step_that_grows_with_the_viewport() {
    let mut app = tall_list(600.0);
    app.wheel(
        150.0,
        300.0,
        WheelDelta::Lines(Vector::new(0.0, 1.0)),
        WheelSource::Wheel,
        false,
    );
    app.settle();
    // GTK's step, pow(page_size, 2/3): about 71 px of a 600 px viewport, not a fixed 40 px.
    let expected = 600.0_f32.powf(2.0 / 3.0);
    assert!(
        (top_row_offset(&mut app) - expected).abs() < 1.0,
        "one notch should scroll {expected} px, scrolled {}",
        top_row_offset(&mut app)
    );
}

#[test]
fn a_wheel_step_glides_instead_of_jumping() {
    let mut app = tall_list(600.0);
    app.wheel(
        150.0,
        300.0,
        WheelDelta::Lines(Vector::new(0.0, 1.0)),
        WheelSource::Wheel,
        false,
    );
    app.advance_ms(20);
    let partway = top_row_offset(&mut app);
    let expected = 600.0_f32.powf(2.0 / 3.0);
    assert!(
        partway > 0.5 && partway < expected,
        "the step should animate, at {partway} of {expected} after 20 ms"
    );
    app.settle();
    assert!((top_row_offset(&mut app) - expected).abs() < 1.0);
}

#[test]
fn touchpad_deltas_scroll_faster_than_the_fingers_and_stop_without_a_fling() {
    let mut app = tall_list(600.0);
    app.wheel(
        150.0,
        300.0,
        WheelDelta::Pixels(Vector::new(0.0, 10.0)),
        WheelSource::Finger,
        false,
    );
    assert!(
        (top_row_offset(&mut app) - 20.0).abs() < 0.5,
        "a 10 px finger delta should scroll 20 px, scrolled {}",
        top_row_offset(&mut app)
    );
    // The fingers rest, then lift: no fling.
    app.advance_ms(200);
    app.wheel(
        150.0,
        300.0,
        WheelDelta::Pixels(Vector::new(0.0, 0.0)),
        WheelSource::Finger,
        true,
    );
    app.settle();
    assert!((top_row_offset(&mut app) - 20.0).abs() < 0.5);
}

#[test]
fn lifting_the_fingers_with_speed_flings_the_content() {
    let mut app = tall_list(600.0);
    for _ in 0..5 {
        app.wheel(
            150.0,
            300.0,
            WheelDelta::Pixels(Vector::new(0.0, 10.0)),
            WheelSource::Finger,
            false,
        );
        app.advance_ms(16);
    }
    let dragged = top_row_offset(&mut app);
    app.wheel(
        150.0,
        300.0,
        WheelDelta::Pixels(Vector::new(0.0, 0.0)),
        WheelSource::Finger,
        true,
    );
    app.advance_ms(50);
    let flung = top_row_offset(&mut app);
    assert!(
        flung > dragged + 20.0,
        "the fling should carry the content past the dragged {dragged} px, at {flung}"
    );
    app.settle();
    let rest = top_row_offset(&mut app);
    assert!(
        rest > flung,
        "the fling should keep moving: {rest} > {flung}"
    );
    assert!(
        rest < 200.0 * ROW_HEIGHT - 600.0 + 1.0,
        "no overscroll: {rest}"
    );
    assert!(!app.is_animating());
}

#[test]
fn a_new_gesture_cancels_the_fling() {
    let mut app = tall_list(600.0);
    for _ in 0..5 {
        app.wheel(
            150.0,
            300.0,
            WheelDelta::Pixels(Vector::new(0.0, 10.0)),
            WheelSource::Finger,
            false,
        );
        app.advance_ms(16);
    }
    app.wheel(
        150.0,
        300.0,
        WheelDelta::Pixels(Vector::new(0.0, 0.0)),
        WheelSource::Finger,
        true,
    );
    app.advance_ms(30);
    let before = top_row_offset(&mut app);
    app.wheel(
        150.0,
        300.0,
        WheelDelta::Pixels(Vector::new(0.0, 5.0)),
        WheelSource::Finger,
        false,
    );
    let at_touch = top_row_offset(&mut app);
    app.advance_ms(150);
    assert!(
        (top_row_offset(&mut app) - at_touch).abs() < 0.5,
        "the new gesture should cancel the fling: {before} -> {at_touch}, then {}",
        top_row_offset(&mut app)
    );
}

#[test]
fn a_pointer_press_cancels_the_fling() {
    let mut app = tall_list(600.0);
    for _ in 0..5 {
        app.wheel(
            150.0,
            300.0,
            WheelDelta::Pixels(Vector::new(0.0, 10.0)),
            WheelSource::Finger,
            false,
        );
        app.advance_ms(16);
    }
    app.wheel(
        150.0,
        300.0,
        WheelDelta::Pixels(Vector::new(0.0, 0.0)),
        WheelSource::Finger,
        true,
    );
    app.advance_ms(30);
    let before = top_row_offset(&mut app);
    app.pointer_down(150.0, 300.0).pointer_up(150.0, 300.0);
    app.advance_ms(150);
    assert!(
        (top_row_offset(&mut app) - before).abs() < 0.5,
        "the press should cancel the fling: {before} -> {}",
        top_row_offset(&mut app)
    );
}

#[test]
fn a_wheel_gesture_never_flings() {
    let mut app = tall_list(600.0);
    for _ in 0..5 {
        app.wheel(
            150.0,
            300.0,
            WheelDelta::Lines(Vector::new(0.0, 1.0)),
            WheelSource::Wheel,
            false,
        );
        app.advance_ms(16);
    }
    app.settle();
    let expected = 5.0 * 600.0_f32.powf(2.0 / 3.0);
    assert!(
        (top_row_offset(&mut app) - expected).abs() < 1.0,
        "five notches should land exactly on the accumulated target {expected}, at {}",
        top_row_offset(&mut app)
    );
}
