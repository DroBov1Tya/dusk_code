//! What a step changed in a file, as it stands in the thread: a line that names the file
//! and counts the lines, then the hunks. Calm rather than loud: only the mark and the
//! line number carry the colour of added or removed, a removed line is quiet, an added
//! one is plain text, and where a line was rewritten the part that differs is the only
//! bold on the row. The marks `+` and `-` are always there, so it reads without colour.
//!
//! The form follows the width: narrow, the marks and the lines; wider, a line of context
//! around each change; wide, line numbers and two lines of context. A long diff shows
//! its first changed lines and says how many more there are; the step unfolded shows
//! them all. A line too long for the row is cut and marked, never wrapped.

use dusk_protocol::project::{EditKind, FileChange};
use ratatui::{
    style::{Modifier, Style},
    text::{Line, Span},
};
use unicode_width::UnicodeWidthStr;

use super::{format::printable, wrap};
use crate::ui::theme::{
    ACCENT, HAIRLINE, NEGATIVE, POSITIVE, TEXT, TEXT_MUTED, TEXT_SOFT, bold, dim, fg,
};

/// Where a row of the block starts, under its step's name.
const INDENT: &str = "     ";
/// What ends a line that was cut to the row.
const CUT: &str = "\u{2026}";
/// Changed lines an unfolded step shows of one file; past it the `/diff` panel reads on.
const OPEN_CAP: usize = 400;

/// How much of a diff a row of `width` columns shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Form {
    /// Lines kept around a change.
    pub context: usize,
    /// The line numbers of the new file stand before the marks.
    pub numbers: bool,
    /// Changed lines shown while the step is folded.
    pub cap: usize,
}

