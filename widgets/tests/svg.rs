use crowntest::TestApp;
use geometry::WHITE;
use widgets::{icon, svg};

const ROTATED_90: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><g transform="rotate(90 12 12)"><path d="M4 12h16" fill="none" stroke="#000000" stroke-width="2"/></g></svg>"##;
const ROTATED_45: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path d="M4 12h16" transform="rotate(45 12 12)" fill="none" stroke="#000000" stroke-width="2"/></svg>"##;

#[test]
fn rotated_svg_widget_draws_with_preserved_stroke_width() {
    let app = TestApp::new(svg(ROTATED_90));
    let frame = app.frame_snapshot();
    assert!(frame.contains("stroke2 path[2]"), "{frame}");

    let app = TestApp::new(icon(ROTATED_45, WHITE));
    let frame = app.frame_snapshot();
    assert!(frame.contains("stroke2 path[2]"), "{frame}");
    assert!(frame.contains("#ffffffff"), "{frame}");
}
