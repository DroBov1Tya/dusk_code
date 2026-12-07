//! What a step changed in a file, under the step: a line that names the file and counts
//! its lines, then the hunks. `+` and `-` stand before every changed line, so it reads
//! without colour; where a line was rewritten the part that differs is bold. A long diff
//! shows its first lines and unfolds to the rest. The same block shows the change an
//! approval asks a yes for. Everything is a file's text, drawn as text nodes.

use super::blocks::Source;
use crate::{api, state::Chat};
use dusk_protocol::project::{
    DiffKind, DiffLine, EditKind, rewritten_parts, unified_counts, unified_hunks,
};
use leptos::prelude::*;

/// Rows of a diff shown before it is unfolded.
const FOLDED_ROWS: usize = 14;

/// Reads what the thread's steps changed in files. An extra: without it the steps stand
/// as they are.
pub fn load(thread_id: String, chat: Chat) {
    crate::ui::run(
        async move { api::file_changes(&thread_id).await },
        move |changes| chat.update(|c| c.file_changes = changes),
    );
}

/// Whether the switch in Appearance draws the diffs under the steps; the status carries it.
pub fn shown() -> Memo<bool> {
    let status = crate::state::state().status;
    Memo::new(move |_| status.with(|s| s.as_ref().is_some_and(|s| s.edit_diffs)))
}

/// The blocks of the files the step `call_id` changed, while the switch draws them.
#[component]
pub fn FileChanges(call_id: String, source: Source) -> impl IntoView {
    let on = shown();
    let changes = move || {
        if !on.get() {
            return Vec::new();
        }
        source.with(|c| {
            c.file_changes_of(&call_id)
                .map(|change| {
                    let word = match change.kind {
                        EditKind::Created => "new file",
                        EditKind::Modified => "edit",
                        EditKind::Deleted => "deleted",
                    };
                    (
                        change.change_id.clone(),
                        word,
                        change.path.clone(),
                        change.diff.clone(),
                    )
                })
                .collect::<Vec<_>>()
        })
    };
    view! {
        <For each=changes key=|change| change.0.clone() let:change>
            <div class="file-change"><DiffBlock word=change.1 path=change.2 diff=change.3 folded=true /></div>
        </For>
    }
}

/// `text` without the characters that could move or hide what a line says; tabs stay.
fn plain(text: &str) -> String {
    text.chars()
        .filter(|c| {
            (!c.is_control() || *c == '\t')
                && !matches!(c, '\u{2028}' | '\u{2029}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
        .collect()
}

fn row(line: &DiffLine, own: Option<(usize, usize)>) -> impl IntoView + use<> {
    let (class, mark) = match line.kind {
        DiffKind::Context => ("same", " "),
        DiffKind::Added => ("added", "+"),
        DiffKind::Removed => ("removed", "-"),
    };
    let number = match line.kind {
        DiffKind::Removed => line.old,
        _ => line.new,
    };
    let text = &line.text;
    let (from, to) = own.map_or((text.len(), text.len()), |(from, to)| {
        (from.min(text.len()), to.min(text.len()))
    });
    view! {
        <div class=class>
            <span class="diff-number">{number.map(|n| n.to_string())}</span>
            <span class="diff-mark">{mark}</span>
            <span class="diff-text">{plain(&text[..from])}<b>{plain(&text[from..to])}</b>{plain(&text[to..])}</span>
        </div>
    }
}

/// One file's change: `word path +N -M`, then the diff. With `folded`, its first rows
/// and a button for the rest; without, all of it, for a box that scrolls.
#[component]
pub fn DiffBlock(
    word: &'static str,
    path: String,
    diff: Option<String>,
    folded: bool,
) -> impl IntoView {
    let open = RwSignal::new(!folded);
    let (added, removed) = diff.as_deref().map_or((0, 0), unified_counts);
    let counted = match (added, removed) {
        (0, 0) => String::new(),
        (added, 0) => format!("+{added}"),
        (0, removed) => format!("\u{2212}{removed}"),
        (added, removed) => format!("+{added} \u{2212}{removed}"),
    };
    let cut = diff
        .as_deref()
        .and_then(|diff| diff.lines().last())
        .is_some_and(|line| line.starts_with("[diff cut"));
    let hunks = StoredValue::new(diff.as_deref().map(unified_hunks));
    let total = hunks.with_value(|hunks| {
        hunks.as_ref().map_or(0, |hunks| {
            hunks.iter().map(|hunk| hunk.lines.len()).sum::<usize>()
        })
    });
    let rows = move || {
        let cap = if open.get() { usize::MAX } else { FOLDED_ROWS };
        hunks.with_value(|hunks| {
            let mut drawn = 0;
            let mut rows = Vec::new();
            for (at, hunk) in hunks.iter().flatten().enumerate() {
                if drawn >= cap {
                    break;
                }
                if at > 0 {
                    rows.push(view! { <div class="diff-gap">"\u{22EF}"</div> }.into_any());
                }
                let own = rewritten_parts(&hunk.lines);
                for (line, own) in hunk.lines.iter().zip(own).take(cap - drawn) {
                    drawn += 1;
                    rows.push(row(line, own).into_any());
                }
            }
            rows
        })
    };
    view! {
        <div class="file-change-head">
            <span class="muted">{word}</span>
            <span class="file-change-path">{plain(&path)}</span>
            <span class="muted">{counted}</span>
        </div>
        {match hunks.with_value(Option::is_some) {
            true => view! { <div class="file-diff">{rows}</div> }.into_any(),
            false => view! { <div class="muted">"No diff kept"</div> }.into_any(),
        }}
        {(folded && total > FOLDED_ROWS).then(|| view! {
            <button class="ghost file-diff-more" data-ui="chat.fold_file_diff" aria-expanded=move || open.get().to_string() on:click=move |_| open.update(|o| *o = !*o)>
                {move || match open.get() {
                    true => "Show less".to_owned(),
                    false => format!("{} more lines", total - FOLDED_ROWS),
                }}
            </button>
        })}
        {cut.then(|| view! { <div class="muted">"The diff was cut at its cap"</div> })}
    }
}
