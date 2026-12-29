use input::Modifiers;
use windowing::HostPlatform;

use super::text_edit::Motion;

/// A presentation override must never change what the user's command key does.
pub(crate) struct EditCommands {
    pub(crate) shortcut: bool,
    pub(crate) suppress_text: bool,
    pub(crate) previous: Motion,
    pub(crate) next: Motion,
}

impl EditCommands {
    pub(crate) fn for_host(host: HostPlatform, modifiers: Modifiers) -> Self {
        // Windows can report AltGr as Ctrl+Alt. Its printable text still belongs to the editor.
        let alt_graph = modifiers.alt_key
            && modifiers.ctrl_key
            && !modifiers.meta_key
            && host != HostPlatform::Mac;
        let suppress_text = (modifiers.ctrl_key || modifiers.meta_key) && !alt_graph;
        let (shortcut, by_word) = match host {
            HostPlatform::Mac => (modifiers.meta_key, modifiers.alt_key),
            HostPlatform::Headless => (
                modifiers.ctrl_key || modifiers.meta_key,
                modifiers.ctrl_key || modifiers.alt_key,
            ),
            _ => (modifiers.ctrl_key, modifiers.ctrl_key),
        };
        let (previous, next) = if host == HostPlatform::Mac && shortcut {
            (Motion::Start, Motion::End)
        } else if by_word {
            (Motion::PreviousWord, Motion::NextWord)
        } else {
            (Motion::PreviousGrapheme, Motion::NextGrapheme)
        };
        Self {
            shortcut: shortcut && !alt_graph,
            suppress_text,
            previous,
            next,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alt_graph_does_not_dispatch_a_clipboard_shortcut() {
        let modifiers = Modifiers {
            ctrl_key: true,
            alt_key: true,
            ..Modifiers::default()
        };
        for host in [HostPlatform::Windows, HostPlatform::Linux] {
            let commands = EditCommands::for_host(host, modifiers);
            assert!(!commands.suppress_text && !commands.shortcut);
        }
    }
}