impl Form {
    pub fn of(width: usize) -> Self {
        match width {
            0..34 => Self {
                context: 0,
                numbers: false,
                cap: 6,
            },
            34..80 => Self {
                context: 1,
                numbers: false,
                cap: 14,
            },
            _ => Self {
                context: 2,
                numbers: true,
                cap: 30,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Same,
    Added,
    Removed,
}

/// A line of a hunk, with its number in the old and the new file.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Row {
    kind: Kind,
    old: usize,
    new: usize,
    text: String,
}

/// A unified diff as hunks of rows. Lines that are not a hunk's are skipped: the file
/// headers, `\ No newline`, and the note the core ends a cut diff with.
fn hunks(diff: &str) -> Vec<Vec<Row>> {
    let mut hunks: Vec<Vec<Row>> = Vec::new();
    let (mut old, mut new) = (0, 0);
    for line in diff.lines() {
        if let Some(range) = line.strip_prefix("@@ ") {
            let start = |mark: char| {
                range
                    .split_whitespace()
                    .find_map(|part| part.strip_prefix(mark))
                    .and_then(|part| part.split(',').next())
                    .and_then(|number| number.parse::<usize>().ok())
                    .unwrap_or(1)
            };
            (old, new) = (start('-'), start('+'));
            hunks.push(Vec::new());
            continue;
        }
        let Some(hunk) = hunks.last_mut() else {
            continue;
        };
        let (kind, text) = match line.chars().next() {
            Some('+') => (Kind::Added, &line[1..]),
            Some('-') => (Kind::Removed, &line[1..]),
            Some(' ') => (Kind::Same, &line[1..]),
            None => (Kind::Same, ""),
            _ => continue,
        };
        hunk.push(Row {
            kind,
            old,
            new,
            text: printable(&text.replace('\t', "    ")),
        });
        match kind {
            Kind::Same => (old, new) = (old + 1, new + 1),
            Kind::Added => new += 1,
            Kind::Removed => old += 1,
        }
    }
    hunks.retain(|hunk| hunk.iter().any(|row| row.kind != Kind::Same));
    hunks
}

/// Lines added and removed by a diff.
pub fn counts(diff: &str) -> (usize, usize) {
    let rows = hunks(diff);
    let count = |kind| rows.iter().flatten().filter(|row| row.kind == kind).count();
    (count(Kind::Added), count(Kind::Removed))
}

/// `+12 -3` as spans, each in its colour; the minus is a true minus sign beside the
/// figure and the mark stays ASCII in the rows.
fn tally(added: usize, removed: usize) -> Vec<Span<'static>> {
    let mut spans = Vec::new();
    if added > 0 {
        spans.push(Span::styled(format!("+{added}"), fg(POSITIVE)));
    }
    if added > 0 && removed > 0 {
        spans.push(Span::raw(" "));
    }
    if removed > 0 {
        spans.push(Span::styled(format!("\u{2212}{removed}"), fg(NEGATIVE)));
    }
    spans
}

/// The rows of a hunk that show with `context` lines kept around each change.
fn near_changes(hunk: &[Row], context: usize) -> Vec<&Row> {
    hunk.iter()
        .enumerate()
        .filter(|(at, row)| {
            row.kind != Kind::Same || {
                let from = at.saturating_sub(context);
                let to = (at + context + 1).min(hunk.len());
                hunk[from..to].iter().any(|near| near.kind != Kind::Same)
            }
        })
        .map(|(_, row)| row)
        .collect()
}

/// Where two lines differ, as the bytes of each that are its own: what they share at
/// the start and the end is left out. None when they share too little to be the same
/// line rewritten, and marking a part would say more than is known.
fn rewritten(old: &str, new: &str) -> Option<((usize, usize), (usize, usize))> {
    let prefix = old
        .char_indices()
        .zip(new.chars())
        .take_while(|((_, a), b)| a == b)
        .last()
        .map_or(0, |((at, a), _)| at + a.len_utf8());
    let suffix = old[prefix..]
        .chars()
        .rev()
        .zip(new[prefix..].chars().rev())
        .take_while(|(a, b)| a == b)
        .map(|(a, _)| a.len_utf8())
        .sum::<usize>();
    let shared = prefix + suffix;
    let shorter = old.len().min(new.len());
    (shorter > 0 && shared * 2 >= shorter && shared < old.len().max(new.len()))
        .then_some(((prefix, old.len() - suffix), (prefix, new.len() - suffix)))
}

/// A row's text cut to `room` columns, the part `own` of it bold when there is one.
fn text_spans(
    text: &str,
    own: Option<(usize, usize)>,
    room: usize,
    style: Style,
) -> Vec<Span<'static>> {
    // A rewritten line too long for the row starts near what differs: a row that
    // showed only what both lines share would say nothing.
    let lead = own.map_or(0, |(from, _)| text[..from.min(text.len())].width());
    let (text, own, skipped) = match own {
        Some((from, to)) if text.width() > room && lead > room / 3 => {
            let keep = room / 3;
            let start = text[..from]
                .char_indices()
                .rev()
                .scan(0, |used, (at, c)| {
                    *used += unicode_width::UnicodeWidthChar::width(c).unwrap_or(0);
                    (*used <= keep).then_some(at)
                })
                .last()
                .unwrap_or(from);
            (&text[start..], Some((from - start, to - start)), true)
        }
        _ => (text, own, false),
    };
    let room = room.saturating_sub(usize::from(skipped)).max(1);
    let cut = text.width() > room;
    let shown = if cut {
        let mut kept = wrap::clip(text, room);
        kept.pop();
        kept
    } else {
        text.to_owned()
    };
    let mut spans = Vec::new();
    if skipped {
        spans.push(Span::styled(CUT, fg(ACCENT)));
    }
    match own {
        Some((from, to)) if from < to => {
            let from = from.min(shown.len());
            let to = to.min(shown.len());
            match shown.is_char_boundary(from) && shown.is_char_boundary(to) {
                true => spans.extend([
                    Span::styled(shown[..from].to_owned(), style),
                    Span::styled(
                        shown[from..to].to_owned(),
                        style.add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(shown[to..].to_owned(), style),
                ]),
                false => spans.push(Span::styled(shown, style)),
            }
        }
        _ => spans.push(Span::styled(shown, style)),
    }
    if cut {
        spans.push(Span::styled(CUT, fg(ACCENT)));
    }
    spans
}

/// The header of a file's block: what happened to it, its path and its counts.
fn header(change: &FileChange, width: usize) -> Line<'static> {
    let (added, removed) = change.diff.as_deref().map_or((0, 0), counts);
    let (mark, word, color) = match change.kind {
        EditKind::Created => ("+", "new file", POSITIVE),
        EditKind::Modified => ("\u{00B1}", "edit", ACCENT),
        EditKind::Deleted => ("-", "deleted", NEGATIVE),
    };
    let counted = tally(added, removed);
    let counted_width: usize = counted.iter().map(Span::width).sum();
    let lead = format!("{INDENT}{mark} {word} ");
    let room = width.saturating_sub(lead.width() + counted_width + 2);
    // A path too long keeps its end: the file's name says more than its first folder.
    let path = printable(&change.path);
    let path = if path.width() > room {
        let keep = room.saturating_sub(1);
        let skip = path
            .char_indices()
            .rev()
            .scan(0, |used, (at, c)| {
                *used += unicode_width::UnicodeWidthChar::width(c).unwrap_or(0);
                (*used <= keep).then_some(at)
            })
            .last()
            .unwrap_or(path.len());
        format!("{CUT}{}", &path[skip..])
    } else {
        path
    };
    let mut spans = vec![
        Span::styled(format!("{INDENT}{mark} "), fg(color)),
        Span::styled(format!("{word} "), fg(TEXT_SOFT)),
        Span::styled(path, bold(TEXT)),
        Span::raw("  "),
    ];
    spans.extend(counted);
    Line::from(spans)
}

