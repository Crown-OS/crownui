//! A long scrolled list that keeps its caches shows after every change what a new tree would.

use std::{collections::HashMap, time::Duration};

use geometry::{Point, Rect, TRANSPARENT, Vector, rgb};
use graphics::{
    BoundaryId, CompositeOp, Composition, DrawList, GraphicsError, ImageId, Renderer, StreamFrame,
    TextLayoutId,
};
use motion::{Spring, Transaction};
use runtime::RenderTree;
use view::{NodeKey, RenderOp, Visual};

const LIST: NodeKey = NodeKey(1);
const ROW_HEIGHT: f32 = 20.0;
const ROWS: usize = 120;
const VIEWPORT: Rect = Rect::from_xywh(0.0, 0.0, 100.0, 100.0);

struct Random(u64);

impl Random {
    fn below(&mut self, bound: usize) -> usize {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 33) as usize % bound
    }
}

#[derive(Default)]
struct Lists(HashMap<BoundaryId, DrawList>);

impl Renderer for Lists {
    type TextLayout = ();

    fn set_viewport(&mut self, _: u32, _: u32, _: f32) {}
    fn upload_text(&mut self, _: TextLayoutId, (): ()) {}
    fn release_text(&mut self, _: TextLayoutId) {}
    fn upload_image(&mut self, _: ImageId, _: u32, _: u32, _: &[u8]) -> Result<(), GraphicsError> {
        Ok(())
    }
    fn replace_image(&mut self, _: ImageId, _: StreamFrame) -> Result<(), GraphicsError> {
        Ok(())
    }
    fn release_image(&mut self, _: ImageId) {}
    fn record_boundary(&mut self, id: BoundaryId, list: &DrawList) {
        self.0.insert(id, list.clone());
    }
    fn release_boundary(&mut self, id: BoundaryId) {
        self.0.remove(&id);
    }
    fn render(&mut self, _: &Composition) -> Result<(), GraphicsError> {
        Ok(())
    }
}

/// A row and the badge inside it, which may hang out of the row far enough to show without it.
#[derive(Clone, Copy)]
struct Row {
    id: u64,
    frame: Rect,
    visual: Visual,
    badge: Rect,
    badge_visual: Visual,
}

impl Row {
    fn key(&self) -> NodeKey {
        NodeKey(self.id * 2)
    }

    fn badge_key(&self) -> NodeKey {
        NodeKey(self.id * 2 + 1)
    }

    fn ops(&self, moved_by: Option<Transaction>) -> [RenderOp; 5] {
        [
            RenderOp::Frame(self.key(), self.frame, moved_by),
            RenderOp::Visual(self.key(), self.visual, moved_by),
            RenderOp::SetChildren(self.key(), vec![self.badge_key()]),
            RenderOp::Frame(self.badge_key(), self.badge, moved_by),
            RenderOp::Visual(self.badge_key(), self.badge_visual, moved_by),
        ]
    }
}

struct World {
    random: Random,
    rows: Vec<Row>,
    next_id: u64,
    scrolled: f32,
}

impl World {
    fn new(seed: u64) -> Self {
        let mut world = Self {
            random: Random(seed),
            rows: Vec::new(),
            next_id: 1,
            scrolled: 0.0,
        };
        for place in 0..ROWS {
            let row = world.new_row(place);
            world.rows.push(row);
        }
        world
    }

    fn new_row(&mut self, place: usize) -> Row {
        let id = self.next_id;
        self.next_id += 1;
        Row {
            id,
            frame: Rect::from_xywh(0.0, place as f32 * ROW_HEIGHT, 100.0, ROW_HEIGHT),
            visual: filled(id as u32),
            badge: Rect::from_xywh(5.0, 5.0, 10.0, 10.0),
            badge_visual: filled(0xff_0000 + id as u32),
        }
    }

    fn list(&self) -> [RenderOp; 2] {
        let list = Visual {
            clip: true,
            content_offset: Vector::new(0.0, self.scrolled),
            ..Visual::default()
        };
        [
            RenderOp::SetChildren(LIST, self.rows.iter().map(Row::key).collect()),
            RenderOp::Visual(LIST, list, None),
        ]
    }

    /// The ops that build this list from nothing.
    fn build(&self) -> Vec<RenderOp> {
        self.list()
            .into_iter()
            .chain([RenderOp::Frame(LIST, VIEWPORT, None)])
            .chain(self.rows.iter().flat_map(|row| row.ops(None)))
            .chain([RenderOp::SetRoot(LIST)])
            .collect()
    }

