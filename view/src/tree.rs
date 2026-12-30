use std::fmt::Write;

use geometry::{Point, Vector};
use graphics::TextLayoutId;
use input::{Key, Keybind, KeyboardEvent};
use rustc_hash::FxHashMap;
use slotmap::SlotMap;
use smallvec::SmallVec;

use crate::{
    PointerEvents,
    dirty::DirtyQueues,
    modal::Modal,
    node::{ElementNode, NodeContent, NodeId},
};

/// A node that left the tree since the last frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct RemovedNode {
    pub(crate) id: NodeId,
    pub(crate) rendered: bool,
    pub(crate) text_layout: Option<TextLayoutId>,
    pub(crate) exit: Option<(crate::style::Visual, Option<motion::Curve>)>,
    pub(crate) inside_exit: bool,
}

/// Every mounted element, owned by the context.
#[derive(Default)]
pub struct ElementTree {
    /// Boxed, because a slot map never gives slots back: a closed page keeps one pointer per
    /// element instead of the element.
    nodes: SlotMap<NodeId, Box<ElementNode>>,
    root: Option<NodeId>,
    removed: Vec<RemovedNode>,
    pub(crate) queues: DirtyQueues,
    /// Nodes styled with a platform material, so their shapes are found without a walk.
    pub(crate) material_nodes: Vec<NodeId>,
    /// Nodes by their shortcut, letters lowercased, so a key press finds its target directly.
    shortcuts: FxHashMap<Keybind, SmallVec<[NodeId; 1]>>,
    /// Nodes that own the keyboard, the one on top last.
    pub(crate) modals: Vec<Modal>,
    /// Nodes painted in the top layer, hit-tested before everything else.
    top_layer_nodes: Vec<NodeId>,
    /// Nodes whose window rect moved outside a layout pass (scrolling), for semantics to follow.
    pub(crate) moved_outside_layout: Vec<NodeId>,
    /// The ones among them whose rect an app observes.
    pub(crate) observed_outside_layout: Vec<NodeId>,
    /// Nodes visited while translating scrolled subtrees since the counters were last taken.
    pub(crate) scroll_visits: u32,
}

/// Letters compare case-insensitively (see [`Keybind::matches`]), so shortcuts index lowercase.
fn shortcut_key(keybind: Keybind) -> Keybind {
    match keybind.key {
        Key::Character(letter) => Keybind {
            key: Key::Character(letter.to_ascii_lowercase()),
            modifiers: keybind.modifiers,
        },
        _ => keybind,
    }
}

/// Adds `element`, the child at `index` of the last node in `path`, to a component path.
pub(crate) fn push_segment(path: &mut String, element: &ElementNode, index: usize) {
    if !path.is_empty() {
        path.push_str(" > ");
    }
    path.push_str(element.name);
    // Writing to a `String` cannot fail.
    let _ = match element.key {
        Some(key) => write!(path, "[#{key}]"),
        None if index > 0 => write!(path, "[{index}]"),
        None => Ok(()),
    };
}

impl ElementTree {
    pub(crate) fn insert(&mut self, node: ElementNode) -> NodeId {
        let id = self.nodes.insert(Box::new(node));
        self.mark_layout(id);
        self.mark_render(id);
        id
    }

    /// Queues `id` for the next layout pass and tells its ancestors the write-back must descend.
    pub(crate) fn mark_layout(&mut self, id: NodeId) {
        let Some(node) = self.nodes.get_mut(id) else {
            return;
        };
        if !node.queued.layout {
            node.queued.layout = true;
            self.queues.layout.push(id);
        }
        let mut current = Some(id);
        while let Some(id) = current {
            let Some(node) = self.nodes.get_mut(id) else {
                break;
            };
            if node.queued.needs_visit {
                break;
            }
            node.queued.needs_visit = true;
            current = node.parent;
        }
    }

    /// Queues `id` for the next render-op collection.
    pub(crate) fn mark_render(&mut self, id: NodeId) {
        if let Some(node) = self.nodes.get_mut(id)
            && !node.queued.render
        {
            node.queued.render = true;
            self.queues.render.push(id);
        }
    }

