use std::time::Duration;

use reactive::ScopeId;
use view::Cx;

/// Asks for an animation frame on behalf of `scope`. Event handlers run in the root scope, so a
/// frame they ask for directly would still arrive after the component and its signals are gone.
pub(crate) fn request_frame_in(
    cx: &mut Cx,
    scope: ScopeId,
    callback: impl FnOnce(&mut Cx, Duration) + 'static,
) {
    let caller = cx.set_current_scope(scope);
    cx.request_animation_frame(callback);
    cx.set_current_scope(caller);
}
