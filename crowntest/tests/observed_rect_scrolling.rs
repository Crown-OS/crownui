use crowntest::{Role, TestApp, role};
use reactive::Signal;
use view::{Cx, NodeId, Styled, View, bind, component};
use widgets::{hstack, scroll_view, text, vstack};

struct ReportTop<V> {
    view: V,
    top: Signal<f32>,
}

impl<V: View> View for ReportTop<V> {
    fn build(self, cx: &mut Cx) -> NodeId {
        let node = self.view.build(cx);
        let (rect, top) = (cx.observe_rect(node), self.top);
        cx.effect(move |runtime| {
            let y = rect.get(runtime).min_y();
            top.set(runtime, y);
        });
        node
    }
}

#[test]
fn an_observed_rect_follows_its_node_when_a_scroll_view_scrolls() {
    let mut app = TestApp::with_size(
        component(|cx| {
            let top = cx.signal(0.0_f32);
            hstack((
                scroll_view(vstack((
                    vstack(()).h(100.0),
                    ReportTop {
                        view: text("anchor").h(20.0),
                        top,
                    },
                    vstack(()).h(500.0),
                )))
                .h(200.0)
                .w(100.0),
                text(bind(move |runtime| format!("top {}", top.get(runtime)))),
            ))
        }),
        300.0,
        200.0,
    );
    assert_eq!(app.text_of(role(Role::Text).text("top")), "top 100");
    app.scroll(role(Role::Text).text("anchor"), 40.0);
    assert_eq!(app.text_of(role(Role::Text).text("top")), "top 60");
}
