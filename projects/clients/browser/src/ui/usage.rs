//! A provider's usage windows drawn small: a word, a thin bar and the share for each, so
//! they sit on one line beside a balance.

use dusk_protocol::model::{PlanWindow, RateLimits, WARN_PERCENT, reset_words};
use leptos::prelude::*;

/// A window's bar class: the accent, amber from `WARN_PERCENT` on, red once used up.
pub fn window_tone(percent: u8) -> &'static str {
    match percent {
        100.. => "tone-bad",
        p if p >= WARN_PERCENT => "tone-warn",
        _ => "tone-accent",
    }
}

/// "5h ▬▬ 62% · resets in 2h 10m" for every window; nothing without one.
#[component]
pub fn UsageStrip(limits: RateLimits) -> impl IntoView {
    (!limits.plan.is_empty()).then(|| {
        view! { <div class="usage-strip">{limits.plan.into_iter().map(item).collect_view()}</div> }
    })
}

fn item(window: PlanWindow) -> impl IntoView {
    let percent = window.used_percent.min(100);
    let mut said = window.name();
    if let Some(amount) = window.amount_text() {
        said.push_str(&format!(": {amount}"));
    }
    let share = format!("{}%", window.fraction() * 100.);
    let warn = window.is_warning().then_some(window_tone(percent));
    view! {
        <span class="usage-item muted" title=said>
            {window.short()}
            <span class="limits-bar"><span class=window_tone(percent) style:width=share></span></span>
            <span class=warn.unwrap_or("usage-share")>{format!("{percent}%")}</span>
            {window.resets_in.map(|s| format!("\u{00B7} resets in {}", reset_words(s)))}
        </span>
    }
}
