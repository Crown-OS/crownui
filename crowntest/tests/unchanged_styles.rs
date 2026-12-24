use crowntest::{Role, TestApp, role};
use view::{Listeners, Styled, bind, component};
use widgets::{button, hstack, text, vstack};

const ROWS: usize = 100;

#[test]
fn a_binding_that_yields_the_same_style_lays_nothing_out() {
    let mut app = TestApp::new(component(|cx| {
        let selected = cx.signal(0_usize);
        let rows: Vec<_> = (0..ROWS)
            .map(|index| {
                hstack(text(format!("Row {index}")).text_size(bind(move |runtime| {
                    if selected.get(runtime) == index {
                        16.0_f32
                    } else {
                        14.0
                    }
                })))
                .pl(bind(move |runtime| {
                    if selected.get(runtime) == index {
                        8.0_f32
                    } else {
                        0.0
                    }
                }))
            })
            .collect();
        vstack((
            button("next").on_click(move |cx, _| selected.set(cx, 1)),
            vstack(rows),
        ))
    }));
    app.settle();
    app.ui().take_counters();
    app.click(role(Role::Button).name("next"));
    let work = app.ui().take_counters();
    assert!(work.ops < 20, "{work:?}");
    assert!(work.layout_visits < 2 * ROWS as u32, "{work:?}");
}