/// The block of one file a step changed, `width` columns wide. Folded, its first
/// changed lines by the width's form and a line that counts the rest; `open`, all of
/// them up to a cap past which the `/diff` panel reads on.
pub fn block(change: &FileChange, width: usize, open: bool) -> Vec<Line<'static>> {
    let form = Form::of(width);
    let mut lines = vec![header(change, width)];
    let Some(diff) = change.diff.as_deref() else {
        // A binary file, a secret, or one too large to read: the header says it changed.
        let why = match (change.size_before, change.size_after) {
            (_, Some(size)) => format!("{INDENT}  no diff kept \u{00B7} {size} bytes now"),
            _ => format!("{INDENT}  no diff kept"),
        };
        lines.push(Line::from(Span::styled(wrap::clip(&why, width), dim())));
        return lines;
    };
    let hunks = hunks(diff);
    let cap = if open { OPEN_CAP } else { form.cap };
    let total: usize = hunks
        .iter()
        .flatten()
        .filter(|row| row.kind != Kind::Same)
        .count();
    let widest = hunks
        .iter()
        .flatten()
        .map(|row| row.new.max(row.old))
        .max()
        .unwrap_or(0);
    let digits = widest.to_string().len();
    let gutter = if form.numbers { digits + 1 } else { 0 };
    let room = width.saturating_sub(INDENT.len() + gutter + 2).max(1);
    let mut shown = 0;
    'hunks: for (at, hunk) in hunks.iter().enumerate() {
        let rows = near_changes(hunk, form.context);
        // Without the columns for it, the indent the shown lines share is left out:
        // what changed is read, not where it hangs.
        let dedent = match form.numbers {
            true => 0,
            false => rows
                .iter()
                .filter(|row| !row.text.trim().is_empty())
                .map(|row| row.text.len() - row.text.trim_start_matches(' ').len())
                .min()
                .unwrap_or(0),
        };
        // A quiet rule where the file is skipped, in place of `@@`: before every hunk of
        // a file that was there, as it says where in the file; a whole file needs none.
        let whole = change.kind != EditKind::Modified;
        if at > 0 || (form.context > 0 && !whole) {
            let first = rows.first().map_or(0, |row| row.new.max(1));
            let last = rows.last().map_or(first, |row| row.new.max(first));
            let range = match first == last {
                true => format!("line {first}"),
                false => format!("lines {first}\u{2013}{last}"),
            };
            lines.push(Line::from(Span::styled(
                wrap::clip(&format!("{INDENT}\u{2504} {range}"), width),
                fg(HAIRLINE),
            )));
        }
        let mut at = 0;
        while at < rows.len() {
            // A run of removed lines followed by as many added is the same lines
            // rewritten: each pair shows what of it differs.
            let removed = rows[at..]
                .iter()
                .take_while(|row| row.kind == Kind::Removed)
                .count();
            let added = rows[at + removed..]
                .iter()
                .take_while(|row| row.kind == Kind::Added)
                .count();
            let paired = removed > 0 && removed == added;
            let run = if removed + added > 0 {
                removed + added
            } else {
                1
            };
            for (offset, row) in rows[at..at + run].iter().enumerate() {
                if row.kind != Kind::Same {
                    if shown == cap {
                        break 'hunks;
                    }
                    shown += 1;
                }
                let own = match (paired, row.kind) {
                    (true, Kind::Removed) => {
                        rewritten(&row.text, &rows[at + offset + removed].text).map(|own| own.0)
                    }
                    (true, Kind::Added) => {
                        rewritten(&rows[at + offset - removed].text, &row.text).map(|own| own.1)
                    }
                    _ => None,
                };
                let cut = dedent.min(row.text.len() - row.text.trim_start_matches(' ').len());
                let own = own.map(|(from, to)| (from.saturating_sub(cut), to.saturating_sub(cut)));
                let text = &row.text[cut..];
                let (mark, mark_style, text_style) = match row.kind {
                    Kind::Added => ("+", fg(POSITIVE), fg(TEXT)),
                    Kind::Removed => ("-", fg(NEGATIVE), fg(TEXT_MUTED)),
                    Kind::Same => (" ", dim(), fg(TEXT_MUTED)),
                };
                let mut spans = vec![Span::raw(INDENT)];
                if form.numbers {
                    let number = match row.kind {
                        Kind::Removed => row.old,
                        _ => row.new,
                    };
                    spans.push(Span::styled(format!("{number:>digits$} "), fg(HAIRLINE)));
                }
                spans.push(Span::styled(format!("{mark} "), mark_style));
                spans.extend(text_spans(text, own, room, text_style));
                lines.push(Line::from(spans));
            }
            at += run;
        }
    }
    if total > shown {
        let how = match open {
            true => "/diff shows the rest",
            false => "enter on the step unfolds",
        };
        let more = dusk_protocol::thread::plural(total - shown, "more line");
        let said = match width >= 48 {
            true => format!("{INDENT}\u{2026} +{more} ({how})"),
            false => format!("{INDENT}\u{2026} +{more}"),
        };
        lines.push(Line::from(Span::styled(wrap::clip(&said, width), dim())));
    }
    if change.diff_cut {
        lines.push(Line::from(Span::styled(
            wrap::clip(&format!("{INDENT}the diff was cut at its cap"), width),
            dim(),
        )));
    }
    lines
}

