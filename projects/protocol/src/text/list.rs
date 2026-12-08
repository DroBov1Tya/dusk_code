//! Markdown lists as the message box continues them: a plain-text rule shared by the
//! clients. The box stays plain text; the keys only write or take away the markers
//! (`1. `, `- `, `- [ ] `) a person would type by hand.
//!
//! `list_edit` is the whole decision: the text, the caret and the key in, one edit out
//! (a range to replace, its new text and where the caret goes) or `None` when the key
//! keeps its own meaning. Offsets are bytes. One edit is one undo step in the box.

use std::ops::Range;

/// A key the box lets a list line take over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListKey {
    /// The key that starts a new line (Shift+Enter).
    Newline,
    /// Backspace.
    Backspace,
    /// Tab.
    Indent,
    /// Shift+Tab.
    Outdent,
}

/// What a list key does to the text: `range` is replaced with `text`, the caret goes to
/// `caret` (a byte offset of the new text).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListEdit {
    pub range: Range<usize>,
    pub text: String,
    pub caret: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Marker {
    Ordered { number: u64, delimiter: char },
    Bullet(char),
}

/// One line read as a list item.
#[derive(Debug, Clone, Copy)]
struct Item {
    /// Start of the line.
    start: usize,
    /// Where the indentation ends and the marker begins.
    indent_end: usize,
    marker: Marker,
    /// The marker's own end, the space after it not included (the digits and `.`).
    marker_end: usize,
    /// Where the text of the item begins: after the marker, its space and a task's box.
    content: usize,
    /// End of the line, its newline not included.
    end: usize,
    task: bool,
}

impl Item {
    fn indent(&self) -> usize {
        self.indent_end - self.start
    }

    /// Width of the marker and its space: what a nested item aligns under.
    fn width(&self) -> usize {
        self.marker_end + 1 - self.indent_end
    }

    fn empty(&self, text: &str) -> bool {
        text[self.content..self.end].trim().is_empty()
    }
}

/// Reads the line holding `at` as a list item: indentation, a marker (`N.`, `N)`, `-`,
/// `*`, `+`) and a space after it. `1.` alone, or `---`, is not an item.
fn item_at(text: &str, at: usize) -> Option<Item> {
    let start = text[..at].rfind('\n').map_or(0, |i| i + 1);
    let end = text[at..].find('\n').map_or(text.len(), |i| at + i);
    let line = &text[start..end];
    let indent = line.len() - line.trim_start_matches([' ', '\t']).len();
    let rest = &line[indent..];
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    let (marker, len) = if digits > 0 && digits <= 9 {
        let delimiter = rest[digits..]
            .chars()
            .next()
            .filter(|c| matches!(c, '.' | ')'))?;
        let number = rest[..digits].parse().ok()?;
        (Marker::Ordered { number, delimiter }, digits + 1)
    } else {
        let bullet = rest
            .chars()
            .next()
            .filter(|c| matches!(c, '-' | '*' | '+'))?;
        (Marker::Bullet(bullet), 1)
    };
    if rest.as_bytes().get(len) != Some(&b' ') {
        return None;
    }
    let marker_end = start + indent + len;
    let mut content = marker_end + 1;
    let task = matches!(marker, Marker::Bullet(_))
        && matches!(
            &text.as_bytes()[content..end],
            [b'[', b' ' | b'x' | b'X', b']', b' ', ..]
        );
    if task {
        content += 4;
    }
    Some(Item {
        start,
        indent_end: start + indent,
        marker,
        marker_end,
        content,
        end,
        task,
    })
}

/// Whether `at` is inside a fenced code block: an odd number of fences above its line.
fn in_fence(text: &str, at: usize) -> bool {
    let start = text[..at].rfind('\n').map_or(0, |i| i + 1);
    let fences = text[..start]
        .lines()
        .filter(|line| {
            let line = line.trim_start();
            line.starts_with("```") || line.starts_with("~~~")
        })
        .count();
    fences % 2 == 1
}

