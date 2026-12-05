//! What the context holds: the total against the limit and each part, which unfolds to
//! what it is made of. The Overview draws it as one of its sections.

use crate::ui::compact;
use dusk_protocol::thread::ContextReport;
use leptos::prelude::*;

/// `filled` is the chat's own count, used and limit, which the ring shows too; until the
/// chat told one, the report's count stands in.
pub fn report_view(report: ContextReport, filled: Option<(u64, u64)>) -> impl IntoView {
    let saved = report.saved_line();
    let (used, limit) = filled
        .filter(|&(_, limit)| limit > 0)
        .unwrap_or((report.total, report.limit));
    view! {
        <p>{format!("{} of {} tokens", compact(used), compact(limit))}</p>
        {saved.map(|saved| view! { <p class="muted">{saved}</p> })}
        {report.sections.into_iter().map(|section| view! {
            <details class="section-row">
                <summary><span>{section.name}</span><span class="muted">{compact(section.tokens)}</span></summary>
                <ul>{section.items.into_iter().map(|(name, tokens)| view! {
                    <li><span>{name}</span><span class="muted">{compact(tokens)}</span></li>
                }).collect_view()}</ul>
            </details>
        }).collect_view()}
    }
}
