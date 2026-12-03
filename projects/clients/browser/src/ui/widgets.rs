//! Controls every page draws: switches, titled sections, rows, a yes-or-no question.

use leptos::prelude::*;

/// A toggle that calls `change` with the new state.
#[component]
pub fn Switch(
    #[prop(into)] on: Signal<bool>,
    change: impl Fn(bool) + 'static,
    #[prop(optional, into)] label: String,
) -> impl IntoView {
    view! {
        <label class="switch">
            <input
                type="checkbox"
                prop:checked=move || on.get()
                on:change=move |ev| change(event_target_checked(&ev))
            />
            <span class="track"></span>
            <span class="label">{label}</span>
        </label>
    }
}

/// A titled block of a settings page.
#[component]
pub fn Section(#[prop(into)] title: String, children: Children) -> impl IntoView {
    view! {
        <section class="section">
            <h3>{title}</h3>
            {children()}
        </section>
    }
}

/// A row with a name, a hint and a control.
#[component]
pub fn Row(
    #[prop(into)] name: String,
    #[prop(optional, into)] hint: String,
    children: Children,
) -> impl IntoView {
    view! {
        <div class="row">
            <div class="row-text">
                <div class="row-name">{name}</div>
                <div class="row-hint">{hint}</div>
            </div>
            <div class="row-control">{children()}</div>
        </div>
    }
}

/// An empty place, as the desktop app draws it: the place's icon in a round well, one line
/// that says what goes here, and the one thing to do about it, so it is never a dead end.
#[component]
pub fn Empty(
    icon: super::IconName,
    #[prop(into)] line: String,
    #[prop(optional)] children: Option<Children>,
) -> impl IntoView {
    view! {
        <div class="empty-place">
            <span class="empty-icon"><super::Icon name=icon /></span>
            <p>{line}</p>
            {children.map(|children| children())}
        </div>
    }
}

/// A native yes/no question; the page has nothing else to ask it with.
pub fn confirm(question: &str) -> bool {
    web_sys::window()
        .and_then(|window| window.confirm_with_message(question).ok())
        .unwrap_or(false)
}

/// The class that colours text in a tone the protocol names, such as a task's status.
pub fn tone_text(tone: dusk_protocol::thread::Tone) -> &'static str {
    use dusk_protocol::thread::Tone;
    match tone {
        Tone::Neutral => "tone-muted",
        Tone::Info => "tone-info",
        Tone::Success => "tone-good",
        Tone::Warning => "tone-warn",
        Tone::Danger => "tone-bad",
        Tone::Accent => "tone-accent",
    }
}