    /// Plays the repeating transitions of nodes already on screen from their first value again.
    /// A node queued for another change will also restart when its sent visual is cleared.
    pub(crate) fn restart_repeating(&mut self) {
        for (id, node) in self.nodes.iter_mut() {
            if node.enter.is_some() && node.sent.visual.take().is_some() && !node.queued.render {
                node.queued.render = true;
                self.queues.render.push(id);
            }
        }
    }

    /// Shifts every descendant of `node` by `delta` in window space, as scrolling does: their
    /// parent-relative rects and the layout engine are untouched, so no layout pass follows.
    pub(crate) fn translate_descendants(&mut self, node: NodeId, delta: Vector) {
        let Some(parent) = self.nodes.get(node) else {
            return;
        };
        let clips = parent.visual.clip;
        let mut stack: Vec<NodeId> = parent.children.clone();
        while let Some(id) = stack.pop() {
            let Some(element) = self.nodes.get_mut(id) else {
                continue;
            };
            self.scroll_visits += 1;
            element.geometry.window_rect = element.geometry.window_rect.translate(delta);
            element.subtree_rect = element.subtree_rect.translate(delta);
            stack.extend(element.children.iter().copied());
            if element.rect_signal.is_some() {
                self.observed_outside_layout.push(id);
            }
            self.moved_outside_layout.push(id);
        }
        if !clips {
            self.mark_layout(node);
        }
    }

    /// Lists `id` among the top-layer nodes, or drops it.
    pub(crate) fn track_top_layer(&mut self, id: NodeId, top_layer: bool) {
        let listed = self.top_layer_nodes.iter().position(|node| *node == id);
        match (top_layer, listed) {
            (true, None) => self.top_layer_nodes.push(id),
            (false, Some(index)) => {
                self.top_layer_nodes.remove(index);
            }
            _ => {}
        }
    }

    /// Whether a layout pass has anything to do.
    pub(crate) fn has_layout_work(&self) -> bool {
        !self.queues.layout.is_empty() || !self.removed.is_empty()
    }

    /// Whether any node waits for layout or for the renderer.
    pub(crate) fn has_dirty(&self) -> bool {
        self.has_layout_work() || !self.queues.render.is_empty()
    }

    /// The nearest transition set on an ancestor of `id`.
    pub(crate) fn inherited_transition(&self, id: NodeId) -> Option<motion::Curve> {
        self.ancestors(id)
            .skip(1)
            .find_map(|ancestor| self.nodes.get(ancestor)?.transition)
    }

    /// Records that `node` activates on `keybind`.
    pub(crate) fn index_shortcut(&mut self, node: NodeId, keybind: Keybind) {
        let targets = self.shortcuts.entry(shortcut_key(keybind)).or_default();
        if !targets.contains(&node) {
            targets.push(node);
        }
    }

    /// The first enabled node whose shortcut `event` presses.
    pub(crate) fn shortcut_target(&self, event: &KeyboardEvent) -> Option<NodeId> {
        let pressed = shortcut_key(Keybind {
            key: event.key,
            modifiers: event.modifiers,
        });
        self.shortcuts.get(&pressed)?.iter().copied().find(|node| {
            self.takes_keys(*node)
                && self.nodes.get(*node).is_some_and(|element| {
                    !element.disabled
                        && element
                            .shortcut
                            .is_some_and(|keybind| keybind.matches(event))
                })
        })
    }

    /// Lists `id` among the material nodes, or drops it.
    pub(crate) fn track_material(&mut self, id: NodeId, has_material: bool) {
        let listed = self.material_nodes.iter().position(|node| *node == id);
        match (has_material, listed) {
            (true, None) => self.material_nodes.push(id),
            (false, Some(index)) => {
                self.material_nodes.swap_remove(index);
            }
            _ => {}
        }
    }

    /// The root element.
    pub fn root(&self) -> Option<NodeId> {
        self.root
    }

    pub(crate) fn set_root(&mut self, root: NodeId) {
        self.root = Some(root);
    }

    /// Looks up a node.
    pub fn get(&self, id: NodeId) -> Option<&ElementNode> {
        self.nodes.get(id).map(Box::as_ref)
    }

    pub(crate) fn get_mut(&mut self, id: NodeId) -> Option<&mut ElementNode> {
        self.nodes.get_mut(id).map(Box::as_mut)
    }

