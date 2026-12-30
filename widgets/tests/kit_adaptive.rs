use crowntest::{Role, TestApp, role, text as text_query};
use view::{ColorScheme, Listeners, Semantic, Styled, bind, component};
use widgets::{
    kit::{self, ControlStyle, SelectOptions, SelectPresentation, TextInputOptions, ToggleOptions},
    text, vstack,
};
use windowing::HostPlatform;

#[test]
fn automatic_uses_the_host_and_keeps_each_control_semantic() {
    for (host, expected, action_height, field_height, track_width) in [
        (HostPlatform::Crown, ControlStyle::Crown, 40.0, 34.0, 48.0),
        (HostPlatform::Linux, ControlStyle::Linux, 36.0, 34.0, 44.0),
        (
            HostPlatform::Windows,
            ControlStyle::Windows,
            32.0,
            32.0,
            40.0,
        ),
        (HostPlatform::Mac, ControlStyle::Mac, 28.0, 28.0, 38.0),
        (
            HostPlatform::Android,
            ControlStyle::Material,
            48.0,
            56.0,
            52.0,
        ),
    ] {
        let mut app = TestApp::new(component(move |cx| {
            cx.provide(host);
            assert_eq!(kit::use_control_style(cx).get(cx), expected);
            vstack((
                kit::button("Save"),
                kit::text_input(cx.signal(String::new())).placeholder("Name"),
                kit::select(cx.signal(vec!["Compact".into()]), cx.signal(Some(0))).label("Layout"),
                kit::toggle(cx.signal(false)).label("Sync"),
                kit::slider(cx.signal(0.5)),
                kit::icon_button(kit::icons::CHECK, "Confirm"),
            ))
        }));
        assert_eq!(
            app.find(role(Role::Button).name("Save")).bounds.size.height,
            action_height
        );
        assert_eq!(
            app.find(role(Role::TextField)).bounds.size.height,
            field_height
        );
        assert_eq!(
            app.find(role(Role::ComboBox)).bounds.size.height,
            field_height
        );
        let switch = app.find(role(Role::Switch));
        assert_eq!(switch.bounds.size.width, track_width);
        if host == HostPlatform::Android {
            assert!(switch.bounds.size.height >= 48.0);
            assert!(app.find(role(Role::Slider)).bounds.size.height >= 48.0);
            assert!(
                app.find(role(Role::Button).name("Confirm"))
                    .bounds
                    .size
                    .width
                    >= 48.0
            );
        }
        app.focus(role(Role::Switch)).press_key("Space");
        assert_eq!(app.find(role(Role::Switch)).states.checked, Some(true));
    }
}

#[test]
fn explicit_dimensions_and_nested_styles_survive_reactive_overrides() {
    let mut app = TestApp::new(component(|cx| {
        let style = kit::provide_control_style(cx, ControlStyle::Windows);
        let bound = cx.signal(41.0);
        vstack((
            kit::button("Change").on_click(move |cx, _| {
                style.set(cx, ControlStyle::Material);
                bound.set(cx, 53.0);
            }),
            kit::button("Literal").h(32.0),
            kit::button("Bound").h(bound),
            component(|cx| {
                kit::provide_control_style(cx, ControlStyle::Mac);
                kit::button("Nested")
            }),
            kit::button("Sibling"),
        ))
    }));
    let action = |name| role(Role::Button).name(name);
    let id = app.find(action("Sibling")).id;
    app.click(action("Change")).settle();
    for (name, height) in [
        ("Literal", 32.0),
        ("Bound", 53.0),
        ("Nested", 28.0),
        ("Sibling", 48.0),
    ] {
        assert_eq!(app.find(action(name)).bounds.size.height, height, "{name}");
    }
    assert_eq!(app.find(action("Sibling")).id, id);
}

#[test]
fn a_custom_profile_can_reuse_a_desktop_baseline() {
    let mut metrics = ControlStyle::Linux.metrics(HostPlatform::Windows);
    metrics.button_height = 47.0;
    let mut app = TestApp::new(component(move |cx| {
        kit::provide_control_style(cx, ControlStyle::Custom(metrics));
        vstack((kit::button("Save"), widgets::button("Cancel")))
    }));
    for name in ["Save", "Cancel"] {
        assert_eq!(
            app.find(role(Role::Button).name(name)).bounds.size.height,
            47.0
        );
    }
}

