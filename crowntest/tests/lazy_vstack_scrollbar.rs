use crowntest::TestApp;
use view::{Styled, bind, component};
use widgets::{lazy_vstack, text, vstack};

const ROW: f32 = 20.0;

#[test]
fn dragging_the_scrollbar_mounts_the_rows_it_scrolls_to() {
    let mut app = TestApp::with_size(
        component(|cx| {
            let rows = cx.signal((0..1000_usize).collect::<Vec<_>>());
            vstack(
                lazy_vstack(
                    rows,
                    |row| *row,
                    ROW,
                    |_, row| text(bind(move |runtime| format!("Row {}", row.get(runtime)))).h(ROW),
                )
                .h(200.0),
            )
        }),
        300.0,
        200.0,
    );
    app.pointer_move(294.0, 12.0).settle();
    app.pointer_down(294.0, 12.0)
        .pointer_move(294.0, 60.0)
        .pointer_move(294.0, 120.0)
        .pointer_up(294.0, 120.0)
        .settle();
    let layout = app.ui().inspect_layout();
    let in_view = layout
        .nodes
        .iter()
        .filter(|node| node.rect[3] == ROW && (0.0..200.0).contains(&node.rect[1]))
        .count();
    assert!(in_view >= 9, "{in_view} rows in view");
}