/// The change an approval asks a yes for, as the block of a step that made it: the
/// file's name with its counts, then every hunk, `width` columns wide.
pub fn proposed(path: &str, diff: &str, width: usize) -> Vec<Line<'static>> {
    // A diff from nothing is a file that is not there yet.
    let kind = match diff.starts_with("@@ -0,0 ") {
        true => EditKind::Created,
        false => EditKind::Modified,
    };
    let change = FileChange {
        change_id: String::new(),
        thread_id: String::new(),
        turn_id: None,
        turn: None,
        call_id: None,
        path: path.to_owned(),
        kind,
        size_before: None,
        size_after: None,
        hash_after: None,
        diff: Some(diff.to_owned()),
        diff_cut: diff
            .lines()
            .last()
            .is_some_and(|line| line.starts_with("[diff cut")),
        at: 0,
    };
    block(&change, width, true)
}

/// One line for a turn that changed files: how many, the lines in all, then file by
/// file while they fit, and where to read them.
pub fn summary(changes: &[&FileChange]) -> Option<String> {
    let mut files: Vec<(&str, usize, usize)> = Vec::new();
    for change in changes {
        let (added, removed) = change.diff.as_deref().map_or((0, 0), counts);
        match files.iter_mut().find(|(path, ..)| *path == change.path) {
            Some(file) => (file.1, file.2) = (file.1 + added, file.2 + removed),
            None => files.push((&change.path, added, removed)),
        }
    }
    if files.is_empty() {
        return None;
    }
    let count = |added: usize, removed: usize| match (added, removed) {
        (0, 0) => String::new(),
        (added, 0) => format!(" +{added}"),
        (0, removed) => format!(" \u{2212}{removed}"),
        (added, removed) => format!(" +{added} \u{2212}{removed}"),
    };
    let (added, removed) = files
        .iter()
        .fold((0, 0), |sum, file| (sum.0 + file.1, sum.1 + file.2));
    let mut said = format!(
        "changed {}{}",
        dusk_protocol::thread::plural(files.len(), "file"),
        count(added, removed)
    );
    const NAMED: usize = 4;
    for (path, added, removed) in files.iter().take(NAMED) {
        let name = path.rsplit('/').next().unwrap_or(path);
        said.push_str(&format!(
            " \u{00B7} {}{}",
            printable(name),
            count(*added, *removed)
        ));
    }
    if files.len() > NAMED {
        said.push_str(&format!(" \u{00B7} {} more", files.len() - NAMED));
    }
    said.push_str(" \u{00B7} /diff reads them");
    Some(said)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) const MODIFIED: &str = "--- a/src/cart.rs\n+++ b/src/cart.rs\n@@ -10,7 +10,7 @@\n \
        fn total(cart: &Cart) -> Money {\n     let mut sum = Money::zero();\n-    for item in \
        cart.items() {\n+    for item in cart.items().filter(|item| !item.removed) {\n         sum \
        += item.price;\n     }\n     sum\n@@ -40,3 +40,5 @@\n fn clock() -> Clock {\n-    \
        Clock::system()\n+    // Frozen in tests, so two reads agree.\n+    \
        Clock::frozen_or_system()\n+        .rounded_to_seconds()\n }\n";

    pub(crate) fn change(path: &str, kind: EditKind, diff: Option<&str>) -> FileChange {
        FileChange {
            change_id: path.into(),
            thread_id: "chat".into(),
            turn_id: Some("turn".into()),
            turn: Some(1),
            call_id: Some("call".into()),
            path: path.into(),
            kind,
            size_before: Some(100),
            size_after: Some(120),
            hash_after: None,
            diff: diff.map(str::to_owned),
            diff_cut: false,
            at: 0,
        }
    }

    pub(crate) fn rows(lines: &[Line<'static>]) -> Vec<String> {
        lines
            .iter()
            .map(|line| {
                line.spans
                    .iter()
                    .map(|span| span.content.as_ref())
                    .collect()
            })
            .collect()
    }

    /// A diff of `count` added lines, as a new file's.
    pub(crate) fn long(count: usize) -> String {
        let body: String = (1..=count).map(|n| format!("+line {n}\n")).collect();
        format!("--- /dev/null\n+++ b/notes.md\n@@ -0,0 +1,{count} @@\n{body}")
    }

    #[test]
    fn a_diff_is_counted_and_numbered_by_its_hunks() {
        assert_eq!(counts(MODIFIED), (4, 2));
        let parsed = hunks(MODIFIED);
        assert_eq!(parsed.len(), 2);
        let removed = parsed[0]
            .iter()
            .find(|row| row.kind == Kind::Removed)
            .unwrap();
        assert_eq!(
            (removed.old, removed.text.trim()),
            (12, "for item in cart.items() {")
        );
        let added = parsed[1]
            .iter()
            .rfind(|row| row.kind == Kind::Added)
            .unwrap();
        assert_eq!(added.new, 43);
    }

    #[test]
    fn every_width_keeps_the_marks_and_never_passes_the_row() {
        let change = change("src/cart.rs", EditKind::Modified, Some(MODIFIED));
        for width in [1, 8, 20, 30, 50, 80, 100, 160] {
            for open in [false, true] {
                let lines = block(&change, width, open);
                // Narrower than a header, the thread's own edge cuts the row.
                for line in lines.iter().filter(|_| width >= 24) {
                    assert!(line.width() <= width, "{width}: {line:?}");
                }
                let text = rows(&lines).join("\n");
                assert!(text.contains("edit"), "{width}:\n{text}");
                if width >= 20 {
                    assert!(
                        text.contains("+ ") && text.contains("- "),
                        "{width}:\n{text}"
                    );
                }
            }
        }
        // Wide: numbers of the new file, and two lines around a change.
        let wide = rows(&block(&change, 100, false)).join("\n");
        assert!(
            wide.contains("12 -     for item in cart.items() {"),
            "{wide}"
        );
        assert!(
            wide.contains("12 +     for item in cart.items().filter("),
            "{wide}"
        );
        assert!(wide.contains("10   fn total"), "{wide}");
        assert!(wide.contains("lines 40\u{2013}44"), "{wide}");
        // Narrow: the marks and the lines, no context and no numbers.
        let narrow = rows(&block(&change, 30, false)).join("\n");
        assert!(
            !narrow.contains("fn total") && !narrow.contains("12 "),
            "{narrow}"
        );
        // The indent the lines share is not drawn where columns are few.
        assert!(narrow.contains("- Clock::system()"), "{narrow}");
        // A rewritten line starts near what differs, not at what both share.
        assert!(narrow.contains(".filter(|item"), "{narrow}");
        assert!(
            narrow.contains(CUT),
            "a long line is cut and marked: {narrow}"
        );
    }

    #[test]
    fn a_rewritten_line_marks_only_what_differs() {
        let own = rewritten(
            "for item in cart.items() {",
            "for item in cart.items().rev() {",
        );
        assert_eq!(own, Some(((24, 24), (24, 30))));
        // Lines that share next to nothing are not the same line rewritten.
        assert_eq!(rewritten("let a = 1;", "return Err(error)"), None);
        assert_eq!(rewritten("same", "same"), None);
        let change = change("src/cart.rs", EditKind::Modified, Some(MODIFIED));
        let lines = block(&change, 120, false);
        let bold: Vec<&str> = lines
            .iter()
            .flat_map(|line| &line.spans)
            .filter(|span| span.style.add_modifier.contains(Modifier::BOLD))
            .map(|span| span.content.as_ref())
            .filter(|text| !text.contains("cart.rs"))
            .collect();
        assert_eq!(bold, [".filter(|item| !item.removed)"]);
    }

    #[test]
    fn a_long_diff_folds_to_the_width_and_counts_the_rest() {
        let change = change("notes.md", EditKind::Created, Some(&long(60)));
        for (width, shown) in [(30, 6), (50, 14), (100, 30)] {
            let text = rows(&block(&change, width, false)).join("\n");
            assert!(text.contains("new file") && text.contains("+60"), "{text}");
            assert!(
                text.contains(&format!("+ line {shown}\n")),
                "{width}:\n{text}"
            );
            assert!(
                !text.contains(&format!("+ line {}\n", shown + 1)),
                "{width}:\n{text}"
            );
            assert!(
                text.contains(&format!("+{} more lines", 60 - shown)),
                "{width}:\n{text}"
            );
        }
        // Unfolded, all of them.
        let open = rows(&block(&change, 50, true)).join("\n");
        assert!(
            open.contains("+ line 60") && !open.contains("more line"),
            "{open}"
        );
    }

    #[test]
    fn a_file_without_a_diff_has_its_header_only() {
        let binary = change("logo.png", EditKind::Modified, None);
        let text = rows(&block(&binary, 60, false)).join("\n");
        assert!(
            text.contains("edit logo.png") && text.contains("no diff kept"),
            "{text}"
        );
        let gone = change(
            "old.rs",
            EditKind::Deleted,
            Some("@@ -1,2 +0,0 @@\n-a\n-b\n"),
        );
        let text = rows(&block(&gone, 60, false)).join("\n");
        assert!(
            text.contains("- deleted old.rs") && text.contains("\u{2212}2"),
            "{text}"
        );
    }

    #[test]
    fn a_turn_is_summed_up_in_a_line() {
        let a = change("src/cart.rs", EditKind::Modified, Some(MODIFIED));
        let b = change("notes.md", EditKind::Created, Some(&long(3)));
        let said = summary(&[&a, &b, &a]).unwrap();
        assert!(said.starts_with("changed 2 files +11 \u{2212}4"), "{said}");
        assert!(
            said.contains("cart.rs +8 \u{2212}4") && said.contains("notes.md +3"),
            "{said}"
        );
        assert!(said.ends_with("/diff reads them"));
        assert_eq!(summary(&[]), None);
    }
}
