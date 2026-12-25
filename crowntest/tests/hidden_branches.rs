use crowntest::{Role, TestApp, role};
use reactive::Signal;
use view::{Listeners, View, bind, component, error_boundary, for_each, keyed, show};
use widgets::{button, text, vstack};

fn clearing(content: impl FnOnce(Signal<Vec<String>>) -> view::AnyView + 'static) -> TestApp {
    let mut app = TestApp::new(component(move |cx| {
        let names = cx.signal(vec!["Ada".to_owned(), "Grace".to_owned()]);
        vstack((
            button("Clear").on_click(move |cx, _| names.set(cx, Vec::new())),
            error_boundary(
                move || content(names),
                |message| text(format!("Failed: {message}")),
            ),
            text("Below"),
        ))
    }));
    app.click(role(Role::Button).name("Clear"));
    app
}

fn first(names: Signal<Vec<String>>) -> impl View {
    text(bind(move |runtime| {
        names.with(runtime, |names| names[0].clone())
    }))
}

#[test]
fn a_shown_branch_unmounts_before_its_bindings_see_the_state_that_hides_it() {
    let mut app = clearing(|names| {
        show(
            bind(move |runtime| names.with(runtime, |names| !names.is_empty())),
            move || first(names),
            || text("Nobody"),
        )
        .boxed()
    });
    assert!(app.exists(role(Role::Text).name("Nobody")));
}

#[test]
fn a_nested_branch_never_checks_its_condition_after_the_outer_one_closed() {
    let mut app = clearing(|names| {
        show(
            bind(move |runtime| names.with(runtime, |names| !names.is_empty())),
            move || {
                keyed(
                    move |runtime| names.with(runtime, Vec::len),
                    move |_, _| {
                        show(
                            bind(move |runtime| names.with(runtime, |names| names[0] == "Ada")),
                            move || first(names),
                            || text("Somebody else"),
                        )
                    },
                )
            },
            || text("Nobody"),
        )
        .boxed()
    });
    assert!(app.exists(role(Role::Text).name("Nobody")));
}

#[test]
fn a_removed_row_unmounts_before_its_bindings_read_the_shorter_list() {
    let mut app = clearing(|names| {
        for_each(names, String::clone, move |cx, name| {
            let own = name.with_untracked(cx, String::clone);
            text(bind(move |runtime| {
                let position =
                    names.with(runtime, |names| names.iter().position(|name| *name == own));
                match position {
                    Some(position) => format!("{position}: {own}"),
                    None => panic!("{own} is not in the list"),
                }
            }))
        })
        .boxed()
    });
    let tree = app.semantics_snapshot();
    assert!(!tree.contains("Failed") && !tree.contains("Ada"), "{tree}");
}
