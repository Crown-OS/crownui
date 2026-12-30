use std::time::Duration;

use geometry::{Color, Rect};
use graphics::{BoundaryId, Composition, DrawList, Renderer};
use rustc_hash::FxHashMap;
use view::{NodeKey, RenderContent, RenderOp, Visual};

use super::{Animated, ContentUses, Nearby, Painted, VisualValues, compose, record};

pub(crate) struct RenderNode {
    pub(crate) children: Vec<NodeKey>,
    pub(crate) parent: Option<NodeKey>,
    pub(crate) exiting: bool,
    pub(crate) frame: Animated<Rect>,
    pub(crate) values: Animated<VisualValues>,
    pub(crate) visual: Visual,
    pub(crate) content: RenderContent,
    pub(crate) needs_record: bool,
    pub(crate) recorded_values: Option<VisualValues>,
    pub(crate) recorded_size: Option<geometry::Size>,
    pub(crate) has_list: bool,
    /// Where the recorded list draws, in the node's own coordinates.
    pub(crate) painted: Painted,
    /// Whether the node is in [`RenderTree::active`].
    active: bool,
    /// Whether it animates where nothing shows it: inside a hidden or transparent ancestor, or
    /// outside a clip.
    pub(super) asleep: bool,
    /// Where the node and its descendants drew when last composed, in its own coordinates;
    /// `None` once anything inside changed, or when a top-layer descendant draws elsewhere.
    pub(crate) subtree: Option<Painted>,
    /// Set for a long list of which clips show a part; `None` once other children may show.
    pub(crate) nearby: Option<Box<Nearby>>,
    /// When `subtree` was last set and last forgotten, on [`RenderTree::tick`].
    pub(crate) cached_at: u64,
    forgotten_at: u64,
}

impl RenderNode {
    fn new() -> Self {
        Self {
            children: Vec::new(),
            parent: None,
            exiting: false,
            frame: Animated::new(Rect::ZERO),
            values: Animated::new(VisualValues::from_visual(&Visual::default())),
            visual: Visual::default(),
            content: RenderContent::None,
            needs_record: true,
            recorded_values: None,
            recorded_size: None,
            has_list: false,
            painted: Painted::Nothing,
            active: false,
            asleep: false,
            subtree: None,
            nearby: None,
            cached_at: 0,
            forgotten_at: 0,
        }
    }
}

/// Counters for one rendered frame.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RenderStats {
    /// Boundaries re-recorded this frame.
    pub recorded: usize,
    /// Nodes in the tree.
    pub nodes: usize,
    /// Whether something is still animating.
    pub animating: bool,
    /// Composite ops the frame was built from.
    pub composite_ops: usize,
}

/// The render thread's retained tree: applies [`RenderOp`]s, runs animations, records changed
/// boundaries into the renderer and composes frames.
pub struct RenderTree {
    pub(crate) nodes: FxHashMap<NodeKey, RenderNode>,
    pub(crate) root: Option<NodeKey>,
    /// Nodes that changed or are animating: the only ones a frame ticks and re-records.
    active: Vec<NodeKey>,
    /// Orders composing against forgetting, so a walk up from a change stops only at a node
    /// already forgotten since it was last composed.
    pub(crate) tick: u64,
    /// Parents that lost a child since [`Self::drop_missing_children`] last ran.
    orphaning: Vec<NodeKey>,
    uses: ContentUses,
    pending_text_releases: Vec<graphics::TextLayoutId>,
    pending_image_releases: Vec<graphics::ImageId>,
    clear_color: Color,
    frame: u64,
    /// Ops of the last composed frame, which the next one is about as long as.
    pub(crate) composed_ops: usize,
}

impl Default for RenderTree {
    fn default() -> Self {
        Self::new(geometry::TRANSPARENT)
    }
}

impl RenderTree {
    /// An empty tree that clears frames to `clear_color`.
    pub fn new(clear_color: Color) -> Self {
        Self {
            nodes: FxHashMap::default(),
            root: None,
            active: Vec::new(),
            tick: 0,
            orphaning: Vec::new(),
            uses: ContentUses::default(),
            pending_text_releases: Vec::new(),
            pending_image_releases: Vec::new(),
            clear_color,
            frame: 0,
            composed_ops: 0,
        }
    }

