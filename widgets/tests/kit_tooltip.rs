use crowntest::{Role, TestApp, role};
use view::{Listeners, Styled, bind, component};
use widgets::{
    kit::{SidebarOptions, Theme, button, icons, provide_theme, sidebar, sidebar_item, tooltip},
    spacer, vstack,
};

fn toolbar() -> TestApp {
    TestApp::with_size(
        component(|cx| {
            provide_theme(cx, Theme::dark());
            vstack((
                tooltip("Go back", button("Back")),
                button("Elsewhere"),
                spacer(),
                tooltip("At the bottom", button("Low")),
            ))
            .p(24.0)
            .gap(8.0)
            .items_start()
            .h_full()
        }),
        400.0,
        300.0,
    )
}

fn tip(app: &mut TestApp, label: &str) -> bool {
    app.exists(role(Role::Tooltip).name(label))
}

#[test]
fn the_label_appears_only_after_the_pointer_rests_half_a_second() {
    let mut app = toolbar();
    app.hover(role(Role::Button).name("Back")).advance_ms(300);
    assert!(!tip(&mut app, "Go back"));
    app.advance_ms(300).settle();
    assert!(tip(&mut app, "Go back"));
}

#[test]
fn the_label_hangs_six_pixels_below_its_anchor() {
    let mut app = toolbar();
    app.hover(role(Role::Button).name("Back"))
        .advance_ms(600)
        .settle();
    let anchor = app.find(role(Role::Button).name("Back")).bounds;
    let bubble = app.find(role(Role::Tooltip)).bounds;
    assert_eq!(bubble.origin.y, anchor.max_y() + 6.0);
    assert!(
        (bubble.center().x - anchor.center().x).abs() < 0.5,
        "{bubble:?}"
    );
}

#[test]
fn near_the_window_bottom_the_label_flips_above() {
    let mut app = toolbar();
    app.hover(role(Role::Button).name("Low"))
        .advance_ms(600)
        .settle();
    let anchor = app.find(role(Role::Button).name("Low")).bounds;
    let bubble = app.find(role(Role::Tooltip)).bounds;
    assert!(
        (bubble.max_y() - (anchor.min_y() - 6.0)).abs() < 0.5,
        "{bubble:?} {anchor:?}"
    );
}

#[test]
fn leaving_before_the_delay_cancels_and_leaving_after_hides() {
    let mut app = toolbar();
    app.hover(role(Role::Button).name("Back")).advance_ms(200);
    app.hover(role(Role::Button).name("Elsewhere"))
        .advance_ms(600)
        .settle();
    assert!(!tip(&mut app, "Go back"));
    app.hover(role(Role::Button).name("Back"))
        .advance_ms(600)
        .settle();
    assert!(tip(&mut app, "Go back"));
    app.hover(role(Role::Button).name("Elsewhere")).settle();
    assert!(!tip(&mut app, "Go back"));
}

#[test]
fn pressing_the_anchor_hides_the_label() {
    let mut app = toolbar();
    app.hover(role(Role::Button).name("Back"))
        .advance_ms(600)
        .settle();
    let anchor = app.find(role(Role::Button).name("Back")).bounds.center();
    app.pointer_down(anchor.x, anchor.y).settle();
    assert!(!tip(&mut app, "Go back"));
}

fn showing_frames(app: &mut TestApp) -> Vec<String> {
    app.hover(role(Role::Button).name("Back")).advance_ms(500);
    (0..4)
        .map(|_| {
            let frame = app.advance_ms(16).frame_snapshot();
            let overlay = frame.rsplit_once("\nlayer at").map(|(_, overlay)| overlay);
            overlay.unwrap_or_default().to_owned()
        })
        .collect()
}

#[test]
fn the_first_label_inside_a_sprung_container_springs_like_every_later_one() {
    let mut app = TestApp::with_size(
        component(|cx| {
            provide_theme(cx, Theme::dark());
            vstack((tooltip("Go back", button("Back")), button("Elsewhere")))
                .transition(motion::Spring::smooth())
                .p(24.0)
                .gap(8.0)
                .items_start()
        }),
        400.0,
        300.0,
    );
    app.settle();
    let first = showing_frames(&mut app);
    app.hover(role(Role::Button).name("Elsewhere")).settle();
    assert_eq!(first, showing_frames(&mut app));
}

const LONG_WRAPPED_TOOLTIP: &str = "This tooltip text is deliberately long enough to wrap across at least three lines inside the maximum width";

