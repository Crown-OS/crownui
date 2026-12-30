use accessibility::{
    AccessibilityAction, AccessibilityAdapter, AccessibilityEvent, AccessibilityEvents, Toolkit,
};
use semantics::ActionKind;
use view::Ui;
use windowing::Waker;

/// Keeps screen readers in sync with the semantic tree and forwards their actions.
pub(crate) struct AccessibilityBridge {
    adapter: AccessibilityAdapter,
    events: AccessibilityEvents,
    /// Assistive technology listens, so the semantic tree must follow every frame.
    active: bool,
}

impl AccessibilityBridge {
    pub(crate) fn start(title: &str, ui: &mut Ui, wake: Waker) -> Self {
        let (mut adapter, events) = AccessibilityAdapter::new(title, Toolkit::default(), wake);
        let focus = ui.focused_semantic_id();
        adapter.update(ui.semantic_tree(), focus);
        Self {
            adapter,
            events,
            active: false,
        }
    }

    pub(crate) fn poll(&mut self, ui: &mut Ui) {
        let events: Vec<AccessibilityEvent> = self.events.try_iter().collect();
        for event in events {
            self.receive(event, ui);
        }
    }

    fn receive(&mut self, event: AccessibilityEvent, ui: &mut Ui) {
        match event {
            AccessibilityEvent::Activated => {
                self.active = true;
                let focus = ui.focused_semantic_id();
                self.adapter.update(ui.semantic_tree(), focus);
            }
            AccessibilityEvent::Deactivated => self.active = false,
            AccessibilityEvent::Action(id, action) => {
                let performed = match action {
                    AccessibilityAction::Ui(action) => ui.perform(id, &action),
                    AccessibilityAction::Increment => {
                        ui.perform_capability(id, ActionKind::Increment)
                    }
                    AccessibilityAction::Decrement => {
                        ui.perform_capability(id, ActionKind::Decrement)
                    }
                    AccessibilityAction::Expand => ui.perform_capability(id, ActionKind::Expand),
                    AccessibilityAction::Collapse => {
                        ui.perform_capability(id, ActionKind::Collapse)
                    }
                    AccessibilityAction::ScrollIntoView => ui.scroll_into_view(id),
                    AccessibilityAction::Blur | AccessibilityAction::ShowContextMenu => {
                        tracing::debug!(?id, ?action, "accessibility action not supported yet");
                        Ok(())
                    }
                };
                if let Err(error) = performed {
                    tracing::warn!("accessibility action refused: {error}");
                }
            }
        }
    }

    pub(crate) fn after_frame(&mut self, ui: &mut Ui) {
        if self.active
            && let Some(diff) = ui.take_semantic_diff()
        {
            let focus = ui.focused_semantic_id();
            self.adapter
                .update_if_active(&diff, ui.semantic_tree(), focus);
        }
    }

    pub(crate) fn set_scale(&mut self, scale: f64) {
        self.adapter.set_scale_factor(scale);
    }

    pub(crate) fn set_window_focused(&mut self, focused: bool) {
        self.adapter.set_focus_in_window(focused);
    }
}

#[cfg(test)]
mod tests {
    use std::{sync::mpsc::channel, time::Duration};

    use super::*;
    use semantics::Role;
    use view::component;
    use widgets::text;

    /// An app that shows one name, and the bridge that follows it.
    fn bridged_app() -> (Ui, AccessibilityBridge, impl FnMut(&mut Ui, &str)) {
        let (sender, names) = channel();
        let mut ui = Ui::new(component(move |cx| {
            let name = cx.signal(String::from("first"));
            let _ = sender.send(name);
            text(name)
        }));
        let bridge = AccessibilityBridge::start("test", &mut ui, Box::new(|| {}));
        ui.take_frame();
        ui.take_counters();
        let shown: Vec<_> = names.try_iter().collect();
        let rename = move |ui: &mut Ui, new_name: &str| {
            for name in &shown {
                name.set(ui.cx(), new_name.to_owned());
            }
            ui.update(Duration::ZERO);
            assert!(!ui.take_frame().ops.is_empty());
        };
        (ui, bridge, rename)
    }

    #[test]
    fn frames_rebuild_the_semantic_tree_only_while_assistive_technology_listens() {
        let (mut ui, mut bridge, mut rename) = bridged_app();
        rename(&mut ui, "second");
        bridge.after_frame(&mut ui);
        assert_eq!(ui.take_counters().semantics_rebuilds, 0);

        bridge.receive(AccessibilityEvent::Activated, &mut ui);
        ui.take_counters();
        rename(&mut ui, "third");
        bridge.after_frame(&mut ui);
        assert_eq!(ui.take_counters().semantics_rebuilds, 1);

        bridge.receive(AccessibilityEvent::Deactivated, &mut ui);
        rename(&mut ui, "fourth");
        bridge.after_frame(&mut ui);
        assert_eq!(ui.take_counters().semantics_rebuilds, 0);
    }

    #[test]
    fn activation_brings_the_tree_up_to_date_with_what_changed_unheard() {
        let (mut ui, mut bridge, mut rename) = bridged_app();
        bridge.receive(AccessibilityEvent::Activated, &mut ui);
        bridge.receive(AccessibilityEvent::Deactivated, &mut ui);
        rename(&mut ui, "renamed");
        bridge.after_frame(&mut ui);
        ui.take_counters();

        bridge.receive(AccessibilityEvent::Activated, &mut ui);
        assert_eq!(ui.take_counters().semantics_rebuilds, 1);
        let names = ui
            .semantic_tree()
            .iter()
            .filter(|node| node.role == Role::Text);
        let names: Vec<_> = names.filter_map(|node| node.name.as_deref()).collect();
        assert_eq!(names, ["renamed"]);
    }

    #[test]
    fn a_screen_reader_steps_a_slider_and_opens_a_select() -> Result<(), &'static str> {
        let mut ui = Ui::new(component(|cx| {
            let options = cx.signal(vec!["Slow".to_owned(), "Fast".to_owned()]);
            widgets::vstack((
                widgets::kit::slider(cx.signal(0.5)),
                widgets::kit::select(options, cx.signal(None)),
            ))
        }));
        let mut bridge = AccessibilityBridge::start("test", &mut ui, Box::new(|| {}));
        let found = |ui: &mut Ui, role| {
            ui.semantic_tree()
                .iter()
                .find(|node| node.role == role)
                .cloned()
                .ok_or("the control is not in the tree")
        };
        for (role, action) in [
            (Role::Slider, AccessibilityAction::Increment),
            (Role::ComboBox, AccessibilityAction::Expand),
        ] {
            let id = found(&mut ui, role)?.id;
            bridge.receive(AccessibilityEvent::Action(id, action), &mut ui);
        }
        assert_eq!(found(&mut ui, Role::Slider)?.value.as_deref(), Some("0.51"));
        assert_eq!(found(&mut ui, Role::ComboBox)?.states.expanded, Some(true));
        Ok(())
    }
}
