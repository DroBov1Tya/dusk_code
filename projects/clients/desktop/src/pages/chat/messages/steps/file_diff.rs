//! What a step changed in a file, under the step: a line that names the file and counts
//! its lines, then the hunks. The marks `+` and `−` stand before every changed line, so
//! it reads without colour; where a line was rewritten the part that differs is bold. A
//! long diff shows its first lines and unfolds to the rest. The same block shows the
//! change an approval asks a yes for. The text is a file's: drawn plain, never markup.

use crate::ui::Reported;
use dusk_protocol::project::{DiffKind, EditKind, rewritten_parts, unified_counts, unified_hunks};
use gpui_kit::{
    component::{ActiveTheme, IconName},
    prelude::FluentBuilder,
    *,
};

use super::super::{
    FILE,
    activity::{disclosure, disclosure_icon, step_muted},
    skill_change::plain,
};
use crate::{
    ui::{Type, widgets},
    workspace::Workspace,
};

/// Rows of a diff shown before it is unfolded.
const FOLDED_ROWS: usize = 14;
/// Rows an unfolded diff shows; the review page reads on.
const OPEN_ROWS: usize = 400;

/// The blocks of the files the step `call_id` changed, while the switch in Appearance
/// draws them; off, the steps look as they did before the edit tools.
pub fn rows(ws: &Workspace, shown: &str, call_id: &str, cx: &mut Context<Workspace>) -> Vec<Div> {
    let Some(chat) = ws.chats.get(shown).filter(|_| ws.status.edit_diffs) else {
        return Vec::new();
    };
    chat.file_changes_of(call_id)
        .map(|change| {
            let key = fold_key(&change.change_id);
            let open = ws.unfolded.contains(&(shown.to_owned(), key));
            let word = match change.kind {
                EditKind::Created => "new file",
                EditKind::Modified => "edit",
                EditKind::Deleted => "deleted",
            };
            let (thread, id) = (shown.to_owned(), change.change_id.clone());
            let toggle = cx.listener(move |ws: &mut Workspace, _: &ClickEvent, _, cx| {
                ws.fold(&thread, key, cx)
            });
            block(
                &format!("{shown}-{id}"),
                word,
                &change.path,
                change.diff.as_deref(),
                open,
                Some(Box::new(toggle)),
                cx,
            )
            .pl_6()
        })
        .collect()
}

/// The key a change's fold is kept under, among the chat's other folds.
fn fold_key(change_id: &str) -> usize {
    let hash = change_id.bytes().fold(0usize, |sum, byte| {
        sum.wrapping_mul(31).wrapping_add(byte.into())
    });
    (hash & (FILE - 1)) | FILE
}