fn preferences(presentation: SelectPresentation) -> TestApp {
    TestApp::with_size(
        component(move |cx| {
            cx.provide(HostPlatform::Android);
            let name = cx.signal(String::new());
            let sync = cx.signal(false);
            let options = cx.signal(vec!["Compact".into(), "Detailed".into()]);
            let selected = cx.signal(Some(0));
            let changes = cx.signal(0);
            vstack((
                kit::setting_row("Name", kit::text_input(name).placeholder("Name")),
                kit::toggle(sync).caption("Sync"),
                kit::setting_row(
                    "Layout",
                    kit::select(options, selected)
                        .presentation(presentation)
                        .label("Layout")
                        .on_change(move |cx, _| changes.update(cx, |count| *count += 1)),
                ),
                text(bind(move |runtime| {
                    format!("Changes {}", changes.get(runtime))
                })),
            ))
            .p(12.0)
        }),
        390.0,
        680.0,
    )
}

#[test]
fn an_open_sheet_becomes_anchored_without_committing_or_remounting() {
    let mut app = preferences(SelectPresentation::Automatic);
    let field = || role(Role::TextField);
    let combo = || role(Role::ComboBox);
    let id = app.find(combo()).id;
    let draft = "Re\u{301}ne";
    app.focus(field())
        .type_text(draft)
        .click(role(Role::Switch));
    app.focus(combo())
        .press_key("ArrowDown")
        .press_key("ArrowDown")
        .settle();
    let sheet = app.find(role(Role::List)).bounds;
    assert_eq!(sheet.size.width, 390.0);
    assert_eq!(sheet.max_y(), 680.0);
    assert_eq!(
        app.find(role(Role::ListItem).name("Detailed"))
            .bounds
            .size
            .height,
        48.0
    );
    assert_eq!(app.find(combo()).states.expanded, Some(true));
    app.resize(600, 680).settle();
    let trigger = app.find(combo());
    let anchored = app.find(role(Role::List)).bounds;
    assert_eq!(trigger.id, id);
    assert!(trigger.states.focused);
    assert_eq!(anchored.min_x(), trigger.bounds.min_x());
    assert_eq!(anchored.min_y(), trigger.bounds.max_y() + 5.0);
    assert_eq!(anchored.size.width, trigger.bounds.size.width);
    app.press_key("Escape").settle();
    assert_eq!(app.find(combo()).states.expanded, Some(false));
    assert_eq!(app.find(combo()).value.as_deref(), Some("Compact"));
    assert_eq!(app.text_of(text_query("Changes")), "Changes 0");
    app.press_key("ArrowDown")
        .press_key("ArrowDown")
        .resize(390, 680)
        .settle();
    app.press_key("Enter").settle();
    assert_eq!(app.find(combo()).value.as_deref(), Some("Detailed"));
    assert_eq!(app.text_of(text_query("Changes")), "Changes 1");
    assert_eq!(app.find(field()).value.as_deref(), Some(draft));
    assert_eq!(app.find(role(Role::Switch)).states.checked, Some(true));
}

#[test]
fn an_explicit_picker_policy_overrides_the_breakpoint() {
    let mut app = preferences(SelectPresentation::Anchored);
    app.click(role(Role::ComboBox)).settle();
    assert_eq!(app.find(role(Role::List)).bounds.size.width, 252.0);
    let mut app = preferences(SelectPresentation::Sheet);
    app.resize(840, 720).click(role(Role::ComboBox)).settle();
    assert_eq!(app.find(role(Role::List)).bounds.size.width, 840.0);
}

#[test]
fn the_host_owns_window_controls_even_in_a_style_preview() {
    for (host, client) in [
        (HostPlatform::Linux, true),
        (HostPlatform::Crown, true),
        (HostPlatform::Windows, false),
        (HostPlatform::Mac, false),
        (HostPlatform::Android, false),
    ] {
        let mut app = TestApp::new(component(move |cx| {
            cx.provide(host);
            kit::provide_control_style(
                cx,
                if client {
                    ControlStyle::Mac
                } else {
                    ControlStyle::Crown
                },
            );
            vstack(kit::window_header("Preferences"))
        }));
        assert!(app.exists(role(Role::Heading).name("Preferences")));
        assert_eq!(app.exists(role(Role::Button).name("Close")), client);
        if client {
            app.click(role(Role::Button).name("Close"));
            assert!(app.take_close_request());
        }
    }
}