/// The line before the one starting at `start`, as that line's start.
fn previous_line(text: &str, start: usize) -> Option<usize> {
    (start > 0).then(|| text[..start - 1].rfind('\n').map_or(0, |i| i + 1))
}

/// The nearest item above the line at `start` indented exactly `indent` (a sibling), or,
/// with `outer`, the nearest indented less than `indent` (the parent). Deeper items are
/// passed; a plain line ends the search.
fn above(text: &str, start: usize, indent: usize, outer: bool) -> Option<Item> {
    let mut at = start;
    while let Some(line) = previous_line(text, at) {
        let item = item_at(text, line)?;
        if item.indent() < indent {
            return outer.then_some(item);
        }
        if item.indent() == indent && !outer {
            return Some(item);
        }
        at = line;
    }
    None
}

fn ordered(item: &Item) -> Option<(u64, char)> {
    match item.marker {
        Marker::Ordered { number, delimiter } => Some((number, delimiter)),
        Marker::Bullet(_) => None,
    }
}

/// What a new item after `item` starts with, after its indentation.
fn next_marker(item: &Item) -> String {
    match item.marker {
        Marker::Ordered { number, delimiter } => format!("{}{delimiter} ", number + 1),
        Marker::Bullet(bullet) if item.task => format!("{bullet} [ ] "),
        Marker::Bullet(bullet) => format!("{bullet} "),
    }
}

/// What `key` does at `caret` (no selection), or `None` where the key keeps its meaning:
/// off a list line, inside a code fence, or with the caret before the item's text.
pub fn list_edit(text: &str, caret: usize, key: ListKey) -> Option<ListEdit> {
    if caret > text.len() || !text.is_char_boundary(caret) || in_fence(text, caret) {
        return None;
    }
    let item = item_at(text, caret)?;
    match key {
        ListKey::Newline => newline(text, caret, &item),
        // Right after a marker with nothing after it, the whole marker goes.
        ListKey::Backspace => {
            (caret == item.content && item.content == item.end).then(|| ListEdit {
                range: item.indent_end..item.content,
                text: String::new(),
                caret: item.indent_end,
            })
        }
        ListKey::Indent => move_item(text, caret, &item, true),
        ListKey::Outdent => move_item(text, caret, &item, false),
    }
}

fn newline(text: &str, caret: usize, item: &Item) -> Option<ListEdit> {
    if caret < item.content {
        return None;
    }
    if item.empty(text) {
        // An empty item ends the list: its marker goes, one level out if it is nested.
        let indent =
            above(text, item.start, item.indent(), true).map_or(0, |parent| parent.indent());
        let keep = " ".repeat(indent.min(item.indent()));
        return Some(ListEdit {
            range: item.start..item.end,
            caret: item.start + keep.len(),
            text: keep,
        });
    }
    let insert = format!(
        "\n{}{}",
        &text[item.start..item.indent_end],
        next_marker(item)
    );
    let caret_after = caret + insert.len();
    // The ordered items that follow in this list count on from the new one.
    let mut out = insert;
    let mut from = caret;
    if let Some((new, delimiter)) = ordered(item).map(|(n, d)| (n + 1, d)) {
        let mut number = new;
        let mut at = item.end;
        while at < text.len() {
            let line = at + 1;
            let Some(next) = item_at(text, line) else {
                // Text indented under an item belongs to it; anything else ends the list.
                let end = text[line..].find('\n').map_or(text.len(), |i| line + i);
                let plain = &text[line..end];
                if plain.trim().is_empty()
                    || plain.len() - plain.trim_start().len() <= item.indent()
                {
                    break;
                }
                at = end;
                continue;
            };
            if next.indent() > item.indent() {
                at = next.end;
                continue;
            }
            match ordered(&next) {
                Some((_, d)) if next.indent() == item.indent() && d == delimiter => {}
                _ => break,
            }
            number += 1;
            let digits = next.indent_end..next.marker_end - 1;
            if text[digits.clone()] != number.to_string() {
                out.push_str(&text[from..digits.start]);
                out.push_str(&number.to_string());
                from = digits.end;
            }
            at = next.end;
        }
    }
    Some(ListEdit {
        range: caret..from.max(caret),
        text: out,
        caret: caret_after,
    })
}

