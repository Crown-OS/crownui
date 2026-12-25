use crowntest::{Role, TestApp, role, text as text_query};
use geometry::{Point, Vector};
use input::{Key, KeyboardEvent, Modifiers, NamedKey, PhysicalKey};
use view::{Cx, Listeners, NodeId, Styled, View, component, show};
use widgets::{button, scroll_view, text, vstack};
use windowing::WindowEvent;

const WIDTH: f32 = 300.0;
const HEIGHT: f32 = 200.0;

fn rows(count: usize) -> Vec<impl View> {
    (0..count)
        .map(|row| button(format!("Row {row}")).h(20.0).shrink(0.0))
        .collect()
}

fn space(height: f32) -> impl View {
    vstack(()).h(height).shrink(0.0)
}

fn press_tab(app: &mut TestApp) {
    app.deliver(WindowEvent::KeyDown(KeyboardEvent {
        key: Key::Named(NamedKey::Tab),
        code: PhysicalKey(0),
        text: None,
        repeat: false,
        modifiers: Modifiers::NONE,
    }));
}

/// The top and bottom of a row in the window.
fn row(app: &mut TestApp, name: &str) -> (f32, f32) {
    let bounds = app.find(role(Role::Button).name(name)).bounds;
    (bounds.min_y(), bounds.max_y())
}

#[test]
fn tab_scrolls_the_focused_row_into_view() {
    let list = scroll_view(vstack(rows(20))).h(HEIGHT);
    let mut app = TestApp::with_size(list, WIDTH, HEIGHT);
    for _ in 0..15 {
        press_tab(&mut app);
    }
    assert_eq!(row(&mut app, "Row 14"), (180.0, 200.0));
}

#[test]
fn tab_scrolls_a_list_and_the_page_around_it() {
    let list = scroll_view(vstack(rows(10))).h(100.0).shrink(0.0);
    let page = scroll_view(vstack((space(300.0), list, space(300.0)))).h(HEIGHT);
    let mut app = TestApp::with_size(page, WIDTH, HEIGHT);
    for _ in 0..8 {
        press_tab(&mut app);
    }
    assert_eq!(row(&mut app, "Row 7"), (180.0, 200.0));
}

#[test]
fn focus_that_returns_with_the_window_does_not_scroll() {
    let list = scroll_view(vstack(rows(20))).h(HEIGHT);
    let mut app = TestApp::with_size(list, WIDTH, HEIGHT);
    press_tab(&mut app);
    app.finger_scroll(Point::new(50.0, 50.0), Vector::new(0.0, 100.0), 1);
    app.deliver(WindowEvent::Focused(false));
    app.deliver(WindowEvent::Focused(true));
    assert!(app.ui().focused_semantic_id().is_some());
    assert_eq!(row(&mut app, "Row 0"), (-100.0, -80.0));
}

struct FocusedOnMount<V>(V);

impl<V: View> View for FocusedOnMount<V> {
    fn build(self, cx: &mut Cx) -> NodeId {
        let node = self.0.build(cx);
        cx.request_focus(node);
        node
    }
}

#[test]
fn a_row_that_a_click_adds_and_focuses_is_scrolled_into_view() {
    let mut app = TestApp::with_size(
        component(|cx| {
            let added = cx.signal(false);
            let new_row = || FocusedOnMount(button("New row").h(20.0).shrink(0.0));
            vstack((
                button("Add")
                    .h(40.0)
                    .on_click(move |cx, _| added.set(cx, true)),
                scroll_view(vstack((
                    space(400.0),
                    show(added, new_row, || text("Nothing added")),
                )))
                .h(160.0),
            ))
        }),
        WIDTH,
        HEIGHT,
    );
    assert!(app.exists(text_query("Nothing added")));
    app.click(role(Role::Button).name("Add"));
    assert_eq!(row(&mut app, "New row"), (180.0, 200.0));
}