    /// Applies ops from the UI thread at time `now`.
    pub fn apply<R: Renderer>(
        &mut self,
        ops: impl IntoIterator<Item = RenderOp>,
        now: Duration,
        renderer: &mut R,
    ) {
        for op in ops {
            match op {
                RenderOp::SetRoot(key) => self.root = Some(key),
                RenderOp::SetChildren(key, mut children) => {
                    for child in &children {
                        self.touch(*child).parent = Some(key);
                    }
                    let lingering: Vec<NodeKey> =
                        self.nodes.get(&key).map_or_else(Vec::new, |node| {
                            node.children
                                .iter()
                                .copied()
                                .filter(|child| {
                                    self.nodes.get(child).is_some_and(|child| child.exiting)
                                        && !children.contains(child)
                                })
                                .collect()
                        });
                    children.extend(lingering);
                    let node = self.touch(key);
                    node.children = children;
                    node.nearby = None;
                }
                RenderOp::Remove(key, exit) => match exit {
                    Some((visual, transaction)) if self.nodes.contains_key(&key) => {
                        let node = self.touch(key);
                        {
                            node.values.set(
                                VisualValues::from_visual(&visual),
                                Some(transaction),
                                now,
                            );
                            node.visual = Visual {
                                hidden: false,
                                ..visual
                            };
                            node.exiting = true;
                            node.needs_record = true;
                        }
                    }
                    _ => self.remove_subtree(key, renderer),
                },
                RenderOp::Frame(key, rect, transaction) => {
                    let node = self.touch(key);
                    let size_changed = node.frame.target().size != rect.size;
                    node.frame.set(rect, transaction, now);
                    node.needs_record |= size_changed;
                }
                RenderOp::Visual(key, visual, transaction) => {
                    let node = self.touch(key);
                    let values = VisualValues::from_visual(&visual);
                    node.needs_record |= !node.values.target().paint_equals(&values)
                        || node.visual.hidden != visual.hidden
                        || node.visual.body_edge != visual.body_edge;
                    node.values.set(values, transaction, now);
                    let reordered = node.visual.z_index != visual.z_index;
                    node.visual = visual;
                    let parent = node.parent.filter(|_| reordered);
                    if let Some(parent) = parent.and_then(|parent| self.nodes.get_mut(&parent)) {
                        parent.nearby = None;
                    }
                }
                RenderOp::FinishAnimations => self.finish_animations(),
                RenderOp::Content(key, content) => {
                    self.uses.add(&content);
                    let node = self.touch(key);
                    node.needs_record = true;
                    let replaced = std::mem::replace(&mut node.content, content);
                    self.uses.remove(&replaced);
                }
            }
        }
        self.drop_missing_children();
    }

    /// Whether a node, one that plays its exit included, draws `image`.
    pub(crate) fn draws_image(&self, image: graphics::ImageId) -> bool {
        self.uses.draws_image(image)
    }

    /// Re-records every node that draws `image`, whose pixels changed.
    pub(crate) fn image_changed(&mut self, image: graphics::ImageId) {
        for (&key, node) in &mut self.nodes {
            let draws_image = match &node.content {
                RenderContent::Image(drawn) => *drawn == image,
                RenderContent::Canvas(list) => list.images().any(|drawn| drawn == image),
                RenderContent::Text { .. } | RenderContent::None => false,
            };
            if draws_image {
                node.needs_record = true;
                if !node.active {
                    node.active = true;
                    self.active.push(key);
                }
            }
        }
    }

    /// The node at `key`, created if new, queued for the next frame to tick and re-record.
    fn touch(&mut self, key: NodeKey) -> &mut RenderNode {
        let node = self.nodes.entry(key).or_insert_with(RenderNode::new);
        node.asleep = false;
        if !node.active {
            node.active = true;
            self.active.push(key);
        }
        node
    }

