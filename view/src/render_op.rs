use geometry::{Point, Rect, Size};
use graphics::{DrawList, ImageId, TextLayoutId};
use motion::{MotionPolicy, Transaction};
use slotmap::Key;
use windowing::{CursorIcon, MaterialShape, SurfaceState};

use crate::{
    NodeId,
    node::{ElementNode, Enter, NodeContent},
    style::{BodyEdge, Visual},
    tree::ElementTree,
};

/// A render-thread node identity derived from the element's id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeKey(pub u64);

impl NodeKey {
    pub(crate) fn of(node: NodeId) -> Self {
        Self(node.data().as_ffi())
    }
}

/// What a render node draws inside its box.
#[derive(Debug, Clone, PartialEq)]
pub enum RenderContent {
    /// Nothing.
    None,
    /// Shaped text with its top-left corner at `origin` (node-relative).
    Text {
        /// Layout to draw.
        layout: TextLayoutId,
        /// Node-relative origin.
        origin: Point,
        /// Extent of the shaped lines, which may exceed the node's box.
        size: Size,
    },
    /// Custom drawing in node-relative coordinates.
    Canvas(DrawList),
    /// An image filling the node.
    Image(ImageId),
}

/// One change for the render thread.
#[derive(Debug, Clone, PartialEq)]
pub enum RenderOp {
    /// The tree's root.
    SetRoot(NodeKey),
    /// A node's children, in paint order before z-index.
    SetChildren(NodeKey, Vec<NodeKey>),
    /// A node and its descendants went away; with an exit visual, they stay drawn until it is reached.
    Remove(NodeKey, Option<(Visual, Transaction)>),
    /// A node's parent-relative frame, animated when a transaction is given.
    Frame(NodeKey, Rect, Option<Transaction>),
    /// A node's visual, animated when a transaction is given.
    Visual(NodeKey, Visual, Option<Transaction>),
    /// Everything that moves lands on its target, and what plays its exit goes away.
    FinishAnimations,
    /// A node's content.
    Content(NodeKey, RenderContent),
}

/// Everything the UI thread hands over for one frame.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct UiFrame {
    /// Tree changes in order.
    pub ops: Vec<RenderOp>,
    /// Surface state to commit with the frame (materials).
    pub surface: Option<SurfaceState>,
    /// New cursor, when it changed.
    pub cursor: Option<CursorIcon>,
    /// Images to upload before drawing.
    pub images: Vec<crate::cx::ImageUpload>,
    /// Images to free once no node draws them.
    pub image_releases: Vec<ImageId>,
}

impl UiFrame {
    /// Whether nothing changed.
    pub fn is_empty(&self) -> bool {
        self.ops.is_empty()
            && self.surface.is_none()
            && self.cursor.is_none()
            && self.images.is_empty()
            && self.image_releases.is_empty()
    }
}