#[test]
fn appearance_updates_the_implicit_palette_but_leaves_explicit_themes_in_place() {
    for fixed in [false, true] {
        let mut app = TestApp::new(component(move |cx| {
            cx.provide(HostPlatform::Windows);
            if fixed {
                kit::provide_theme(cx, kit::Theme::dark());
            }
            let theme = kit::use_theme(cx);
            text(bind(move |runtime| {
                theme.with(runtime, |theme| format!("Dark {}", theme.mode.is_dark()))
            }))
        }));
        assert_eq!(app.text_of(text_query("Dark")), format!("Dark {fixed}"));
        app.set_color_scheme(ColorScheme::Dark);
        assert_eq!(app.text_of(text_query("Dark")), "Dark true");
    }
}

#[test]
fn editing_uses_host_commands_even_with_a_different_visual_style() {
    let mut app = TestApp::new(component(|cx| {
        cx.provide(HostPlatform::Mac);
        kit::provide_control_style(cx, ControlStyle::Windows);
        vstack(kit::text_input(cx.signal("one two".to_owned())))
    }));
    app.focus(role(Role::TextField))
        .press_key("Alt+ArrowLeft")
        .type_text("|");
    assert_eq!(
        app.find(role(Role::TextField)).value.as_deref(),
        Some("one |two")
    );
    app.press_key("Meta+ArrowLeft").type_text(">");
    assert_eq!(
        app.find(role(Role::TextField)).value.as_deref(),
        Some(">one |two")
    );
}

#[test]
fn split_navigation_keeps_a_hidden_draft_and_exposes_only_the_active_pane() {
    let mut app = TestApp::with_size(
        component(|cx| {
            let detail = cx.signal(false);
            let menu = kit::button("Profile").on_click(move |cx, _| detail.set(cx, true));
            let content = vstack((
                kit::text_input(cx.signal(String::new())),
                kit::button("Back").on_click(move |cx, _| detail.set(cx, false)),
            ));
            kit::navigation_split(detail, menu, content)
        }),
        390.0,
        700.0,
    );
    let field = || role(Role::TextField);
    let menu = || role(Role::Button).name("Profile");
    assert!(!app.exists(field()));
    app.focus(menu()).press_key("Enter").settle();
    assert!(app.find(field()).states.focused);
    app.type_text("draft");
    let field_id = app.find(field()).id;
    assert!(!app.exists(menu()));
    app.focus(role(Role::Button).name("Back"))
        .press_key("Enter")
        .settle();
    assert!(app.find(menu()).states.focused);
    assert!(!app.exists(field()));
    app.resize(700, 600).settle();
    assert!(app.exists(menu()));
    assert_eq!(app.find(field()).bounds.min_x(), 72.0);
    app.resize(850, 600).settle();
    let input = app.find(field());
    assert_eq!(input.bounds.min_x(), 260.0);
    assert_eq!(input.id, field_id);
    assert_eq!(input.value.as_deref(), Some("draft"));
}

#[test]
fn nested_previews_resolve_their_own_implicit_palette() {
    let mut app = TestApp::new(component(|cx| {
        kit::provide_control_style(cx, ControlStyle::Windows);
        let parent = kit::use_theme(cx);
        component(move |cx| {
            kit::provide_control_style(cx, ControlStyle::Material);
            let local = kit::use_theme(cx);
            let sibling = kit::use_theme(cx);
            assert_eq!(local, sibling);
            text(bind(move |runtime| {
                let from_parent = parent.get(runtime).accent;
                let local = local.get(runtime).accent;
                format!("Different {}", local != from_parent)
            }))
        })
    }));
    assert_eq!(app.text_of(text_query("Different")), "Different true");
}

#[test]
fn a_live_style_change_preserves_the_editor_selection_and_focus() {
    let mut app = TestApp::new(component(|cx| {
        let style = kit::provide_control_style(cx, ControlStyle::Windows);
        let input =
            kit::text_input(cx.signal("cafe\u{301}".to_owned())).on_key_down(move |cx, event| {
                if event.key == input::Key::Named(input::NamedKey::F(2)) {
                    style.set(cx, ControlStyle::Material);
                }
            });
        vstack(input)
    }));
    let field = || role(Role::TextField);
    let original = app.find(field());
    app.focus(field())
        .press_key("Shift+ArrowLeft")
        .press_key("F2")
        .settle();
    let resized = app.find(field());
    assert_eq!(original.id, resized.id);
    assert_eq!(resized.bounds.size.height, 56.0);
    assert!(resized.states.focused);
    app.type_text("é");
    assert_eq!(app.find(field()).value.as_deref(), Some("café"));
}

