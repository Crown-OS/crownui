use geometry::Rect;
use semantics::{ActionKind, Role, SemanticId, SemanticNode, SemanticTree, States};

use crate::{
    NodeId,
    handler::ListenerKind,
    node::NodeContent,
    tree::{ElementTree, push_segment},
};

/// Walks the element tree in reading order and collects its semantic nodes.
struct SemanticsBuilder<'tree> {
    tree: &'tree ElementTree,
    focused: Option<NodeId>,
    viewport: Rect,
    nodes: Vec<SemanticNode>,
    /// Component path of the element being visited.
    path: String,
}

impl SemanticsBuilder<'_> {
    /// Adds `id`, the child at `index` of its parent, and its descendants; the ids of the topmost
    /// semantic nodes among them go to `siblings`.
    fn collect(&mut self, id: NodeId, index: usize, siblings: &mut Vec<SemanticId>) {
        let Some(element) = self.tree.get(id).filter(|element| element.is_shown()) else {
            return;
        };
        let parent_path = self.path.len();
        push_segment(&mut self.path, element, index);
        let role = element.semantics.role.unwrap_or(element.role);
        let interactive = element.listeners.iter().any(|listener| {
            matches!(
                listener.kind(),
                ListenerKind::Click
                    | ListenerKind::DoubleClick
                    | ListenerKind::ContextMenu
                    | ListenerKind::LongPress
                    | ListenerKind::DragStart
                    | ListenerKind::Input
                    | ListenerKind::TextInput
            )
        });
        let meaningful = role != Role::Group
            || element.semantics.label.is_some()
            || interactive
            || element.semantics.focusable == Some(true)
            || element.style.layout.overflow == layouting::Overflow::Scroll;
        if !meaningful {
            for (index, child) in element.children.iter().enumerate() {
                self.collect(*child, index, siblings);
            }
            self.path.truncate(parent_path);
            return;
        }
        let mut node = SemanticNode::new(element.semantic_id, role);
        node.value = element.semantics.value.clone();
        node.description = element.semantics.description.clone();
        node.bounds = element.geometry.window_rect;
        node.path.clone_from(&self.path);
        node.states = States {
            focused: self.focused == Some(id),
            focusable: element.is_focusable(),
            disabled: element.disabled,
            checked: element.semantics.checked,
            expanded: element.expanded,
            selected: false,
            secure: element.semantics.secure,
            offscreen: self
                .viewport
                .intersection(element.geometry.window_rect)
                .is_none(),
        };
        node.actions = element
            .listeners
            .iter()
            .filter_map(|listener| match listener.kind() {
                ListenerKind::Click => Some(ActionKind::Click),
                ListenerKind::DoubleClick => Some(ActionKind::DoubleClick),
                ListenerKind::ContextMenu => Some(ActionKind::ContextMenu),
                ListenerKind::LongPress => Some(ActionKind::LongPress),
                ListenerKind::DragStart | ListenerKind::Drag => Some(ActionKind::Drag),
                ListenerKind::Input | ListenerKind::TextInput => Some(ActionKind::SetValue),
                _ => None,
            })
            .collect();
        if node.states.focusable {
            node.actions.push(ActionKind::Focus);
        }
        if element.style.layout.overflow == layouting::Overflow::Scroll {
            node.actions.push(ActionKind::Scroll);
        }
        if role == Role::Slider && !element.disabled && element.listens_to(ListenerKind::KeyDown) {
            node.actions
                .extend([ActionKind::Increment, ActionKind::Decrement]);
        }
        if !element.disabled && element.listens_to(ListenerKind::Click) {
            node.actions.extend(element.expanded.map(|expanded| {
                if expanded {
                    ActionKind::Collapse
                } else {
                    ActionKind::Expand
                }
            }));
        }
        node.actions.dedup();
        let descendants = self.nodes.len();
        if !matches!(element.content, NodeContent::Text(_)) && !atomic(role) {
            for (index, child) in element.children.iter().enumerate() {
                self.collect(*child, index, &mut node.children);
            }
        }
        self.path.truncate(parent_path);
        let holds_controls = role == Role::Group
            && self.nodes[descendants..]
                .iter()
                .any(|descendant| !descendant.actions.is_empty());
        if role == Role::Group && interactive && !holds_controls {
            node.role = Role::Button;
            node.children.clear();
            self.nodes.truncate(descendants);
        }
        let named_by_content = name_from_content(node.role) || (interactive && !holds_controls);
        node.name = element
            .semantics
            .label
            .clone()
            .or_else(|| match &element.content {
                NodeContent::Text(text) => Some(text.text.clone()),
                _ if named_by_content => self.tree.descendant_text(id),
                _ => None,
            });
        siblings.push(node.id);
        self.nodes.push(node);
    }
}

impl ElementTree {
    /// Builds the semantic tree: meaningful nodes are kept, plain containers are flattened.
    pub(crate) fn build_semantics(
        &self,
        focused: Option<NodeId>,
        viewport: Rect,
    ) -> (Option<SemanticId>, Vec<SemanticNode>) {
        let Some(root) = self.root() else {
            return (None, Vec::new());
        };
        let mut builder = SemanticsBuilder {
            tree: self,
            focused,
            viewport,
            nodes: Vec::new(),
            path: String::new(),
        };
        let mut window = SemanticNode::new(SemanticId(0), Role::Window);
        window.bounds = viewport;
        window.path = "window".into();
        builder.collect(root, 0, &mut window.children);
        let mut nodes = builder.nodes;
        nodes.push(window);
        (Some(SemanticId(0)), nodes)
    }

    fn descendant_text(&self, id: NodeId) -> Option<String> {
        let mut parts = Vec::new();
        let mut stack = vec![id];
        while let Some(current) = stack.pop() {
            let Some(element) = self.get(current).filter(|element| element.is_shown()) else {
                continue;
            };
            // A tooltip describes its anchor; its text is not part of the anchor's name.
            if current != id && element.semantics.role.unwrap_or(element.role) == Role::Tooltip {
                continue;
            }
            if let NodeContent::Text(text) = &element.content {
                parts.push(text.text.clone());
            }
            stack.extend(element.children.iter().rev().copied());
        }
        (!parts.is_empty()).then(|| parts.join(" "))
    }
}

/// ARIA roles whose accessible name comes from their content when no label is set.
fn name_from_content(role: Role) -> bool {
    matches!(
        role,
        Role::Button
            | Role::Link
            | Role::MenuItem
            | Role::Tab
            | Role::Heading
            | Role::Checkbox
            | Role::Switch
            | Role::RadioButton
    )
}

/// Roles exposed as a single node: their descendants only contribute the name.
fn atomic(role: Role) -> bool {
    matches!(
        role,
        Role::Button
            | Role::Link
            | Role::MenuItem
            | Role::Tab
            | Role::TextField
            | Role::SearchField
            | Role::Switch
            | Role::Checkbox
    )
}

pub(crate) fn rebuild(
    tree: &ElementTree,
    semantic: &mut SemanticTree,
    focused: Option<NodeId>,
    viewport: Rect,
) -> semantics::SemanticDiff {
    let (root, nodes) = tree.build_semantics(focused, viewport);
    semantic.replace(root, nodes)
}
