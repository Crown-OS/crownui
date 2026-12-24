use crowntest::{Role, TestApp, role};
use semantics::{SemanticTree, UiAction};
use view::{ActionError, Listeners, component, show};
use widgets::{button, text, vstack};

/// The ids of every node, and of every node that another one holds.
fn ids(tree: &SemanticTree) -> (Vec<u64>, Vec<u64>) {
    let nodes: Vec<_> = tree.iter().take(100).collect();
    (
        nodes.iter().map(|node| node.id.0).collect(),
        nodes
            .iter()
            .flat_map(|node| node.children.iter().map(|child| child.0))
            .collect(),
    )
}

#[test]
fn a_tree_read_before_the_next_frame_holds_what_was_just_mounted() -> Result<(), ActionError> {
    let mut app = TestApp::new(component(|cx| {
        let open = cx.signal(false);
        vstack((
            button("Open").on_click(move |cx, _| open.set(cx, true)),
            show(
                open,
                || vstack((text("Title"), button("Accept"))),
                || vstack(()),
            ),
        ))
    }));
    let open = app.find(role(Role::Button).name("Open")).id;
    app.ui().perform(open, &UiAction::Click)?;

    let (mut nodes, children) = ids(app.ui().semantic_tree());
    assert!(!children.contains(&0), "the window is inside itself");
    let count = nodes.len();
    nodes.sort_unstable();
    nodes.dedup();
    assert_eq!(nodes.len(), count, "two nodes have the same id");

    let before = app.ui().semantic_tree().to_string();
    assert!(before.contains("Accept"), "{before}");
    let accept = role(Role::Button).name("Accept");
    let early = accept.find_one(app.ui().semantic_tree());
    app.settle();
    assert_eq!(early, accept.find_one(app.ui().semantic_tree()));
    Ok(())
}