#[test]
fn a_wrapped_tooltip_flipped_above_its_anchor_leaves_the_full_gap_without_overlap() {
    let mut app = TestApp::with_size(
        component(|cx| {
            provide_theme(cx, Theme::dark());
            vstack((spacer(), tooltip(LONG_WRAPPED_TOOLTIP, button("Low"))))
                .p(16.0)
                .items_start()
                .h_full()
        }),
        400.0,
        180.0,
    );
    app.hover(role(Role::Button).name("Low"))
        .advance_ms(600)
        .settle();
    let anchor = app.find(role(Role::Button).name("Low")).bounds;
    let bubble = app.find(role(Role::Tooltip)).bounds;
    assert!(
        bubble.size.height > 40.0,
        "expected wrapped height: {bubble:?}"
    );
    assert!(
        (bubble.max_y() - (anchor.min_y() - 6.0)).abs() < 0.5,
        "bubble overlapped or missed gap: bubble={bubble:?} anchor={anchor:?}"
    );
    assert!(bubble.min_y() >= 0.0, "bubble clipped top: {bubble:?}");
}

#[test]
fn a_wrapped_tooltip_that_only_fits_below_as_one_line_flips_above_once_measured() {
    // Button height is 40 at top=130..170 in a 200px tall window:
    // below single-line (170 + 6 + 22.4 = 198.4 <= 200) looks like it fits initially,
    // while the wrapped tooltip (~51.2px) overflows 200px and must flip above (130 - 6 - 51.2 = 72.8).
    let mut app = TestApp::with_size(
        component(|cx| {
            provide_theme(cx, Theme::dark());
            vstack(tooltip(LONG_WRAPPED_TOOLTIP, button("Edge")).mt(114.0))
                .p(16.0)
                .items_start()
                .h_full()
        }),
        400.0,
        200.0,
    );
    app.hover(role(Role::Button).name("Edge"))
        .advance_ms(600)
        .settle();
    let anchor = app.find(role(Role::Button).name("Edge")).bounds;
    let bubble = app.find(role(Role::Tooltip)).bounds;
    assert!(
        (bubble.max_y() - (anchor.min_y() - 6.0)).abs() < 0.5,
        "expected wrapped tooltip to flip above anchor: bubble={bubble:?} anchor={anchor:?}"
    );
    assert!(bubble.min_y() >= 0.0, "{bubble:?}");
}

#[test]
fn long_wrapped_tooltips_stay_within_narrow_viewports_and_clamp_when_neither_side_fits() {
    // ~5 wrapped lines (~80px tall): fits neither above nor below in a 140px window when
    // anchored near the middle, so it picks the roomier side and clamps inside 0..=140.
    let multiline = "Word ".repeat(20);
    let mut app = TestApp::with_size(
        component(move |cx| {
            provide_theme(cx, Theme::dark());
            let label = multiline.clone();
            vstack(tooltip(label, button("Mid")).mt(40.0))
                .p(12.0)
                .items_start()
                .h_full()
        }),
        180.0,
        140.0,
    );
    app.hover(role(Role::Button).name("Mid"))
        .advance_ms(600)
        .settle();
    let bubble = app.find(role(Role::Tooltip)).bounds;
    assert!(bubble.min_x() >= 4.0, "left clipped: {bubble:?}");
    assert!(
        bubble.max_x() <= 176.0,
        "right overflowed narrow window: {bubble:?}"
    );
    assert!(bubble.min_y() >= 0.0, "top clipped: {bubble:?}");
    assert!(
        bubble.max_y() <= 140.0,
        "bottom overflowed short window: {bubble:?}"
    );

    // Even when a tooltip is taller than the entire viewport, its top stays pinned at 0.0.
    let oversized = "Word ".repeat(60);
    let mut tall = TestApp::with_size(
        component(move |cx| {
            provide_theme(cx, Theme::dark());
            let label = oversized.clone();
            vstack(tooltip(label, button("Tall")).mt(40.0))
                .p(12.0)
                .items_start()
                .h_full()
        }),
        180.0,
        140.0,
    );
    tall.hover(role(Role::Button).name("Tall"))
        .advance_ms(600)
        .settle();
    let tall_bubble = tall.find(role(Role::Tooltip)).bounds;
    assert_eq!(tall_bubble.min_y(), 0.0, "{tall_bubble:?}");
    assert!(tall_bubble.max_x() <= 176.0, "{tall_bubble:?}");
}

