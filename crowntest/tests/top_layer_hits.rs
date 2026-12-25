use std::sync::mpsc::{Receiver, Sender, channel};

use crowntest::TestApp;
use geometry::{Color, Point, rgb};
use view::{AnyView, Element, Listeners, Styled, View};
use widgets::{ButtonKind, button, vstack, zstack};

const POINT: (f32, f32) = (30.0, 30.0);

/// A square over `POINT` that sends `name` when clicked.
fn square(clicks: &Sender<&'static str>, name: &'static str) -> Element<ButtonKind> {
    let clicks = clicks.clone();
    button(name)
        .absolute()
        .left(0.0)
        .top(0.0)
        .w(100.0)
        .h(100.0)
        .on_click(move |_, _| {
            let _ = clicks.send(name);
        })
}

fn clicked(root: impl View, clicks: &Receiver<&'static str>) -> Vec<&'static str> {
    let mut app = TestApp::with_size(root, 200.0, 200.0);
    app.pointer_down(POINT.0, POINT.1)
        .pointer_up(POINT.0, POINT.1);
    clicks.try_iter().collect()
}

#[test]
fn a_menu_inside_a_dialog_takes_the_click_from_the_dialog() {
    let (sender, clicks) = channel();
    let menu = square(&sender, "menu").top_layer();
    let dialog = zstack((square(&sender, "dialog"), menu))
        .w(200.0)
        .h(200.0)
        .top_layer();
    assert_eq!(clicked(vstack(dialog), &clicks), ["menu"]);
}

#[test]
fn the_top_layer_painted_last_takes_the_click() {
    let (sender, clicks) = channel();
    let first = square(&sender, "first").top_layer();
    let last = square(&sender, "last").top_layer();
    assert_eq!(
        clicked(zstack((first, last)).w(200.0).h(200.0), &clicks),
        ["last"]
    );
    let raised = square(&sender, "raised").z(1).top_layer();
    let flat = square(&sender, "flat").top_layer();
    assert_eq!(
        clicked(zstack((raised, flat)).w(200.0).h(200.0), &clicks),
        ["raised"]
    );
}

/// A linear congruential generator, so every run builds the same trees.
struct Random(u32);

impl Random {
    fn below(&mut self, limit: u32) -> u32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 16) % limit
    }
}

fn color_of(square: u32) -> Color {
    rgb(square + 1)
}

/// A square with random squares inside, half of them top layers, each in its own color.
fn random_squares(random: &mut Random, depth: u32, count: &mut u32) -> AnyView {
    let children = if depth == 0 { 0 } else { random.below(4) };
    let children: Vec<AnyView> = (0..children)
        .map(|_| random_squares(random, depth - 1, count))
        .collect();
    let square = vstack(children)
        .absolute()
        .left(random.below(80) as f32)
        .top(random.below(80) as f32)
        .w(40.0 + random.below(100) as f32)
        .h(40.0 + random.below(100) as f32)
        .bg(color_of(*count))
        .z(random.below(3) as i16 - 1);
    *count += 1;
    if random.below(2) == 0 {
        square.top_layer().boxed()
    } else {
        square.boxed()
    }
}

#[test]
fn the_pointer_hits_what_is_painted_last_under_it() {
    let mut random = Random(7);
    let mut contested = 0;
    for tree in 0..200 {
        let mut count = 0;
        let squares: Vec<AnyView> = (0..3)
            .map(|_| random_squares(&mut random, 3, &mut count))
            .collect();
        let mut app = TestApp::with_size(vstack(squares).w(300.0).h(300.0), 300.0, 300.0);
        let frame = app.frame_snapshot();
        let elements = app.ui().cx().tree();
        let mut painted: Vec<_> = (0..count)
            .filter_map(|square| {
                let background = Some(color_of(square));
                let (_, element) = elements
                    .iter()
                    .find(|(_, element)| element.visual().background == background)?;
                let place = frame.find(&format!("#{:06x}", square + 1))?;
                Some((place, element.geometry().window_rect, background))
            })
            .collect();
        assert_eq!(painted.len(), count as usize, "{frame}");
        painted.sort_by_key(|(place, ..)| *place);
        for (x, y) in (0..15 * 15).map(|cell| (cell % 15 * 20, cell / 15 * 20)) {
            let point = Point::new(x as f32 + 10.5, y as f32 + 10.5);
            let under: Vec<_> = painted
                .iter()
                .filter(|(_, rect, _)| rect.contains(point))
                .map(|(.., background)| *background)
                .collect();
            contested += usize::from(under.len() > 1);
            let hit = elements
                .hit_test(point)
                .first()
                .and_then(|node| elements.get(*node))
                .and_then(|element| element.visual().background);
            assert_eq!(
                hit,
                under.last().copied().flatten(),
                "tree {tree} at {point:?}"
            );
        }
    }
    assert!(contested > 5_000, "only {contested} points had a choice");
}