type Toggle = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// One file's change: `word path +N −M`, then the diff. Folded, its first rows and a
/// row that counts the rest; `toggle` unfolds it, and without one all of it shows.
pub fn block(
    id: &str,
    word: &'static str,
    path: &str,
    diff: Option<&str>,
    open: bool,
    toggle: Option<Toggle>,
    cx: &App,
) -> Div {
    let theme = cx.theme();
    let (accent, muted, text, surface) =
        (theme.primary, step_muted(cx), theme.foreground, theme.muted);
    let prefs = crate::ui::theme::prefs(cx);
    let mono = prefs
        .mono_font
        .clone()
        .unwrap_or_else(|| "Menlo".to_owned());
    let size = prefs.mono_size;
    let (added, removed) = diff.map_or((0, 0), unified_counts);
    let counted = match (added, removed) {
        (0, 0) => String::new(),
        (added, 0) => format!("+{added}"),
        (0, removed) => format!("\u{2212}{removed}"),
        (added, removed) => format!("+{added} \u{2212}{removed}"),
    };
    let header = div()
        .flex()
        .items_center()
        .gap_2()
        .min_h(px(24.))
        .small()
        .child(widgets::icon(IconName::Replace, muted))
        .child(div().flex_none().text_color(muted).child(word))
        .child(
            div()
                .min_w_0()
                .truncate()
                .font_family(mono.clone())
                .text_color(text)
                .child(plain(path, false)),
        )
        .child(div().flex_none().meta().text_color(muted).child(counted));
    let mut block = div().flex().flex_col().gap_1().child(header);
    let Some(diff) = diff else {
        // A secret, or a file too large to read: the header says it changed.
        return block.child(div().meta().text_color(muted).child("No diff kept"));
    };
    let hunks = unified_hunks(diff);
    let total: usize = hunks.iter().map(|hunk| hunk.lines.len()).sum();
    let cap = match (open, &toggle) {
        (true, _) | (_, None) => OPEN_ROWS,
        (false, Some(_)) => FOLDED_ROWS,
    };
    let mut lines = div()
        .flex()
        .flex_col()
        .rounded(px(crate::ui::radius::S))
        .bg(surface)
        .py_1()
        .overflow_hidden();
    let mut drawn = 0;
    'hunks: for (at, hunk) in hunks.iter().enumerate() {
        if at > 0 {
            // A quiet row where the file is skipped, in place of `@@`.
            lines = lines.child(
                div()
                    .px_2()
                    .text_size(px(size))
                    .font_family(mono.clone())
                    .text_color(muted.opacity(0.6))
                    .child("\u{22EF}"),
            );
        }
        let own = rewritten_parts(&hunk.lines);
        for (line, own) in hunk.lines.iter().zip(own) {
            if drawn == cap {
                break 'hunks;
            }
            drawn += 1;
            let (sign, sign_color, color) = match line.kind {
                DiffKind::Added => ("+", accent, text),
                DiffKind::Removed => ("\u{2212}", muted, muted),
                DiffKind::Context => (" ", muted, muted),
            };
            let number = match line.kind {
                DiffKind::Removed => line.old,
                _ => line.new,
            };
            lines = lines.child(
                div()
                    .flex()
                    .px_2()
                    .text_size(px(size))
                    .font_family(mono.clone())
                    .when(line.kind == DiffKind::Added, |row| {
                        row.bg(accent.opacity(0.12))
                    })
                    .child(
                        div()
                            .w(px(40.))
                            .flex_none()
                            .pr_2()
                            .text_right()
                            .text_color(muted.opacity(0.6))
                            .child(number.map(|n| n.to_string()).unwrap_or_default()),
                    )
                    .child(
                        div()
                            .w(px(14.))
                            .flex_none()
                            .text_color(sign_color)
                            .child(sign),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_color(color)
                            .child(line_text(&line.text, own)),
                    ),
            );
        }
    }
    block = block.child(lines);
    if let Some(toggle) = toggle
        && total > FOLDED_ROWS
    {
        let label = match open {
            true => "Show less".to_owned(),
            false => widgets::count(total - drawn, "more line"),
        };
        block = block.child(
            disclosure(SharedString::from(format!("diff-more-{id}")), open, cx)
                .aria_label(label.clone())
                .child(disclosure_icon(open, muted))
                .child(label)
                .on_press("chat.file_diff", toggle),
        );
    }
    if diff
        .lines()
        .last()
        .is_some_and(|line| line.starts_with("[diff cut"))
    {
        block = block.child(
            div()
                .meta()
                .text_color(muted)
                .child("The diff was cut at its cap"),
        );
    }
    block
}

/// A line of a file with tabs kept, the part `own` of it bold when the line was
/// rewritten. Characters that could move or hide text are left out first, so the range
/// is found again in what is drawn.
fn line_text(text: &str, own: Option<(usize, usize)>) -> StyledText {
    let Some((from, to)) = own else {
        return StyledText::new(plain(text, true));
    };
    let (from, to) = (from.min(text.len()), to.min(text.len()));
    let (head, part) = (plain(&text[..from], true), plain(&text[from..to], true));
    let range = head.len()..head.len() + part.len();
    let drawn = format!("{head}{part}{}", plain(&text[to..], true));
    let bold = HighlightStyle {
        font_weight: Some(FontWeight::BOLD),
        ..HighlightStyle::default()
    };
    match range.is_empty() {
        true => StyledText::new(drawn),
        false => StyledText::new(drawn).with_highlights([(range, bold)]),
    }
}

impl Workspace {
    /// Reads what the steps of `thread` changed in files, for the diffs under them. An
    /// extra: without it the steps stand as they are. Not asked while the switch is off;
    /// turning it on reads them for every open chat.
    pub fn load_file_changes(&mut self, thread: &str, cx: &mut Context<Self>) {
        if !self.status.edit_diffs {
            return;
        }
        let Some(chat) = self.chats.get_mut(thread) else {
            return;
        };
        chat.changes_stale = false;
        let (asked, thread) = (thread.to_owned(), thread.to_owned());
        self.core.call(
            cx,
            move |client| async move { client.work().file_changes(&asked).await },
            move |ws, result, cx| {
                let Ok(changes) = result else {
                    return;
                };
                if let Some(chat) = ws.chats.get_mut(&thread) {
                    chat.file_changes = changes;
                }
                ws.measure_again = true;
                ws.agent_list.measure_again = true;
                cx.notify();
            },
        );
    }
}
