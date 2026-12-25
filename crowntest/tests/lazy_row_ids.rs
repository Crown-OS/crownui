use crowntest::{Role, TestApp, role};
use geometry::{Point, Vector};
use semantics::SemanticId;
use view::{Styled, bind, component};
use widgets::{button, lazy_vstack};

const ROW_HEIGHT: f32 = 20.0;

fn thousand_rows() -> TestApp {
    TestApp::with_size(
        component(|cx| {
            let items = cx.signal((0..1000_u32).collect::<Vec<_>>());
            lazy_vstack(
                items,
                |item| *item,
                ROW_HEIGHT,
                |_, item| button(bind(move |runtime| format!("Row {}", item.get(runtime)))),
            )
            .h(200.0)
        }),
        200.0,
        200.0,
    )
}

fn scroll_rows(app: &mut TestApp, rows: f32) {
    app.finger_scroll(
        Point::new(20.0, 20.0),
        Vector::new(0.0, rows * ROW_HEIGHT),
        1,
    );
}

fn id_of(app: &mut TestApp, row: &str) -> SemanticId {
    app.find(role(Role::Button).name(row)).id
}

#[test]
fn a_semantic_id_keeps_naming_the_same_row() {
    let mut app = thousand_rows();
    let row_3 = id_of(&mut app, "Row 3");
    scroll_rows(&mut app, 20.0);
    let now = app.ui().semantic_tree().get(row_3).cloned();
    assert_eq!(now, None, "row 3 scrolled out of the list");
}

#[test]
fn a_row_that_stays_mounted_keeps_its_semantic_id() {
    let mut app = thousand_rows();
    let row_9 = id_of(&mut app, "Row 9");
    scroll_rows(&mut app, 6.0);
    assert!(!app.exists(role(Role::Button).name("Row 0")));
    assert_eq!(id_of(&mut app, "Row 9"), row_9);
}
