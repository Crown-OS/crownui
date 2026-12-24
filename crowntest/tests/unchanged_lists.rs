use std::sync::mpsc;

use crowntest::TestApp;
use view::{bind, component, for_each};
use widgets::text;

#[test]
fn a_list_set_to_equal_items_is_not_laid_out_again() {
    let (sender, receiver) = mpsc::channel();
    let mut app = TestApp::new(component(move |cx| {
        let items = cx.signal((0..100).collect::<Vec<u32>>());
        let _ = sender.send(items);
        for_each(
            items,
            |item| *item,
            |_, item| text(bind(move |runtime| format!("Row {}", item.get(runtime)))),
        )
    }));
    let Ok(items) = receiver.recv() else {
        panic!("the first build sends the list");
    };
    app.settle();
    app.ui().take_counters();
    items.update(app.ui().cx(), |_| ());
    app.settle();
    assert_eq!(app.ui().take_counters().layout_passes, 0);
}
