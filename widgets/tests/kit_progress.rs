use crowntest::{Role, TestApp, role};
use view::{Listeners, Styled, bind, component};
use widgets::{
    kit::{Theme, button, progress, provide_theme},
    vstack,
};

fn stage(content: impl view::ViewSeq) -> TestApp {
    TestApp::new(component(move |cx| {
        provide_theme(cx, Theme::dark());
        vstack(content).p(24.0).gap(12.0)
    }))
}

#[test]
fn the_bar_is_a_two_hundred_forty_by_eight_gauge_that_does_not_stretch() {
    let mut app = stage(progress(0.5));
    let bar = app.find(role(Role::ProgressBar)).bounds;
    assert_eq!((bar.size.width, bar.size.height), (240.0, 8.0));
}

#[test]
fn the_width_is_overridable() {
    let mut app = stage(progress(0.5).w(320.0));
    assert_eq!(app.find(role(Role::ProgressBar)).bounds.size.width, 320.0);
}

#[test]
fn the_track_is_the_palettes_and_the_fill_stops_where_the_fraction_says() {
    let mut app = stage(progress(0.5));
    let layout = app.layout_snapshot();
    assert!(layout.contains("bg-#34343aff rounded-4"), "{layout}");
    let frame = app.frame_snapshot();
    assert!(
        frame.contains("fill 0,0 120x8 r4 gradient(#828fffff@0,#7170ffff@1)"),
        "{frame}"
    );
}

#[test]
fn small_positive_values_paint_a_visible_clipped_fill_at_default_width() {
    for (fraction, expected_fill) in [
        (
            0.01,
            "fill 0,0 2.4x8 r1.2 gradient(#828fffff@0,#7170ffff@1)",
        ),
        (
            0.02,
            "fill 0,0 4.8x8 r2.4 gradient(#828fffff@0,#7170ffff@1)",
        ),
        (
            0.03,
            "fill 0,0 7.2x8 r3.6 gradient(#828fffff@0,#7170ffff@1)",
        ),
        (
            7.0 / 240.0,
            "fill 0,0 7x8 r3.5 gradient(#828fffff@0,#7170ffff@1)",
        ),
    ] {
        let app = stage(progress(fraction));
        let frame = app.frame_snapshot();
        assert!(frame.contains("clip 0,0 240x8 r4"), "{fraction}\n{frame}");
        assert!(frame.contains(expected_fill), "{fraction}\n{frame}");
    }
}

#[test]
fn narrow_allocations_scale_corners_and_skip_empty_bounds() {
    let full_narrow = stage(progress(1.0).w(4.0)).frame_snapshot();
    assert!(
        full_narrow.contains("fill 0,0 4x8 r2 gradient(#828fffff@0,#7170ffff@1)"),
        "{full_narrow}"
    );
    assert!(!full_narrow.contains("clip 0,0 4x8"), "{full_narrow}");

    let half_narrow = stage(progress(0.5).w(4.0)).frame_snapshot();
    assert!(half_narrow.contains("clip 0,0 4x8 r2"), "{half_narrow}");
    assert!(
        half_narrow.contains("fill 0,0 2x8 r1 gradient(#828fffff@0,#7170ffff@1)"),
        "{half_narrow}"
    );

    let tiny_narrow = stage(progress(0.01).w(10.0)).frame_snapshot();
    assert!(tiny_narrow.contains("clip 0,0 10x8 r4"), "{tiny_narrow}");
    assert!(
        tiny_narrow.contains("fill 0,0 0.1x8 r0.05 gradient(#828fffff@0,#7170ffff@1)"),
        "{tiny_narrow}"
    );

    let empty = stage(progress(0.5).w(0.0)).frame_snapshot();
    assert!(!empty.contains("gradient"), "{empty}");
}

#[test]
fn taller_progress_bars_preserve_track_corner_radius_at_full_and_small_values() {
    let full_tall = stage(progress(1.0).h(32.0)).frame_snapshot();
    assert!(
        full_tall.contains("fill 0,0 240x32 r4 gradient(#828fffff@0,#7170ffff@1)"),
        "{full_tall}"
    );
    assert!(!full_tall.contains("clip 0,0 240x32"), "{full_tall}");

    let small_tall = stage(progress(0.01).h(32.0)).frame_snapshot();
    assert!(small_tall.contains("clip 0,0 240x32 r4"), "{small_tall}");
    assert!(
        small_tall.contains("fill 0,0 2.4x32 r1.2 gradient(#828fffff@0,#7170ffff@1)"),
        "{small_tall}"
    );
}

#[test]
fn nonsense_fractions_are_clamped() {
    for (fraction, fill) in [
        (-1.0, None),
        (2.0, Some("fill 0,0 240x8")),
        (f32::NAN, None),
    ] {
        let app = stage(progress(fraction));
        let frame = app.frame_snapshot();
        match fill {
            Some(fill) => assert!(frame.contains(fill), "{fraction}\n{frame}"),
            None => assert!(!frame.contains("gradient"), "{fraction}\n{frame}"),
        }
    }
}

#[test]
fn the_value_reads_as_a_percentage() {
    let mut app = stage(progress(0.42));
    assert_eq!(
        app.find(role(Role::ProgressBar)).value.as_deref(),
        Some("42%")
    );
}

#[test]
fn a_signal_drives_the_fill_without_animating_it() {
    let mut app = TestApp::new(component(|cx| {
        provide_theme(cx, Theme::dark());
        let fraction = cx.signal(0.25_f32);
        vstack((
            progress(fraction),
            button("Advance").on_click(move |cx, _| fraction.set(cx, 0.75)),
        ))
        .p(24.0)
    }));
    assert!(app.frame_snapshot().contains("fill 0,0 60x8"));
    app.click(role(Role::Button).name("Advance"));
    assert!(!app.is_animating());
    assert!(app.frame_snapshot().contains("fill 0,0 180x8"));
}

#[test]
fn switching_the_theme_fades_the_track_and_repaints_the_accent() {
    let mut app = TestApp::new(component(|cx| {
        let theme = provide_theme(cx, Theme::light());
        vstack((
            progress(bind(|_| 0.5)),
            button("Dark").on_click(move |cx, _| theme.set(cx, Theme::dark())),
        ))
        .p(24.0)
    }));
    assert!(app.layout_snapshot().contains("bg-#e7e5f1ff"));
    app.click(role(Role::Button).name("Dark"));
    app.advance_ms(16);
    assert!(app.is_animating());
    app.settle();
    assert!(app.layout_snapshot().contains("bg-#34343aff"));
}

#[test]
fn a_progress_bar_composes_in_a_column() {
    let mut app = stage((progress(0.0), progress(0.42), progress(1.0).w(320.0)));
    insta::assert_snapshot!(app.snapshot());
}
