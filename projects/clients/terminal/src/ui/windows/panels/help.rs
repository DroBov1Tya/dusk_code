//! The keys, then the commands as the box offers them, so the two never drift apart.

use ratatui::text::{Line, Span};

use crate::app::commands;
use crate::ui::windows::theme::{DUSK, TEXT_SOFT, bold, fg};

pub const KEYS: &[(&str, &str)] = &[
    (
        "Enter",
        "send; while the agent works it waits above the box",
    ),
    ("Alt+Enter", "send now, interrupting the agent"),
    ("Esc", "stop the agent; queued messages return to the box"),
    ("Shift+Enter", "new line; Ctrl+J or \\ then Enter too"),
    ("Ctrl+E, click", "edit a pasted text in its own window"),
    (
        "Shift+arrows",
        "select typed text; Ctrl+A all, drag works too",
    ),
    ("Ctrl+C/X", "copy or cut the selected typed text"),
    (
        "Ctrl+Z / Ctrl+Y",
        "undo or redo typing; Ctrl+Shift+Z redoes too",
    ),
    (
        "Up / Down",
        "over the empty box: the newest queued message back to edit, else earlier ones sent",
    ),
    ("Tab", "switch the mode: main, plan, orchestrator, team"),
    ("Shift+Tab", "walk thinking, tools and summaries"),
    ("Enter / Space", "fold or unfold the selected one"),
    ("Left click", "fold or unfold thinking, tools and summaries"),
    ("Drag", "select text and copy it; Esc clears"),
    (
        "Hover",
        "copy a message, edit one you sent, send a running command to the background",
    ),
    ("Ctrl+R", "fold or unfold all thinking"),
    ("Ctrl+B", "send the running command to the background"),
    ("PgUp / PgDn", "scroll the transcript; wheel works too"),
    ("Shift+PgUp/Dn", "scroll subagent cards"),
    ("Alt+PgUp/Dn", "scroll MCP tools"),
    (
        "Ctrl+L",
        "threads, with a preview of each; t opens one in a new tab",
    ),
    ("Ctrl+N", "new thread"),
    (
        "Ctrl+T, Alt+T",
        "a new tab, at most 5; the + on the top line too",
    ),
    (
        "Ctrl+W, Alt+W",
        "close this tab, the chat goes on; y confirms if it works",
    ),
    (
        "Ctrl+PgUp/PgDn",
        "the previous or next tab; Alt+Left/Right too",
    ),
    (
        "Alt+1..5",
        "a tab by number; a click shows one, \u{00D7} or a middle click closes",
    ),
    ("Ctrl+O", "settings categories"),
    (
        "F3, card click",
        "open a subagent: its chat, actions and numbers",
    ),
    ("F2", "show or hide the statistics sidebar"),
    (
        "/projects keys",
        "enter new chat there, a add, e edit and variables, d delete",
    ),
    (
        "/diff keys",
        "s stage, a all, c commit, x discard, f fetch, l pull, p push, b branch, w switch",
    ),
    (
        "/files keys",
        "tab files, changes, outputs; enter read; o open; d delete an output",
    ),
    (
        "/schedules keys",
        "n new, e edit, w while you were away; ctrl+s saves the form",
    ),
    ("Workshop Ctrl+F", "the chosen listing's files, to read"),
    ("Ctrl+C", "clear the box, or copy a selection; twice quits"),
];

pub fn help() -> Vec<Line<'static>> {
    let line = |name: &'static str, what: &'static str| {
        Line::from(vec![
            Span::styled(format!(" {name:>14}  "), fg(TEXT_SOFT)),
            Span::raw(what),
        ])
    };
    let mut lines: Vec<_> = KEYS.iter().map(|(keys, what)| line(keys, what)).collect();
    lines.push(Line::default());
    lines.push(Line::from(Span::styled(" commands", bold(DUSK))));
    lines.extend(commands().map(|(name, what)| line(name, what)));
    lines
}
