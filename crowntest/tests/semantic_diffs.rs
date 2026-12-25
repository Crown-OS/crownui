use std::sync::mpsc::channel;

use crowntest::{Role, TestApp, role};
use geometry::{Point, Vector};
use semantics::SemanticTree;
use view::{Styled, component};
use widgets::{button, scroll_view, text, vstack};

#[test]
fn diffs_add_up_to_the_tree_whatever_happened_between_them() {
    let (sender, signals) = channel();
    let mut app = TestApp::with_size(
        component(move |cx| {
            let title = cx.signal(String::from("Inbox"));
            let _ = sender.send(title);
            let rows: Vec<_> = (0..30)
                .map(|row| button(format!("Row {row}")).h(20.0))
                .collect();
            vstack((text(title), scroll_view(vstack(rows)).h(100.0)))
        }),
        200.0,
        200.0,
    );
    let mut mirror = SemanticTree::new();
    let mut follow = |app: &mut TestApp| {
        if let Some(diff) = app.ui().take_semantic_diff() {
            mirror.apply(&diff);
        }
        assert_eq!(&mirror, app.ui().semantic_tree());
    };
    follow(&mut app);
    for title in signals.try_iter() {
        app.finger_scroll(Point::new(20.0, 60.0), Vector::new(0.0, 40.0), 1);
        assert!(app.exists(role(Role::Button).name("Row 0")));
        title.set(app.ui().cx(), String::from("Sent"));
        app.advance_ms(20);
        assert!(app.exists(role(Role::Text).name("Sent")));
        app.focus(role(Role::Button).name("Row 5"));
        follow(&mut app);
        assert!(app.ui().take_semantic_diff().is_none());
    }
}
