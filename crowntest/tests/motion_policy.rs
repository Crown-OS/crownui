use crowntest::{Role, TestApp, role};
use geometry::rgb;
use motion::{Curve, MotionPolicy, Spring};
use view::{Element, Listeners, Styled, bind, component, show};
use widgets::{StackKind, button, vstack};

const FRAME_MILLIS: u64 = 16;
const MARKER: &str = "#ff0000";

fn marker() -> Element<StackKind<()>> {
    vstack(()).size(16.0).bg(rgb(0xff0000))
}

/// A marker that slides 100 pixels when the button is pressed.
fn sliding(policy: MotionPolicy) -> TestApp {
    let mut app = TestApp::new(component(|cx| {
        let away = cx.signal(false);
        vstack((
            button("Move").on_click(move |cx, _| away.set(cx, true)),
            marker()
                .translate_x(bind(
                    move |runtime| if away.get(runtime) { 100.0 } else { 0.0 },
                ))
                .transition(Spring::smooth()),
        ))
    }));
    app.set_motion_policy(policy);
    app
}

/// A marker that fades in when the button is pressed and out when it is pressed again.
fn appearing(policy: MotionPolicy, look: impl Fn() -> Element<StackKind<()>> + 'static) -> TestApp {
    let mut app = TestApp::new(component(move |cx| {
        let shown = cx.signal(false);
        vstack((
            button("Flip").on_click(move |cx, _| shown.update(cx, |shown| *shown = !*shown)),
            show(shown, look, || vstack(())),
        ))
    }));
    app.set_motion_policy(policy);
    app
}

fn fading() -> Element<StackKind<()>> {
    marker()
        .enter(|style| style.opacity(0.0))
        .exit(|style| style.opacity(0.0))
        .transition(Spring::smooth())
}

fn turning() -> Element<StackKind<()>> {
    marker()
        .rotate(360.0)
        .enter(|style| style.rotate(0.0))
        .transition(Curve::linear(1000).repeating())
}

fn press(app: &mut TestApp, name: &str) {
    app.click(role(Role::Button).name(name));
}

fn frames_until_rest(app: &mut TestApp) -> usize {
    (0..500)
        .find(|_| {
            app.advance_ms(FRAME_MILLIS);
            !app.is_animating()
        })
        .unwrap_or(usize::MAX)
}

#[test]
fn without_motion_a_change_lands_in_the_frame_that_makes_it() {
    let mut app = sliding(MotionPolicy::None);
    press(&mut app, "Move");
    assert!(!app.is_animating());
    let landed = app.frame_snapshot();
    assert_eq!(landed, app.advance_ms(1000).frame_snapshot());

    let mut moving = sliding(MotionPolicy::Standard);
    press(&mut moving, "Move");
    assert!(moving.is_animating());
    assert_eq!(landed, moving.advance_ms(3000).frame_snapshot());
}

#[test]
fn the_profiles_settle_in_order() {
    let [snappy, standard, smooth] = [
        MotionPolicy::Snappy,
        MotionPolicy::Standard,
        MotionPolicy::Smooth,
    ]
    .map(|policy| {
        let mut app = sliding(policy);
        press(&mut app, "Move");
        frames_until_rest(&mut app)
    });
    assert!(snappy < standard, "{snappy} < {standard}");
    assert!(standard < smooth, "{standard} < {smooth}");
}

#[test]
fn without_motion_nodes_appear_whole_and_leave_at_once() {
    let mut app = appearing(MotionPolicy::None, fading);
    press(&mut app, "Flip");
    assert!(!app.is_animating());
    let shown = app.frame_snapshot();
    assert!(shown.contains(MARKER));
    assert!(!shown.contains("opacity"), "{shown}");
    press(&mut app, "Flip");
    assert!(!app.is_animating());
    assert!(!app.frame_snapshot().contains(MARKER));
}

#[test]
fn turning_motion_off_lands_a_change_that_is_under_way() {
    let mut app = sliding(MotionPolicy::Standard);
    press(&mut app, "Move");
    app.advance_ms(FRAME_MILLIS * 3);
    assert!(app.is_animating());
    app.set_motion_policy(MotionPolicy::None);
    assert!(!app.is_animating());
    assert_eq!(app.frame_snapshot(), sliding_at_rest().frame_snapshot());
}

fn sliding_at_rest() -> TestApp {
    let mut app = sliding(MotionPolicy::None);
    press(&mut app, "Move");
    app
}

#[test]
fn turning_motion_off_removes_a_node_that_was_playing_its_exit() {
    let mut app = appearing(MotionPolicy::Standard, fading);
    press(&mut app, "Flip");
    app.advance_ms(3000);
    press(&mut app, "Flip");
    app.advance_ms(FRAME_MILLIS);
    assert!(app.frame_snapshot().contains(MARKER));
    app.set_motion_policy(MotionPolicy::None);
    assert!(!app.is_animating());
    assert!(!app.frame_snapshot().contains(MARKER));
}

#[test]
fn an_endless_turn_rests_without_motion_and_starts_again_with_it() {
    let mut app = appearing(MotionPolicy::Standard, turning);
    press(&mut app, "Flip");
    assert!(app.advance_ms(5000).is_animating());

    app.set_motion_policy(MotionPolicy::None);
    assert!(!app.is_animating());
    let resting = app.frame_snapshot();
    assert_eq!(resting, app.advance_ms(300).frame_snapshot());

    app.set_motion_policy(MotionPolicy::Smooth);
    assert!(app.is_animating());
    assert_ne!(resting, app.advance_ms(300).frame_snapshot());
}

#[test]
fn an_endless_turn_mounted_without_motion_starts_once_motion_is_back() {
    let mut app = appearing(MotionPolicy::None, turning);
    press(&mut app, "Flip");
    assert!(!app.is_animating());
    app.set_motion_policy(MotionPolicy::Standard);
    assert!(app.is_animating());
}

#[test]
fn an_explicit_animation_follows_the_policy_too() {
    let mut app = TestApp::new(component(|cx| {
        let wide = cx.signal(false);
        vstack((
            button("Widen").on_click(move |cx, _| {
                cx.with_animation(Spring::bouncy(), |cx| wide.set(cx, true));
            }),
            marker().w(bind(
                move |runtime| if wide.get(runtime) { 300.0 } else { 16.0 },
            )),
        ))
    }));
    app.set_motion_policy(MotionPolicy::None);
    press(&mut app, "Widen");
    assert!(!app.is_animating());
}

#[test]
fn a_component_sets_the_policy_through_its_context() {
    let mut app = TestApp::new(component(|cx| {
        let policy = cx.motion_policy();
        vstack((
            button("Calm").on_click(move |cx, _| policy.set(cx, MotionPolicy::None)),
            turning(),
        ))
    }));
    assert!(app.is_animating());
    press(&mut app, "Calm");
    assert!(!app.is_animating());
}