    /// Number of mounted nodes.
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Whether nothing is mounted.
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// Every node, in no particular order.
    pub fn iter(&self) -> impl Iterator<Item = (NodeId, &ElementNode)> + '_ {
        self.nodes.iter().map(|(id, node)| (id, node.as_ref()))
    }

    pub(crate) fn set_children(&mut self, parent: NodeId, children: Vec<NodeId>) {
        for child in &children {
            if let Some(node) = self.nodes.get_mut(*child) {
                node.parent = Some(parent);
            }
        }
        if let Some(node) = self.nodes.get_mut(parent) {
            node.children = children;
            node.dirty.children = true;
        }
        self.mark_layout(parent);
        self.mark_render(parent);
    }

    /// Removes `id` and its descendants; returns how many nodes were removed.
    pub(crate) fn remove_subtree(&mut self, id: NodeId) -> usize {
        let parent = self.nodes.get(id).and_then(|node| node.parent);
        if let Some(parent) = parent.and_then(|parent| self.nodes.get_mut(parent)) {
            parent.children.retain(|child| *child != id);
            parent.dirty.children = true;
        }
        if let Some(parent) = parent {
            self.mark_layout(parent);
            self.mark_render(parent);
        }
        let inherited_curve = self.ancestors(id).find_map(|ancestor| {
            self.nodes
                .get(ancestor)
                .and_then(|element| element.transition)
                .filter(|curve| !curve.repeats())
        });
        let root_exits = self
            .nodes
            .get(id)
            .is_some_and(|element| element.exit.is_some());
        let mut stack = vec![id];
        let mut count = 0;
        while let Some(current) = stack.pop() {
            if let Some(node) = self.nodes.remove(current) {
                let exit = (current == id)
                    .then_some(node.exit.as_ref())
                    .flatten()
                    .map(|props| {
                        let mut style = node.style.clone();
                        style.visual = node.visual;
                        for prop in props {
                            prop.apply(&mut style);
                        }
                        (style.visual, inherited_curve)
                    });
                let text_layout = match &node.content {
                    NodeContent::Text(text) => text.layout,
                    _ => None,
                };
                self.removed.push(RemovedNode {
                    id: current,
                    rendered: node.sent.created,
                    text_layout,
                    exit,
                    inside_exit: root_exits && current != id,
                });
                stack.extend(node.children);
                count += 1;
                if !self.material_nodes.is_empty() {
                    self.material_nodes.retain(|node| *node != current);
                }
                if node.visual.top_layer {
                    self.top_layer_nodes.retain(|node| *node != current);
                }
                if let Some(keybind) = node.shortcut
                    && let Some(targets) = self.shortcuts.get_mut(&shortcut_key(keybind))
                {
                    targets.retain(|target| *target != current);
                }
            }
        }
        count
    }

    pub(crate) fn take_removed(&mut self) -> Vec<RemovedNode> {
        std::mem::take(&mut self.removed)
    }

    /// Ancestors of `id`, nearest first, including `id`.
    pub fn ancestors(&self, id: NodeId) -> impl Iterator<Item = NodeId> + '_ {
        let mut current = Some(id);
        std::iter::from_fn(move || {
            let node = current?;
            current = self.nodes.get(node).and_then(|element| element.parent);
            Some(node)
        })
    }

    /// The component path of `id`, e.g. `vstack > hstack[1] > button`.
    pub fn path(&self, id: NodeId) -> String {
        let mut branch: Vec<NodeId> = self.ancestors(id).collect();
        branch.reverse();
        let mut path = String::new();
        let mut siblings: &[NodeId] = &[];
        for node in branch {
            let Some(element) = self.nodes.get(node) else {
                continue;
            };
            let index = siblings.iter().position(|child| *child == node);
            push_segment(&mut path, element, index.unwrap_or(0));
            siblings = &element.children;
        }
        path
    }

    /// Window-space boxes of the visible nodes that opt back into pointer events under a root with
    /// `pointer-events: none`, or `None` when the root takes pointer events everywhere.
    pub fn input_region(&self) -> Option<Vec<geometry::Rect>> {
        let root = self.root?;
        if self.nodes.get(root)?.style.pointer_events != Some(PointerEvents::None) {
            return None;
        }
        let mut region = Vec::new();
        let mut stack = vec![root];
        while let Some(id) = stack.pop() {
            let Some(node) = self.nodes.get(id) else {
                continue;
            };
            if node.visual.hidden {
                continue;
            }
            if node.style.pointer_events == Some(PointerEvents::Auto) {
                region.push(node.geometry.window_rect);
            }
            stack.extend(node.children.iter().copied());
        }
        Some(region)
    }

    /// The deepest visible node under `point` that takes pointer events, followed by its ancestors.
    pub fn hit_test(&self, point: Point) -> Vec<NodeId> {
        self.hit_test_counted(point, &mut 0)
    }

    /// [`ElementTree::hit_test`], adding the nodes it looked at to `visits`. Top layers
    /// win over the rest of the tree, the one painted last first.
    pub(crate) fn hit_test_counted(&self, point: Point, visits: &mut u32) -> Vec<NodeId> {
        let Some(root) = self.root else {
            return Vec::new();
        };
        let hit_layer = self
            .top_layer_nodes
            .iter()
            .filter(|layer| !self.hidden_by_ancestor(**layer))
            .filter_map(|&layer| {
                let mut path = Vec::new();
                let events = self.inherited_pointer_events(layer);
                self.hit_test_node(layer, point, events, &mut path, visits)
                    .then_some((layer, path))
            })
            .max_by_key(|(layer, _)| self.top_layer_order(*layer));
        if let Some((layer, mut path)) = hit_layer {
            path.reverse();
            path.extend(self.ancestors(layer).skip(1));
            return path;
        }
        let mut path = Vec::new();
        self.hit_test_node(root, point, PointerEvents::Auto, &mut path, visits);
        path.reverse();
        path
    }

    /// Sorts top layers as they paint: a layer after the one that holds it, layers of the same
    /// depth in tree order, siblings by z-index first.
    fn top_layer_order(&self, layer: NodeId) -> (usize, Vec<(i16, usize)>) {
        let mut holders = 0;
        let mut branch = Vec::new();
        for id in self.ancestors(layer) {
            let Some(node) = self.nodes.get(id) else {
                continue;
            };
            holders += usize::from(node.visual.top_layer);
            let siblings = node.parent.and_then(|parent| self.nodes.get(parent));
            let index = siblings
                .and_then(|parent| parent.children.iter().position(|child| *child == id))
                .unwrap_or(0);
            branch.push((node.visual.z_index, index));
        }
        branch.reverse();
        (holders, branch)
    }

    fn hidden_by_ancestor(&self, id: NodeId) -> bool {
        self.ancestors(id).skip(1).any(|ancestor| {
            self.nodes
                .get(ancestor)
                .is_some_and(|node| node.visual.hidden)
        })
    }

    fn inherited_pointer_events(&self, id: NodeId) -> PointerEvents {
        self.ancestors(id)
            .skip(1)
            .find_map(|ancestor| self.nodes.get(ancestor)?.style.pointer_events)
            .unwrap_or(PointerEvents::Auto)
    }

    fn hit_test_node(
        &self,
        id: NodeId,
        point: Point,
        inherited: PointerEvents,
        path: &mut Vec<NodeId>,
        visits: &mut u32,
    ) -> bool {
        let Some(node) = self.nodes.get(id) else {
            return false;
        };
        *visits += 1;
        if node.visual.hidden || !node.subtree_rect.contains(point) {
            return false;
        }
        let events = node.style.pointer_events.unwrap_or(inherited);
        let inside = events == PointerEvents::Auto && node.geometry.window_rect.contains(point);
        if node.visual.clip && !node.geometry.window_rect.contains(point) {
            return false;
        }
        path.push(id);
        let child_of = |child: &NodeId| self.nodes.get(*child);
        let stacked = node
            .children
            .iter()
            .any(|child| child_of(child).is_some_and(|child| child.visual.z_index != 0));
        if stacked {
            let mut ordered: Vec<NodeId> = node
                .children
                .iter()
                .copied()
                .filter(|child| child_of(child).is_some_and(|child| !child.visual.top_layer))
                .collect();
            ordered.sort_by_key(|child| child_of(child).map_or(0, |child| child.visual.z_index));
            for child in ordered.iter().rev() {
                if self.hit_test_node(*child, point, events, path, visits) {
                    return true;
                }
            }
        } else {
            for child in node.children.iter().rev() {
                if child_of(child).is_some_and(|child| child.visual.top_layer) {
                    continue;
                }
                if self.hit_test_node(*child, point, events, path, visits) {
                    return true;
                }
            }
        }
        if inside {
            return true;
        }
        path.pop();
        false
    }
}