#[test]
fn a_dynamic_tooltip_growing_to_multiline_repositions_cleanly() {
    let mut app = TestApp::with_size(
        component(|cx| {
            provide_theme(cx, Theme::dark());
            let long = cx.signal(false);
            let label = bind(move |runtime| {
                if long.get(runtime) {
                    LONG_WRAPPED_TOOLTIP.to_owned()
                } else {
                    "Tip".to_owned()
                }
            });
            vstack((
                button("Grow").on_click(move |cx, _| long.set(cx, true)),
                spacer(),
                tooltip(label, button("Anchor")),
            ))
            .p(16.0)
            .items_start()
            .h_full()
        }),
        400.0,
        180.0,
    );
    app.hover(role(Role::Button).name("Anchor"))
        .advance_ms(600)
        .settle();
    let anchor = app.find(role(Role::Button).name("Anchor")).bounds;
    let short_bubble = app.find(role(Role::Tooltip)).bounds;
    assert!((short_bubble.max_y() - (anchor.min_y() - 6.0)).abs() < 0.5);

    app.click(role(Role::Button).name("Grow")).settle();
    app.hover(role(Role::Button).name("Anchor"))
        .advance_ms(600)
        .settle();
    let wrapped_bubble = app.find(role(Role::Tooltip)).bounds;
    assert!(wrapped_bubble.size.height > short_bubble.size.height + 10.0);
    assert!(
        (wrapped_bubble.max_y() - (anchor.min_y() - 6.0)).abs() < 0.5,
        "wrapped={wrapped_bubble:?} anchor={anchor:?}"
    );
}

#[test]
fn right_side_wrapped_tooltip_centers_vertically_with_measured_height_and_fits_viewport() {
    let parse_bubble = |layout: &str| -> (f32, f32, f32, f32, String) {
        let bubble_line = layout
            .lines()
            .find(|line| line.contains("kit_tooltip_bubble"))
            .unwrap_or_else(|| panic!("no tooltip in {layout}"))
            .to_owned();
        let coords: [&str; 2] = bubble_line
            .split('@')
            .nth(1)
            .and_then(|rest| {
                rest.split_whitespace()
                    .take(2)
                    .collect::<Vec<_>>()
                    .try_into()
                    .ok()
            })
            .unwrap_or_else(|| panic!("bad line {bubble_line}"));
        let [pos, size] = coords;
        let Some((bx, by)) = pos.split_once(',') else {
            panic!("bad position {bubble_line}");
        };
        let Some((bw, bh)) = size.split_once('x') else {
            panic!("bad size {bubble_line}");
        };
        let parse = |raw: &str| {
            raw.parse::<f32>()
                .unwrap_or_else(|error| panic!("bad float {raw:?} in {bubble_line}: {error}"))
        };
        (parse(bx), parse(by), parse(bw), parse(bh), bubble_line)
    };

    let mut app = TestApp::with_size(
        component(|cx| {
            provide_theme(cx, Theme::dark());
            sidebar(
                (
                    sidebar_item("Top", icons::INBOX, false),
                    sidebar_item("Middle", icons::INBOX, false),
                    sidebar_item(LONG_WRAPPED_TOOLTIP, icons::CIRCLE_DOT, false),
                ),
                vstack(()),
            )
            .compact(true)
        }),
        260.0,
        240.0,
    );
    app.settle();

    // Near the top edge, a tall wrapped right-side tooltip clamps inside y >= 0.
    app.hover(role(Role::MenuItem).name("Top")).settle();
    app.hover(role(Role::MenuItem).name(LONG_WRAPPED_TOOLTIP))
        .advance_ms(600)
        .settle();
    let anchor = app
        .find(role(Role::MenuItem).name(LONG_WRAPPED_TOOLTIP))
        .bounds;
    let (bx, by, bw, bh, bubble_line) = parse_bubble(&app.layout_snapshot());
    assert!(bh > 40.0, "{bubble_line}");
    let bubble_center_y = by + bh / 2.0;
    assert!(
        (bubble_center_y - anchor.center().y).abs() < 1.0,
        "bubble=({bx},{by} {bw}x{bh}) anchor={anchor:?}"
    );
    assert!(by >= 0.0, "clipped top: {bubble_line}");
    assert!(bx + bw <= 256.0, "overflowed right edge: {bubble_line}");

    // When the item sits at the very top so vertical centering would cross y=0, it clamps cleanly.
    let mut top_app = TestApp::with_size(
        component(|cx| {
            provide_theme(cx, Theme::dark());
            sidebar(
                sidebar_item(LONG_WRAPPED_TOOLTIP, icons::INBOX, false),
                vstack(()),
            )
            .compact(true)
        }),
        260.0,
        240.0,
    );
    top_app.settle();
    top_app
        .hover(role(Role::MenuItem).name(LONG_WRAPPED_TOOLTIP))
        .advance_ms(600)
        .settle();
    let (tx, ty, tw, th, top_line) = parse_bubble(&top_app.layout_snapshot());
    assert!(th > 40.0, "{top_line}");
    assert_eq!(ty, 0.0, "{top_line}");
    assert!(tx + tw <= 256.0, "{top_line}");
}