    /// Forgets where `key` and its ancestors drew, up to the first already forgotten since it was
    /// last composed.
    fn forget_subtree(&mut self, key: NodeKey) {
        self.tick += 1;
        let mut child = None;
        let mut current = Some(key);
        while let Some(key) = current {
            let Some(node) = self.nodes.get_mut(&key) else {
                break;
            };
            node.nearby
                .take_if(|nearby| child.is_some_and(|child| !nearby.children.contains(&child)));
            if node.forgotten_at > node.cached_at {
                break;
            }
            node.forgotten_at = self.tick;
            node.subtree = None;
            child = Some(key);
            current = node.parent;
        }
    }

    /// Lands every moving value on its target. The next frame ticks the nodes that were moving,
    /// which removes those that only waited for their exit.
    fn finish_animations(&mut self) {
        for (&key, node) in &mut self.nodes {
            if !node.frame.is_animating() && !node.values.is_animating() {
                continue;
            }
            node.frame.finish();
            node.values.finish();
            node.asleep = false;
            if !node.active {
                node.active = true;
                self.active.push(key);
            }
        }
    }

    /// Records every node again on the next frame, e.g. after the renderer's corner shape changed.
    pub(crate) fn record_all_again(&mut self) {
        for (key, node) in &mut self.nodes {
            node.needs_record = true;
            if !node.active {
                node.active = true;
                self.active.push(*key);
            }
        }
    }

    /// Releases `ids` from the renderer once no node draws them anymore.
    pub fn release_text_when_unused(
        &mut self,
        ids: impl IntoIterator<Item = graphics::TextLayoutId>,
    ) {
        self.pending_text_releases.extend(ids);
    }

    /// Frees `ids` from the renderer once no node draws them anymore.
    pub fn release_images_when_unused(&mut self, ids: impl IntoIterator<Item = graphics::ImageId>) {
        self.pending_image_releases.extend(ids);
    }

    pub(crate) fn release_when_unused(&mut self, releases: crate::batch::Releases) {
        self.release_text_when_unused(releases.text);
        self.release_images_when_unused(releases.images);
    }

    fn flush_releases<R: Renderer>(&mut self, renderer: &mut R) {
        self.pending_text_releases.retain(|id| {
            let keep = self.uses.draws_text(*id);
            if !keep {
                renderer.release_text(*id);
            }
            keep
        });
        self.pending_image_releases.retain(|id| {
            let keep = self.uses.draws_image(*id);
            if !keep {
                renderer.release_image(*id);
            }
            keep
        });
    }

    /// Frees what no node draws anymore and what is only waiting for its exit animation, for a
    /// window nobody sees: it prepares no frame that would do it.
    pub(crate) fn discard_unseen<R: Renderer>(&mut self, renderer: &mut R) {
        let exiting: Vec<NodeKey> = self
            .active
            .iter()
            .copied()
            .filter(|key| self.nodes.get(key).is_some_and(|node| node.exiting))
            .collect();
        for key in exiting {
            self.remove_subtree(key, renderer);
        }
        self.drop_missing_children();
        self.active.retain(|key| self.nodes.contains_key(key));
        self.flush_releases(renderer);
    }

    /// Drops removed nodes from the children of the parents they had, all at once: a cleared list
    /// removes every child of one.
    fn drop_missing_children(&mut self) {
        self.orphaning.sort_unstable();
        self.orphaning.dedup();
        for parent in std::mem::take(&mut self.orphaning) {
            let Some(node) = self.nodes.get_mut(&parent) else {
                continue;
            };
            node.nearby = None;
            let mut children = std::mem::take(&mut node.children);
            children.retain(|child| self.nodes.contains_key(child));
            if let Some(node) = self.nodes.get_mut(&parent) {
                node.children = children;
            }
        }
    }

    fn remove_subtree<R: Renderer>(&mut self, key: NodeKey, renderer: &mut R) {
        let mut stack = vec![key];
        while let Some(current) = stack.pop() {
            let Some(node) = self.nodes.remove(&current) else {
                continue;
            };
            self.uses.remove(&node.content);
            if node.has_list {
                renderer.release_boundary(BoundaryId(current.0));
            }
            if let Some(parent) = node.parent.filter(|parent| self.nodes.contains_key(parent)) {
                self.forget_subtree(parent);
                self.orphaning.push(parent);
            }
            stack.extend(node.children);
        }
    }

