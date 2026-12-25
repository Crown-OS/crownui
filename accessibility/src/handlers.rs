use accesskit::{ActionHandler, ActionRequest, ActivationHandler, DeactivationHandler, TreeUpdate};
use crossbeam_channel::{Receiver, Sender};

use crate::{AccessibilityEvent, action_request_to_ui, event::EventSender};

/// Answers AccessKit's initial-tree request from the latest full tree the UI thread sent.
pub(crate) struct InitialTreeProvider {
    latest_tree: Option<TreeUpdate>,
    full_trees: Receiver<TreeUpdate>,
    activations: Sender<()>,
    events: EventSender,
}

impl InitialTreeProvider {
    pub(crate) fn new(
        full_trees: Receiver<TreeUpdate>,
        activations: Sender<()>,
        events: EventSender,
    ) -> Self {
        Self {
            latest_tree: None,
            full_trees,
            activations,
            events,
        }
    }
}

impl ActivationHandler for InitialTreeProvider {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        if let Some(newest) = self.full_trees.try_iter().last() {
            self.latest_tree = Some(newest);
        }
        let _ = self.activations.send(());
        self.events.send(AccessibilityEvent::Activated);
        self.latest_tree.clone()
    }
}

/// Forwards AccessKit action requests to the UI thread.
pub(crate) struct ActionForwarder {
    events: EventSender,
}

impl ActionForwarder {
    pub(crate) fn new(events: EventSender) -> Self {
        Self { events }
    }
}

impl ActionHandler for ActionForwarder {
    fn do_action(&mut self, request: ActionRequest) {
        if let Some((target, action)) = action_request_to_ui(&request) {
            self.events.send(AccessibilityEvent::Action(target, action));
        }
    }
}

/// Tells the UI thread that assistive technology stopped listening.
pub(crate) struct DeactivationNotifier {
    events: EventSender,
}

impl DeactivationNotifier {
    pub(crate) fn new(events: EventSender) -> Self {
        Self { events }
    }
}

impl DeactivationHandler for DeactivationNotifier {
    fn deactivate_accessibility(&mut self) {
        self.events.send(AccessibilityEvent::Deactivated);
    }
}

#[cfg(test)]
mod tests {
    use accesskit::{Action, NodeId, TreeId};
    use semantics::{SemanticId, UiAction};

    use super::*;
    use crate::AccessibilityAction;

    #[test]
    fn a_request_reaches_the_ui_thread_and_wakes_it() {
        let (event_sender, events) = crossbeam_channel::unbounded();
        let (wake_sender, wakes) = crossbeam_channel::unbounded();
        let mut forwarder = ActionForwarder::new(EventSender::new(event_sender, move || {
            let _ = wake_sender.send(());
        }));
        forwarder.do_action(ActionRequest {
            action: Action::Click,
            target_tree: TreeId::ROOT,
            target_node: NodeId(7),
            data: None,
        });
        assert_eq!(wakes.try_iter().count(), 1);
        assert_eq!(
            events.try_iter().collect::<Vec<_>>(),
            [AccessibilityEvent::Action(
                SemanticId(7),
                AccessibilityAction::Ui(UiAction::Click)
            )]
        );
    }
}
