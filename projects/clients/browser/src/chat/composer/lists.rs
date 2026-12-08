//! Lists in the box: Shift+Enter at the end of a list line starts the next item, Tab and
//! Shift+Tab move an item a level, Backspace after a marker takes it away. The rule is
//! `dusk_protocol::text::list_edit`, shared with the other clients; here it is typed into
//! the box as the user would, so the browser's own undo takes it back in one step.

use dusk_protocol::text::{ListKey, list_edit};
use wasm_bindgen::JsCast;

/// Offset in UTF-16 units, which is what the box counts in, of a byte offset of `text`.
fn units(text: &str, bytes: usize) -> u32 {
    text[..bytes].encode_utf16().count() as u32
}

/// The key a list line may take, from the browser's key name and modifiers.
pub fn list_key(key: &str, shift: bool, other_modifier: bool) -> Option<ListKey> {
    if other_modifier {
        return None;
    }
    match (key, shift) {
        ("Enter", true) => Some(ListKey::Newline),
        ("Backspace", false) => Some(ListKey::Backspace),
        ("Tab", false) => Some(ListKey::Indent),
        ("Tab", true) => Some(ListKey::Outdent),
        _ => None,
    }
}

/// Lets a list line in `area` take `key`. False leaves the key to the browser: not a list
/// line, a selection, or no way to type the change in.
pub fn apply(area: &web_sys::HtmlTextAreaElement, key: ListKey) -> bool {
    let text = area.value();
    let (Ok(Some(start)), Ok(Some(end))) = (area.selection_start(), area.selection_end()) else {
        return false;
    };
    if start != end {
        return false;
    }
    // The caret as a byte offset of the text.
    let mut used = 0;
    let Some(caret) = text
        .char_indices()
        .find(|&(_, c)| {
            let reached = used >= start;
            used += c.len_utf16() as u32;
            reached
        })
        .map(|(at, _)| at)
        .or((used == start).then_some(text.len()))
    else {
        return false;
    };
    let Some(edit) = list_edit(&text, caret, key) else {
        return false;
    };
    let Some(document) = web_sys::window().and_then(|window| window.document()) else {
        return false;
    };
    let document: web_sys::HtmlDocument = document.unchecked_into();
    let _ = area.set_selection_range(units(&text, edit.range.start), units(&text, edit.range.end));
    let done = if edit.text.is_empty() {
        document.exec_command("delete")
    } else {
        document.exec_command_with_show_ui_and_value("insertText", false, &edit.text)
    };
    if !done.unwrap_or(false) {
        return false;
    }
    let mut after = text;
    after.replace_range(edit.range, &edit.text);
    let end = units(&after, edit.caret);
    let _ = area.set_selection_range(end, end);
    true
}