    fn change(&mut self) -> Vec<RenderOp> {
        let moved_by = (self.random.below(2) == 0).then(|| Transaction::new(Spring::snappy()));
        let place = self.random.below(self.rows.len());
        let into_view = self.scrolled - self.rows[place].frame.origin.y;
        match self.random.below(8) {
            0 => {
                self.scrolled = self.random.below(ROWS * ROW_HEIGHT as usize) as f32;
                self.list()[1..].to_vec()
            }
            1 => {
                self.scrolled += self.random.below(60) as f32 - 30.0;
                self.list()[1..].to_vec()
            }
            2 => {
                self.rows[place].visual.z_index = self.random.below(3) as i16;
                self.rows[place].ops(None).to_vec()
            }
            3 => {
                let shown = self.scrolled + self.random.below(80) as f32;
                self.rows[place].frame.origin.y = shown;
                self.rows[place].ops(moved_by).to_vec()
            }
            4 => {
                self.rows[place].badge.origin = Point::new(20.0, into_view + 30.0);
                self.rows[place].ops(moved_by).to_vec()
            }
            5 => {
                self.rows[place].badge_visual.top_layer ^= true;
                self.rows[place].ops(None).to_vec()
            }
            6 => {
                let gone = self.rows.remove(place);
                let faded = Visual {
                    opacity: 0.0,
                    ..gone.visual
                };
                let exit = moved_by.map(|exit| (faded, exit));
                let [children, _] = self.list();
                vec![RenderOp::Remove(gone.key(), exit), children]
            }
            _ => {
                let row = self.new_row(place);
                self.rows.insert(self.random.below(place + 1), row);
                let [children, _] = self.list();
                row.ops(None).into_iter().chain([children]).collect()
            }
        }
    }
}

fn filled(color: u32) -> Visual {
    Visual {
        background: Some(rgb(color)),
        ..Visual::default()
    }
}

/// What the frame shows, in paint order: the list each node drew and the part of it in the clips.
fn shown(composition: &Composition, lists: &Lists) -> Vec<(BoundaryId, Rect, DrawList)> {
    let everywhere = Rect::from_xywh(-1e6, -1e6, 2e6, 2e6);
    let mut open = vec![(Vector::ZERO, everywhere)];
    let mut shown = Vec::new();
    for op in &composition.ops {
        let Some((moved, clip)) = open.last().copied() else {
            panic!("a layer ends that never started");
        };
        match op {
            CompositeOp::PushLayer(props) => {
                let moved = moved + props.transform.apply(Point::ZERO).to_vector();
                let clip = props.clip.map_or(clip, |(rect, _)| {
                    clip.intersection(rect.translate(moved))
                        .unwrap_or(Rect::ZERO)
                });
                open.push((moved, clip));
            }
            CompositeOp::PopLayer => {
                open.pop();
            }
            CompositeOp::Draw(id) => {
                let list = &lists.0[id];
                let filled = list.commands().iter().find_map(|command| match command {
                    graphics::DrawCommand::FillRect(rect, _) => Some(rect.translate(moved)),
                    _ => None,
                });
                let Some(area) = filled else {
                    panic!("every node is one filled rectangle");
                };
                if let Some(area) = area.intersection(clip).filter(|area| !area.size.is_empty()) {
                    shown.push((*id, area, list.clone()));
                }
            }
        }
    }
    shown
}

#[test]
fn a_changed_list_shows_what_a_new_one_would() {
    for seed in 1..=20 {
        let mut world = World::new(seed);
        let (mut tree, mut lists) = (RenderTree::new(TRANSPARENT), Lists::default());
        tree.apply(world.build(), Duration::ZERO, &mut lists);
        let mut now = Duration::ZERO;
        for step in 0..150 {
            tree.prepare(now, &mut lists);
            tree.apply(world.change(), now, &mut lists);
            now += Duration::from_millis(40);
            if step % 3 == 0 {
                tree.prepare(now, &mut lists);
            }
            now += Duration::from_secs(10);
            let (changed, _) = tree.prepare(now, &mut lists);
            let (mut new, mut new_lists) = (RenderTree::new(TRANSPARENT), Lists::default());
            new.apply(world.build(), now, &mut new_lists);
            let (built, _) = new.prepare(now, &mut new_lists);
            let (changed, built) = (shown(&changed, &lists), shown(&built, &new_lists));
            assert!(
                changed == built,
                "seed {seed}, step {step}:\n{changed:#?}\nas new:\n{built:#?}"
            );
        }
    }
}
