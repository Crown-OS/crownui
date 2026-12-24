use std::collections::HashSet;

use crowntest::{Role, TestApp, role};
use view::{component, for_each};
use widgets::{button, hstack, text, vstack};

#[test]
fn a_semantic_node_has_the_component_path_of_its_element() {
    let mut app = TestApp::new(component(|cx| {
        let keyed = cx.signal(vec![10_u32, 20, 30]);
        vstack((
            text("Title"),
            hstack((button("Open"), button("Close"))),
            vstack(for_each(
                keyed,
                |key| *key,
                |_, _| hstack((text("Keyed"), button("Remove"))),
            )),
        ))
    }));
    let close = app.find(role(Role::Button).name("Close"));
    assert_eq!(close.path, "stack > stack[1] > button[1]");

    let tree = app.ui().cx().tree();
    let element_paths: HashSet<String> = tree.iter().map(|(id, _)| tree.path(id)).collect();
    let semantic_paths: Vec<String> = app
        .ui()
        .semantic_tree()
        .iter()
        .filter(|node| node.role != Role::Window)
        .map(|node| node.path.clone())
        .collect();
    let distinct: HashSet<&String> = semantic_paths.iter().collect();
    assert_eq!(distinct.len(), semantic_paths.len(), "{semantic_paths:?}");
    for path in &semantic_paths {
        assert!(element_paths.contains(path), "{path}");
    }
}
