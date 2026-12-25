use crowntest::TestApp;
use view::Styled;
use widgets::{hstack, text};

const PARAGRAPH: &str = "one two three four five six seven eight nine ten";

/// Whether the frame cuts something to a 60 by 20 box.
fn is_cut(app: &TestApp) -> bool {
    app.frame_snapshot()
        .lines()
        .any(|line| line.contains("clip") && line.contains("60x20"))
}

#[test]
fn lines_past_the_bottom_of_a_clipping_row_are_cut() {
    let app = TestApp::new(hstack(text(PARAGRAPH)).w(60.0).h(20.0).overflow_hidden());
    assert!(is_cut(&app), "{}", app.frame_snapshot());
}

#[test]
fn text_that_fits_its_clipping_row_needs_no_clip() {
    let app = TestApp::new(hstack(text("one")).w(60.0).h(20.0).overflow_hidden());
    assert!(!is_cut(&app), "{}", app.frame_snapshot());
}