impl ElementTree {
    /// Emits ops for every queued change since the last call; `material_edge` is how bodies under
    /// a platform material meet their edge, `policy` decides which changes move, and `snap_frames`
    /// places every changed frame at once, as a window resize must. Returns how many nodes it
    /// visited.
    pub(crate) fn collect_render_ops(
        &mut self,
        explicit: Option<Transaction>,
        policy: MotionPolicy,
        snap_frames: bool,
        emulate_materials: bool,
        material_edge: BodyEdge,
        ops: &mut Vec<RenderOp>,
    ) -> u32 {
        let Some(root) = self.root() else {
            return 0;
        };
        let queue = std::mem::take(&mut self.queues.render);
        let mut root_created = false;
        let mut visited = 0;
        for id in queue {
            let inherited = self.inherited_transition(id);
            let Some(element) = self.get_mut(id) else {
                continue;
            };
            element.queued.render = false;
            visited += 1;
            let key = NodeKey::of(id);
            let curve = element.transition.or(inherited);
            let declared = curve.map(Transaction::new);
            let written = explicit.or(declared);
            let transaction = written.and_then(|written| written.under(policy));
            let newly_created = !element.sent.created;
            let body_edge = match element.style.material {
                Some(_) => material_edge,
                None => BodyEdge::Antialiased,
            };
            if newly_created {
                element.sent.created = true;
                root_created |= id == root;
            }
            let material = element.style.material.filter(|_| emulate_materials);
            let for_display = |visual: Visual| {
                let visual = Visual {
                    body_edge,
                    ..visual
                };
                match material {
                    Some(material) => emulated_material(visual, &material),
                    None => visual,
                }
            };
            if element.sent.visual.is_none()
                && let Some((start, entering)) = enter_transition(element, written, declared)
                && let Some(transition) = entering.under(policy)
            {
                let target = for_display(element.visual);
                ops.push(RenderOp::Visual(key, for_display(start), None));
                ops.push(RenderOp::Visual(key, target, Some(transition)));
                element.sent.visual = Some(target);
                element.dirty.visual = false;
            }
            if element.dirty.frame || newly_created {
                let rect = element.geometry.rect;
                if element.sent.frame != Some(rect) {
                    let animate = if newly_created || snap_frames {
                        None
                    } else {
                        transaction.filter(|transaction| !transaction.curve.repeats())
                    };
                    ops.push(RenderOp::Frame(key, rect, animate));
                    element.sent.frame = Some(rect);
                }
                element.dirty.frame = false;
            }
            if element.dirty.visual || newly_created {
                let visual = for_display(element.visual);
                if element.sent.visual != Some(visual) {
                    if let Some(previous) = element.sent.visual {
                        if let Some(change) = written.filter(|change| change.curve.repeats()) {
                            element.enter.get_or_insert_with(|| {
                                Enter::Previous(Box::new((previous, change)))
                            });
                        } else {
                            element.enter = None;
                        }
                    }
                    let animate = if newly_created { None } else { transaction };
                    ops.push(RenderOp::Visual(key, visual, animate));
                    element.sent.visual = Some(visual);
                }
                element.dirty.visual = false;
            }
            if element.dirty.content || newly_created {
                let origin = Point::new(
                    element.style.layout.padding.left,
                    element.style.layout.padding.top,
                );
                let content = match &mut element.content {
                    NodeContent::Container => RenderContent::None,
                    NodeContent::Text(text) => match text.layout {
                        Some(layout) => RenderContent::Text {
                            layout,
                            origin,
                            size: text.drawn_size,
                        },
                        None => RenderContent::None,
                    },
                    NodeContent::Canvas(canvas) => {
                        RenderContent::Canvas(std::mem::take(&mut canvas.list))
                    }
                    NodeContent::Image(image) => RenderContent::Image(image.image),
                };
                ops.push(RenderOp::Content(key, content));
                element.dirty.content = false;
            }
            if element.dirty.children || newly_created {
                ops.push(RenderOp::SetChildren(
                    key,
                    element
                        .children
                        .iter()
                        .map(|child| NodeKey::of(*child))
                        .collect(),
                ));
            }
            element.dirty.children = false;
        }
        if root_created {
            ops.push(RenderOp::SetRoot(NodeKey::of(root)));
        }
        visited
    }

    /// Every visible node with a platform material.
    pub(crate) fn node_materials(&self) -> Vec<(NodeKey, windowing::Material)> {
        self.material_nodes
            .iter()
            .filter_map(|node| {
                let element = self.get(*node)?;
                let material = element.style.material?;
                (!element.visual.hidden).then_some((NodeKey::of(*node), material))
            })
            .collect()
    }

    /// Window-space shapes of every node with a platform material, and the first material.
    pub(crate) fn material_shapes(&self) -> (Option<windowing::Material>, Vec<MaterialShape>) {
        let mut material = None;
        let shapes = self
            .material_nodes
            .iter()
            .filter_map(|node| self.get(*node))
            .filter_map(|element| {
                let node_material = element.style.material?;
                material.get_or_insert(node_material);
                (!element.visual.hidden).then_some(MaterialShape {
                    rect: element.geometry.window_rect,
                    radii: element.visual.radii,
                })
            })
            .collect();
        (material, shapes)
    }
}

fn enter_transition(
    element: &mut ElementNode,
    written: Option<Transaction>,
    declared: Option<Transaction>,
) -> Option<(Visual, Transaction)> {
    let props = match element.enter.as_ref()? {
        Enter::Previous(repeat) => return Some(**repeat),
        Enter::Style(props) => props,
    };
    let mut start = element.style.clone();
    start.visual = element.visual;
    for prop in props {
        prop.apply(&mut start);
    }
    let repeating = declared.filter(|change| change.curve.repeats());
    let transition = repeating
        .or(written)
        .unwrap_or(Transaction::new(motion::Spring::smooth()));
    let entry = (start.visual, transition);
    if repeating.is_none() {
        element.enter = transition
            .curve
            .repeats()
            .then(|| Enter::Previous(Box::new(entry)));
    }
    Some(entry)
}

/// Approximates a compositor material in-app: backdrop blur plus the material's tint.
fn emulated_material(mut visual: Visual, material: &windowing::Material) -> Visual {
    if let Some(blur) = material.blur {
        visual.backdrop_blur = visual.backdrop_blur.max(blur.radius);
        visual.background = visual.background.or(Some(blur.tint));
    }
    if visual.radii.is_zero() {
        visual.radii = geometry::CornerRadii::uniform(material.corner_radius);
    }
    visual
}