/// Tab and Shift+Tab: the item moves one level in or out. A nested item lines up under the
/// text of its parent; an ordered one counts on from its new sibling, or starts at 1.
fn move_item(text: &str, caret: usize, item: &Item, deeper: bool) -> Option<ListEdit> {
    let indent = if deeper {
        let width =
            above(text, item.start, item.indent(), false).map_or(item.width(), |s| s.width());
        item.indent() + width
    } else if item.indent() == 0 {
        return None;
    } else {
        above(text, item.start, item.indent(), true).map_or(0, |parent| parent.indent())
    };
    let number = ordered(item).map(|(_, delimiter)| {
        let next = above(text, item.start, indent, false)
            .and_then(|sibling| ordered(&sibling))
            .filter(|&(_, d)| d == delimiter)
            .map_or(1, |(n, _)| n + 1);
        format!("{next}{delimiter}")
    });
    let range = item.start..if number.is_some() {
        item.marker_end
    } else {
        item.indent_end
    };
    let new = format!("{}{}", " ".repeat(indent), number.unwrap_or_default());
    let caret = if caret >= range.end {
        caret + new.len() - range.len()
    } else {
        range.start + new.len()
    };
    Some(ListEdit {
        range,
        text: new,
        caret,
    })
}

#[cfg(test)]
mod tests {
    use super::{ListEdit, ListKey, list_edit};

    /// Applies the key at the `|` in `marked`, and returns the text with the caret as `|`.
    fn press(marked: &str, key: ListKey) -> Option<String> {
        let caret = marked.find('|').expect("a caret");
        let text = marked.replacen('|', "", 1);
        let ListEdit {
            range,
            text: new,
            caret,
        } = list_edit(&text, caret, key)?;
        let mut out = text;
        out.replace_range(range, &new);
        out.insert(caret, '|');
        Some(out)
    }

    fn newline(marked: &str) -> Option<String> {
        press(marked, ListKey::Newline)
    }

    #[test]
    fn newline_continues_an_ordered_list() {
        assert_eq!(newline("1. one|").as_deref(), Some("1. one\n2. |"));
        assert_eq!(newline("9) nine|").as_deref(), Some("9) nine\n10) |"));
        assert_eq!(
            newline("a\n  3. deep|").as_deref(),
            Some("a\n  3. deep\n  4. |")
        );
    }

    #[test]
    fn newline_continues_bullets_and_tasks() {
        assert_eq!(newline("- one|").as_deref(), Some("- one\n- |"));
        assert_eq!(newline("* one|").as_deref(), Some("* one\n* |"));
        assert_eq!(newline("+ one|").as_deref(), Some("+ one\n+ |"));
        assert_eq!(
            newline("- [x] done|").as_deref(),
            Some("- [x] done\n- [ ] |")
        );
        assert_eq!(
            newline("- [ ] todo|").as_deref(),
            Some("- [ ] todo\n- [ ] |")
        );
    }

    #[test]
    fn newline_in_the_middle_splits_the_item() {
        assert_eq!(newline("1. one| two").as_deref(), Some("1. one\n2. | two"));
        assert_eq!(newline("- ab|cd").as_deref(), Some("- ab\n- |cd"));
    }

