//! The keys, then the commands as the box offers them, so the two never drift apart.

use ratatui::text::{Line, Span};

use crate::app::commands;
use crate::ui::windows::{
    theme::{DUSK, TEXT_SOFT, bold, fg},
    wrap,
};

pub const KEYS: &[(&str, &str)] = &[
    (
        "Enter",
        "send; while the agent works it waits above the box",
    ),
    ("Alt+Enter", "send now, interrupting the agent"),
    (
        "Esc",
        "stop a command you run, else the agent; queued messages return to the box",
    ),
    (
        "!command",
        "run one line in the chat's folder, past the agent, which does not see it; Esc or Ctrl+C stops it; \\! sends a message that starts with !",
    ),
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
    (
        "Up",
        "over the empty box: a message sent while compacting comes back from the core",
    ),
    (
        "Tab",
        "switch the mode: main, plan, orchestrator, team; over the empty box with the agents strip it opens an agent, and Esc, then Tab switches the mode",
    ),
    ("Shift+Tab", "walk thinking, tools and summaries"),
    ("Enter / Space", "fold or unfold the selected one"),
    (
        "v",
        "on the selected message: show or hide its keys and tokens; a click on one too",
    ),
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
    (
        "Ctrl+L, then",
        "/ search, r rename, d delete, p pin to the top, x x archive, A the archive, a every project's chats",
    ),
    (
        "Shift+Tab, then",
        "f fork from the message, r run a shell block, s stop it, d skill diff, u undo; y confirms",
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
        "x, Ctrl+D",
        "in settings: x twice removes a secret, source or snippet; Ctrl+D resets the review prompt",
    ),
    (
        "Enter, /model",
        "on a provider: its models, each to hide or show (a, h: all)",
    ),
    (
        "x / n, /model",
        "check the provider; reconnect it with a new key, its chats stay",
    ),
    (
        "Ctrl+K",
        "in /connect: check the server, nothing saved; Enter checks, then saves",
    ),
    (
        "F3, card click",
        "open a subagent: its chat, actions and numbers; /agent too. On a small screen its view takes the chat's place, with main first on its top line",
    ),
    (
        "In an agent's view",
        "type and Enter: write to the agent itself; Up over the empty box takes the message back; Tab, Shift+Tab or F3: the next view; Esc or a click on main: back to the chat",
    ),
    (
        "Ctrl+S, Ctrl+X",
        "in an agent's view: stop the agent; take a finished one off the list",
    ),
    (
        "File changes",
        "what a step changed in a file stands under it as a diff; Shift+Tab to the step, then Enter unfolds every line; /diff reads and stages them",
    ),
    (
        "Agents strip",
        "without the sidebar, the agents are rows over the box: a click or Tab over the empty box opens one, +N more lists them all",
    ),
    ("F2", "show or hide the statistics sidebar"),
    (
        "F4, /workshop",
        "the Workshop: plugins, connectors, skills and agents to install, remove or switch",
    ),
    (
        "t / l / p",
        "in /overview: the team's tasks, the activity log, the pull requests",
    ),
    (
        "c / r / o",
        "in /team: confirm the task that waits for you, retry a failed one, open its chat",
    ),
    (
        "\u{2442} click",
        "the pull request mark on the top line: the chat's pull requests",
    ),
    (
        "/projects keys",
        "enter new chat there, a add, e edit and variables, x archive, u restore, d delete",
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
    (
        "Workshop keys",
        "Tab/Shift+Tab the kind, Left/Right the category, Ctrl+O the sort; Ctrl+V verified only, Ctrl+N installed, Ctrl+P compatible only; Enter on Show all opens a section, Esc goes back",
    ),
    ("Workshop Ctrl+F", "the chosen listing's files, to read"),
    (
        "Workshop Ctrl+E",
        "switch the chosen installed plugin, connector, skill or agent on or off",
    ),
    (
        "Approval, question",
        "Up/Down choose, Enter answers, Esc denies or declines; PgUp/PgDn page a batch's steps",
    ),
    (
        "Ctrl+G, Ctrl+[",
        "the same as Esc, where an editor keeps Esc for itself",
    ),
    (
        "F1, Alt+H",
        "in a panel: all of its keys, when its keys line is cut short",
    ),
    (
        "Small screens",
        "the sidebar opens over the thread with F2 or /sidebar; the git line is in /diff, the effort in /effort; tabs show as 2/5, Alt+Left/Right or /tab next switch",
    ),
    ("Ctrl+C", "clear the box, or copy a selection; twice quits"),
];

/// Columns the keys' names take beside what they do.
const NAMES: usize = 16;
/// Narrower than this a key's name stands over what it does, not beside it.
const BESIDE: usize = 48;

/// Every key and command, wrapped to `width`: nothing of the help is cut, as it is where
/// what a small screen hides is said.
pub fn help(width: usize) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    for (keys, what) in KEYS {
        entry(&mut lines, keys, what, width);
    }
    lines.push(Line::default());
    lines.push(Line::from(Span::styled(" commands", bold(DUSK))));
    for (name, what) in commands() {
        entry(&mut lines, name, what, width);
    }
    lines
}

/// A key or command and what it does: side by side, or the name over it when narrow.
fn entry(lines: &mut Vec<Line<'static>>, name: &str, what: &str, width: usize) {
    if width < BESIDE {
        lines.push(Line::from(Span::styled(format!(" {name}"), fg(TEXT_SOFT))));
        for row in wrap::lines(what, width.saturating_sub(3).max(1), 0) {
            lines.push(Line::from(Span::raw(format!("   {row}"))));
        }
        return;
    }
    let rows = wrap::lines(what, width.saturating_sub(NAMES + 2), 0);
    for (at, row) in rows.into_iter().enumerate() {
        let lead = match at {
            0 => format!(" {name:>14}  "),
            _ => " ".repeat(NAMES + 1),
        };
        lines.push(Line::from(vec![
            Span::styled(lead, fg(TEXT_SOFT)),
            Span::raw(row),
        ]));
    }
}
