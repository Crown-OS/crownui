use geometry::Rect;

use super::{
    Painted, VisualValues,
    compose::{Placement, placed, transform_origin},
    record::box_bounds,
    tree::RenderNode,
};

/// Whether `node`, composed at `placement`, animates only where nothing shows it: outside
/// `visible`, the part of its parent's content that ancestors' clips let through.
pub(super) fn animates_outside(node: &RenderNode, placement: Placement, visible: Rect) -> bool {
    node.values.is_animating()
        && reach(node, placement).is_some_and(|reach| reach.clipped(visible) == Painted::Nothing)
}

/// Where the running animations of `node` make it draw until something else changes, in its
/// parent's coordinates. `None` when they move it or what is in it, or while it is transparent:
/// what its children draw is not known then.
fn reach(node: &RenderNode, placement: Placement) -> Option<Painted> {
    let values = node.values.current();
    if node.frame.is_animating()
        || !node.values.holds(VisualValues::extent)
        || values.opacity <= 0.0
    {
        return None;
    }
    let own_box = Painted::rect(box_bounds(&values, node.frame.current().size));
    let painted = placed(node.subtree?.union(own_box), placement);
    if node.values.holds(|values| values.rotate) {
        return Some(painted);
    }
    let (transform, tilt) = placement;
    let pivot = transform.apply(transform_origin(node));
    tilt.is_none().then(|| painted.turned_about(pivot))
}