#[test]
fn changing_density_on_an_open_list_keeps_the_highlight_and_resizes_virtual_rows() {
    let mut app =
        TestApp::with_size(
            component(|cx| {
                let style = kit::provide_control_style(cx, ControlStyle::Windows);
                let options = cx.signal((0..80).map(|index| format!("Row {index}")).collect());
                let selected = cx.signal(Some(78));
                vstack(kit::select(options, selected).label("Rows").on_key_down(
                    move |cx, event| {
                        if event.key == input::Key::Named(input::NamedKey::F(2)) {
                            style.set(cx, ControlStyle::Material);
                        }
                    },
                ))
            }),
            390.0,
            640.0,
        );
    let combo = || role(Role::ComboBox);
    app.focus(combo())
        .press_key("ArrowDown")
        .press_key("End")
        .settle();
    app.press_key("F2").settle();
    let item = app.find(role(Role::ListItem).name("Row 79"));
    assert_eq!(item.bounds.size.height, 48.0);
    assert!(item.bounds.max_y() <= 640.0);
    assert!(item.bounds.min_y() >= app.find(role(Role::List)).bounds.min_y());
    app.press_key("Enter").settle();
    assert_eq!(app.find(combo()).value.as_deref(), Some("Row 79"));
}

#[test]
fn a_partial_corner_or_padding_override_leaves_the_other_sides_adaptive() {
    let mut app = TestApp::new(component(|cx| {
        let style = kit::provide_control_style(cx, ControlStyle::Windows);
        vstack((
            widgets::button("Switch")
                .rounded_t(12.0)
                .on_click(move |cx, _| style.set(cx, ControlStyle::Mac)),
            kit::setting_row("Name", text("Ada")).pl(37.0),
        ))
    }));
    app.click(role(Role::Button).name("Switch")).settle();
    let tree = app.ui().cx().tree();
    let mut found = 0;
    for (_, element) in tree.iter() {
        match element.name() {
            "button" => {
                let radii = element.visual().radii;
                assert_eq!((radii.top_left, radii.top_right), (12.0, 12.0));
                assert_eq!((radii.bottom_left, radii.bottom_right), (6.0, 6.0));
                found += 1;
            }
            "kit_setting_row" => {
                let padding = element.style().layout.padding;
                assert_eq!((padding.left, padding.right), (37.0, 12.0));
                found += 1;
            }
            _ => {}
        }
    }
    assert_eq!(found, 2);
}

#[test]
fn shortcuts_do_not_insert_text_when_the_host_uses_another_command_key() {
    for (host, shortcut) in [
        (HostPlatform::Linux, "Super+c"),
        (HostPlatform::Mac, "Ctrl+a"),
    ] {
        let mut app = TestApp::new(component(move |cx| {
            cx.provide(host);
            vstack((
                widgets::text_field(cx.signal("abc".into()), "").label("Plain"),
                kit::text_input(cx.signal("abc".into())).label("Kit"),
            ))
        }));
        for name in ["Plain", "Kit"] {
            let field = || role(Role::TextField).name(name);
            app.focus(field()).press_key(shortcut).type_text("!");
            assert_eq!(app.find(field()).value.as_deref(), Some("abc!"));
        }
    }
}

#[test]
fn a_narrow_card_stacks_its_label_even_in_a_wide_window() {
    let mut app = TestApp::new(component(|cx| {
        vstack(kit::setting_row("Name", kit::text_input(cx.signal(String::new()))).w(330.0))
    }));
    let label = app.find(role(Role::Text).name("Name"));
    let field = app.find(role(Role::TextField));
    assert!(field.bounds.min_y() > label.bounds.max_y());
}

#[test]
fn a_material_clear_target_includes_the_area_outside_the_icon() {
    let mut app = TestApp::new(component(|cx| {
        cx.provide(HostPlatform::Android);
        vstack((
            kit::text_input(cx.signal("draft".into())).clear_button(kit::ClearButton::Visible),
            widgets::button("x").self_start(),
        ))
    }));
    let field = app.find(role(Role::TextField)).bounds;
    let x = field.max_x() - 46.0;
    let y = field.center().y;
    app.pointer_down(x, y).pointer_up(x, y);
    assert_eq!(app.find(role(Role::TextField)).value.as_deref(), Some(""));
    assert!(app.find(role(Role::Button)).bounds.size.width >= 48.0);
}
