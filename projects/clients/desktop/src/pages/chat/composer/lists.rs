//! Lists in the box: Shift+Enter at the end of a list line starts the next item, Tab and
//! Shift+Tab move an item a level, Backspace after a marker takes it away. The box stays
//! plain text; the rule is `dusk_protocol::text::list_edit`, shared with the other clients.

use dusk_protocol::text::{ListKey, list_edit};
use gpui_kit::*;

use crate::workspace::Workspace;

/// The keys of the box a list line may take over, and what each does there.
pub fn list_key(keystroke: &Keystroke) -> Option<ListKey> {
    let keys = &keystroke.modifiers;
    if keys.control || keys.alt || keys.platform || keystroke.is_ime_in_progress() {
        return None;
    }
    match (keystroke.key.as_str(), keys.shift) {
        ("enter", true) => Some(ListKey::Newline),
        ("backspace", false) => Some(ListKey::Backspace),
        ("tab", false) => Some(ListKey::Indent),
        ("tab", true) => Some(ListKey::Outdent),
        _ => None,
    }
}

impl Workspace {
    /// Lets a list line in the box take `key`: one edit, one step of undo. False leaves
    /// the key its own meaning.
    pub fn list_edit(&mut self, key: ListKey, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.composer.update(cx, |composer, cx| {
            let selected = composer.selected_range();
            if !selected.is_empty() {
                return false;
            }
            let Some(edit) = list_edit(&composer.value(), selected.start, key) else {
                return false;
            };
            composer.set_selected_range(edit.range, cx);
            composer.replace(edit.text, window, cx);
            composer.set_selected_range(edit.caret..edit.caret, cx);
            true
        })
    }
}