    #[test]
    fn inserting_an_ordered_item_renumbers_the_ones_after_it() {
        assert_eq!(
            newline("1. a|\n2. b\n3. c\n\n7. z").as_deref(),
            Some("1. a\n2. |\n3. b\n4. c\n\n7. z")
        );
        // A nested list between the items stays; a different indentation ends the run.
        assert_eq!(
            newline("1. a|\n   1. x\n2. b\n  3. c").as_deref(),
            Some("1. a\n2. |\n   1. x\n3. b\n  3. c")
        );
        // Text indented under an item belongs to it.
        assert_eq!(
            newline("1. a|\n   more\n2. b").as_deref(),
            Some("1. a\n2. |\n   more\n3. b")
        );
        assert_eq!(newline("1. a|\n- b").as_deref(), Some("1. a\n2. |\n- b"));
    }

    #[test]
    fn newline_on_an_empty_item_ends_the_list() {
        assert_eq!(newline("1. one\n2. |").as_deref(), Some("1. one\n|"));
        assert_eq!(newline("- one\n- [ ] |").as_deref(), Some("- one\n|"));
        // A nested one steps one level out.
        assert_eq!(newline("- a\n  - |").as_deref(), Some("- a\n|"));
        assert_eq!(
            newline("- a\n  - b\n    - |").as_deref(),
            Some("- a\n  - b\n  |")
        );
    }

    #[test]
    fn backspace_after_a_marker_takes_the_whole_marker() {
        assert_eq!(
            press("1. one\n2. |", ListKey::Backspace).as_deref(),
            Some("1. one\n|")
        );
        assert_eq!(
            press("  - [ ] |", ListKey::Backspace).as_deref(),
            Some("  |")
        );
        // With text after the marker, or the caret elsewhere, it is the box's own.
        assert_eq!(press("- |x", ListKey::Backspace), None);
        assert_eq!(press("- x|", ListKey::Backspace), None);
    }

    #[test]
    fn tab_and_shift_tab_move_an_item_a_level() {
        assert_eq!(
            press("- a\n- b|", ListKey::Indent).as_deref(),
            Some("- a\n  - b|")
        );
        assert_eq!(
            press("1. a\n2. b|", ListKey::Indent).as_deref(),
            Some("1. a\n   1. b|")
        );
        assert_eq!(
            press("1. a\n   1. b\n2. c|", ListKey::Indent).as_deref(),
            Some("1. a\n   1. b\n   2. c|")
        );
        assert_eq!(
            press("- a\n  - b|", ListKey::Outdent).as_deref(),
            Some("- a\n- b|")
        );
        assert_eq!(
            press("1. a\n   1. b|", ListKey::Outdent).as_deref(),
            Some("1. a\n2. b|")
        );
        assert_eq!(press("- a|", ListKey::Outdent), None);
        // The caret in the marker goes to the end of the new one.
        assert_eq!(
            press("- a\n|- b", ListKey::Indent).as_deref(),
            Some("- a\n  |- b")
        );
    }

    #[test]
    fn what_is_not_a_list_line_is_left_alone() {
        for plain in [
            "1.|",
            "1.x|",
            "- |",
            "---|",
            "*bold*|",
            "text|",
            "|",
            "-x|",
            "1234567890. x|",
        ] {
            let is_list = plain == "- |";
            assert_eq!(newline(plain).is_some(), is_list, "{plain}");
        }
        // A year at the start of a line is a list line by the rule.
        assert_eq!(
            newline("2024. year|").as_deref(),
            Some("2024. year\n2025. |")
        );
        // Before the item's text the key is the box's own.
        assert_eq!(newline("1|. one"), None);
        assert_eq!(newline("- |one"), Some("- \n- |one".into()));
    }

    #[test]
    fn code_fences_are_left_alone() {
        assert_eq!(newline("```\n- a|\n```"), None);
        assert_eq!(press("~~~\n- a|", ListKey::Indent), None);
        // After the fence closes the list works again.
        assert_eq!(
            newline("```\nx\n```\n- a|").as_deref(),
            Some("```\nx\n```\n- a\n- |")
        );
    }
}
