use std::sync::mpsc;

use crowntest::{Role, TestApp, role};
use reactive::Signal;
use view::{AnyView, View, bind, component, for_each};
use widgets::{lazy_vstack, text};

fn label(item: Signal<i32>) -> impl View {
    text(bind(move |runtime| format!("Row {}", item.get(runtime))))
}

fn assert_repeated_rows_unmount(list: impl FnOnce(Signal<Vec<i32>>) -> AnyView + 'static) {
    let (sender, receiver) = mpsc::channel();
    let mut app = TestApp::new(component(move |cx| {
        let items = cx.signal(vec![1, 1, 1, 2]);
        let _ = sender.send(items);
        list(items)
    }));
    let Ok(items) = receiver.recv() else {
        panic!("the first build sends the list");
    };
    app.settle();
    let mounted = (app.ui().inspect_signals(), app.ui().node_count());
    for _ in 0..50 {
        items.update(app.ui().cx(), |_| ());
        app.settle();
    }
    assert_eq!((app.ui().inspect_signals(), app.ui().node_count()), mounted);
    items.set(app.ui().cx(), Vec::new());
    app.settle();
    assert_eq!(app.count(role(Role::Text)), 0);
}

#[test]
fn rows_with_a_repeated_key_unmount_when_a_list_changes() {
    assert_repeated_rows_unmount(|items| {
        for_each(items, |item| *item, |_, item| label(item)).boxed()
    });
}

#[test]
fn rows_with_a_repeated_key_unmount_when_a_lazy_list_changes() {
    assert_repeated_rows_unmount(|items| {
        lazy_vstack(items, |item| *item, 20.0, |_, item| label(item)).boxed()
    });
}
