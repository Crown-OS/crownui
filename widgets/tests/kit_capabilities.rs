use crowntest::{Role, TestApp, role, text as text_query};
use semantics::{ActionKind, Query};
use view::{ActionError, Listeners, Semantic, Styled, bind, component};
use widgets::{
    kit::{
        SliderOptions, Theme, button, dialog, icons, popup_menu, popup_menu_item, provide_theme,
        select, slider,
    },
    scroll_view, text, vstack,
};

fn controls() -> TestApp {
    TestApp::new(component(|cx| {
        provide_theme(cx, Theme::dark());
        let options = cx.signal(vec!["Slow".to_owned(), "Fast".to_owned()]);
        vstack((
            slider(cx.signal(50.0)).range(0.0, 100.0).label("Volume"),
            slider(cx.signal(50.0))
                .range(0.0, 100.0)
                .label("Locked")
                .disabled(true),
            select(options, cx.signal(Some(0))).label("Speed"),
            popup_menu(icons::SETTINGS, "More", [popup_menu_item("Forget", |_| {})]),
        ))
    }))
}

fn perform(app: &mut TestApp, query: Query, capability: ActionKind) -> Result<(), ActionError> {
    let id = app.find(query).id;
    let performed = app.ui().perform_capability(id, capability);
    app.settle();
    performed
}

fn volume() -> Query {
    role(Role::Slider).name("Volume")
}

#[test]
fn assistive_technology_steps_a_slider_without_moving_focus() {
    let mut app = controls();
    app.focus(role(Role::ComboBox));
    assert_eq!(perform(&mut app, volume(), ActionKind::Increment), Ok(()));
    assert_eq!(app.find(volume()).value.as_deref(), Some("51"));
    for _ in 0..2 {
        assert_eq!(perform(&mut app, volume(), ActionKind::Decrement), Ok(()));
    }
    assert_eq!(app.find(volume()).value.as_deref(), Some("49"));
    assert!(app.find(role(Role::ComboBox)).states.focused);
}

#[test]
fn a_disabled_slider_refuses_a_step() {
    let mut app = controls();
    let locked = role(Role::Slider).name("Locked");
    assert!(matches!(
        perform(&mut app, locked.clone(), ActionKind::Increment),
        Err(ActionError::Disabled(_))
    ));
    let locked = app.find(locked);
    assert_eq!(locked.value.as_deref(), Some("50"));
    assert!(!locked.supports(ActionKind::Increment));
}

#[test]
fn a_step_is_a_whole_key_stroke_that_only_the_slider_hears() {
    let mut app = TestApp::new(component(|cx| {
        provide_theme(cx, Theme::dark());
        let (value, around, released) = (cx.signal(50.0), cx.signal(0), cx.signal(0));
        vstack((
            slider(value)
                .range(0.0, 100.0)
                .on_key_up(move |cx, _| released.update(cx, |count| *count += 1)),
            text(bind(move |runtime| {
                format!(
                    "{} released, {} around",
                    released.get(runtime),
                    around.get(runtime)
                )
            })),
        ))
        .on_key_down(move |cx, _| around.update(cx, |count| *count += 1))
    }));
    let step = perform(&mut app, role(Role::Slider), ActionKind::Increment);
    assert_eq!(step, Ok(()));
    assert!(app.exists(text_query("1 released, 0 around")));
}

#[test]
fn a_slider_behind_an_open_dialog_refuses_a_step() {
    let mut app = TestApp::new(component(|cx| {
        provide_theme(cx, Theme::dark());
        let open = cx.signal(true);
        vstack((
            slider(cx.signal(0.5)).label("Volume"),
            dialog(open, || text("Busy")),
        ))
    }));
    assert!(matches!(
        perform(&mut app, volume(), ActionKind::Increment),
        Err(ActionError::Disabled(_))
    ));
    assert_eq!(app.find(volume()).value.as_deref(), Some("0.5"));
}

#[test]
fn a_repeated_expand_leaves_an_open_control_open() {
    for disclosure in [role(Role::ComboBox), role(Role::Button).name("More")] {
        let mut app = controls();
        let id = app.find(disclosure.clone()).id;
        assert_eq!(app.ui().perform_capability(id, ActionKind::Expand), Ok(()));
        for _ in 0..2 {
            assert!(matches!(
                app.ui().perform_capability(id, ActionKind::Expand),
                Err(ActionError::Unsupported { .. })
            ));
        }
        app.settle();
        assert_eq!(app.find(disclosure).states.expanded, Some(true));
    }
}

#[test]
fn only_a_row_in_front_of_the_open_dialog_scrolls_into_view() {
    let mut app = TestApp::new(component(|cx| {
        provide_theme(cx, Theme::dark());
        let open = cx.signal(false);
        vstack((
            button("Open").on_click(move |cx, _| open.set(cx, true)),
            scroll_view(vstack((vstack(()).h(300.0).shrink(0.0), text("Far away")))).h(100.0),
            dialog(open, || text("Busy")),
        ))
    }));
    let far = app.find(text_query("Far away"));
    app.click(role(Role::Button).name("Open")).settle();
    assert!(matches!(
        app.ui().scroll_into_view(far.id),
        Err(ActionError::Disabled(_))
    ));
    app.press_key("Escape").settle();
    assert_eq!(app.find(text_query("Far away")).bounds, far.bounds);
    assert_eq!(app.ui().scroll_into_view(far.id), Ok(()));
    app.settle();
    assert!(app.find(text_query("Far away")).bounds.min_y() < far.bounds.min_y());
}

#[test]
fn a_combo_box_and_a_menu_button_expand_and_collapse() {
    let mut app = controls();
    for disclosure in [role(Role::ComboBox), role(Role::Button).name("More")] {
        let closed = app.find(disclosure.clone());
        assert_eq!(closed.states.expanded, Some(false));
        assert!(closed.supports(ActionKind::Expand));
        assert!(!closed.supports(ActionKind::Collapse));

        assert_eq!(
            perform(&mut app, disclosure.clone(), ActionKind::Expand),
            Ok(())
        );
        assert_eq!(app.find(disclosure.clone()).states.expanded, Some(true));
        assert!(matches!(
            perform(&mut app, disclosure.clone(), ActionKind::Expand),
            Err(ActionError::Unsupported { .. })
        ));

        assert_eq!(
            perform(&mut app, disclosure.clone(), ActionKind::Collapse),
            Ok(())
        );
        assert_eq!(app.find(disclosure).states.expanded, Some(false));
    }
}