    /// Advances animations to `now`, re-records changed boundaries and composes the frame.
    pub fn prepare<R: Renderer>(
        &mut self,
        now: Duration,
        renderer: &mut R,
    ) -> (Composition, RenderStats) {
        self.frame += 1;
        let mut active = std::mem::take(&mut self.active);
        for key in &active {
            self.forget_subtree(*key);
        }
        let mut stats = RenderStats::default();
        let mut exited = Vec::new();
        let mut list = DrawList::new();
        active.retain(|key| {
            let Some(node) = self.nodes.get_mut(key) else {
                return false;
            };
            let moving_frame = node.frame.tick(now);
            let moving_values = node.values.tick(now);
            let moving = moving_frame || moving_values;
            if node.exiting && !moving_values {
                exited.push(*key);
                return false;
            }
            node.active = moving;
            let values = node.values.current();
            let size = node.frame.current().size;
            let paint_changed = node
                .recorded_values
                .is_none_or(|recorded| !recorded.paint_equals(&values));
            let size_changed = node.recorded_size != Some(size);
            if node.needs_record || paint_changed || size_changed {
                list.clear();
                record::record_node(node, &values, size, &mut list);
                let bounds = Rect::new(geometry::Point::ZERO, size);
                let text_area = match &node.content {
                    RenderContent::Text { origin, size, .. } => {
                        bounds.union(Rect::new(*origin, *size))
                    }
                    _ => bounds,
                };
                node.painted = Painted::of_list(&list, text_area);
                if list.is_empty() {
                    if node.has_list {
                        renderer.release_boundary(BoundaryId(key.0));
                        node.has_list = false;
                    }
                } else {
                    renderer.record_boundary(BoundaryId(key.0), &list);
                    node.has_list = true;
                    stats.recorded += 1;
                }
                node.needs_record = false;
                node.recorded_values = Some(values);
                node.recorded_size = Some(size);
            }
            node.active
        });
        self.active = active;
        for key in exited {
            self.remove_subtree(key, renderer);
        }
        self.drop_missing_children();
        self.flush_releases(renderer);
        stats.nodes = self.nodes.len();
        let clear_color = self.clear_color;
        let composition = compose::compose(self, clear_color);
        stats.composite_ops = composition.ops.len();
        self.rest_unseen_animations();
        stats.animating = self.is_animating();
        (composition, stats)
    }

    /// Lets animations that nothing shows go on without frames of their own. A change that shows
    /// them draws one, and the time they are at does not depend on frames.
    fn rest_unseen_animations(&mut self) {
        for key in &self.active {
            if let Some(node) = self.nodes.get_mut(key) {
                node.asleep = !node.exiting && (node.asleep || node.cached_at != self.tick);
            }
        }
    }

    /// Whether any value that can show is still animating.
    pub fn is_animating(&self) -> bool {
        self.active.iter().any(|key| {
            self.nodes.get(key).is_some_and(|node| {
                !node.asleep && (node.frame.is_animating() || node.values.is_animating())
            })
        })
    }

    /// Number of nodes.
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Whether the tree is empty.
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// Frames prepared so far.
    pub fn frame_count(&self) -> u64 {
        self.frame
    }

    /// Introspection for devtools.
    pub fn inspect(&self) -> inspect::RenderTreeSnapshot {
        inspect::RenderTreeSnapshot {
            boundaries: self
                .nodes
                .iter()
                .filter(|(_, node)| node.has_list)
                .map(|(key, _)| inspect::BoundaryInfo {
                    id: key.0,
                    path: String::new(),
                    commands: 0,
                    recorded_at_frame: self.frame,
                })
                .collect(),
            active_animations: self
                .nodes
                .iter()
                .filter(|(_, node)| node.frame.is_animating() || node.values.is_animating())
                .map(|(key, _)| format!("#{}", key.0))
                .collect(),
        }
    }
}
