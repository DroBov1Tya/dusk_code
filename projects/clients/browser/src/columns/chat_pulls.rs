//! The pull requests of a chat beside its title in the list, as the desktop app has them:
//! an icon and their count, and under the pointer a card that lists them, the last linked
//! first, with the state, the repository and number, and the size of each. One the core
//! has not read yet is listed with its state unknown. The core keeps the list
//! (`Thread::pulls`, `ThreadEvent::Pulls`); nothing is read here. Every word goes in as a
//! text node: titles are the forge's text, not markup.

use crate::{
    state::state,
    ui::{Icon, IconName},
};
use dusk_protocol::project::{PullState, ThreadPull};
use leptos::{html, prelude::*};

#[component]
pub fn ChatPulls(id: String) -> impl IntoView {
    let app = state();
    let pulls = Memo::new(move |_| {
        app.threads.with(|threads| {
            let kept = threads.iter().find(|thread| thread.id == id);
            kept.map(|thread| thread.pulls.iter().rev().cloned().collect::<Vec<_>>())
                .unwrap_or_default()
        })
    });
    // Where the card opens: it stands fixed in the window, so the list's scroll does not
    // cut it off.
    let open = RwSignal::new(None::<(f64, f64)>);
    let anchor = NodeRef::<html::Span>::new();
    let show = move || {
        if let Some(element) = anchor.get_untracked() {
            let rect = element.get_bounding_client_rect();
            open.set(Some((rect.left(), rect.bottom())));
        }
    };
    view! {
        <Show when=move || pulls.with(|pulls| !pulls.is_empty())>
            <span class="chat-pulls" node_ref=anchor tabindex="0"
                aria-label=move || count(pulls.with(Vec::len))
                on:mouseenter=move |_| show() on:focus=move |_| show()
                on:mouseleave=move |_| open.set(None) on:blur=move |_| open.set(None)>
                <Icon name=IconName::GitPullRequest />
                <span>{move || pulls.with(Vec::len)}</span>
                {move || open.get().map(|(left, top)| view! {
                    <div class="chat-pulls-card" style:left=format!("{left}px") style:top=format!("{top}px")>
                        <span class="muted">{count(pulls.with(Vec::len))}</span>
                        <ul>
                            {pulls.get().into_iter().map(|kept| view! { <PullRow kept /> }).collect_view()}
                        </ul>
                    </div>
                })}
            </span>
        </Show>
    }
}

#[component]
fn PullRow(kept: ThreadPull) -> impl IntoView {
    let place = format!("{} #{}", kept.repository, kept.number);
    let (title, state, size, url) = match &kept.pull {
        Some(pull) => (
            pull.title.clone(),
            state_word(pull.state),
            Some((
                format!("+{}", pull.added),
                format!("\u{2212}{}", pull.removed),
            )),
            pull.url.clone(),
        ),
        None => (
            format!("Pull request #{}", kept.number),
            "State unknown",
            None,
            kept.url.clone(),
        ),
    };
    let class = kept
        .pull
        .as_ref()
        .map_or("unknown", |pull| state_class(pull.state));
    let href = url.starts_with("https://").then_some(url);
    view! {
        <li>
            <a href=href target="_blank" rel="noopener noreferrer">
                <span class="pull-title">{title}</span>
                <span class="chat-pull-facts">
                    <span class=format!("chat-pull-state {class}")>{state}</span>
                    <span class="muted">{place}</span>
                    {size.map(|(added, removed)| view! {
                        <span class="add">{added}</span>
                        <span class="del">{removed}</span>
                    })}
                </span>
            </a>
        </li>
    }
}

fn count(n: usize) -> String {
    if n == 1 {
        "1 pull request".to_owned()
    } else {
        format!("{n} pull requests")
    }
}

fn state_class(state: PullState) -> &'static str {
    match state {
        PullState::Open => "open",
        PullState::Draft => "draft",
        PullState::Merged => "merged",
        PullState::Closed => "closed",
    }
}

fn state_word(state: PullState) -> &'static str {
    match state {
        PullState::Open => "Open",
        PullState::Draft => "Draft",
        PullState::Merged => "Merged",
        PullState::Closed => "Closed",
    }
}
