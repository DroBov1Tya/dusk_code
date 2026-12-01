//! A settings row under its shared name, with a dot when it differs from the default and
//! a reset on hover; the page's reset beside its title; and the search over the menu,
//! whose hit lights its row and scrolls to it.

use crate::{
    api,
    state::{View, state},
    ui::{confirm, run},
};
use dusk_protocol::config::{SearchHit, SettingRow, Settings, SettingsPage as Page, search};
use leptos::prelude::*;
use std::cell::OnceCell;

/// The settings as last read and how to read them again, for the rows of every page.
#[derive(Clone, Copy)]
pub struct Marks {
    pub panel: RwSignal<Option<Settings>>,
    pub reload: Callback<()>,
}

thread_local! {
    static FOCUS: OnceCell<RwSignal<Option<SettingRow>>> = const { OnceCell::new() };
    static QUERY: OnceCell<RwSignal<String>> = const { OnceCell::new() };
}

/// What is typed in the search; kept while a hit opens another page.
pub fn query() -> RwSignal<String> {
    QUERY.with(|cell| *cell.get_or_init(|| RwSignal::new(String::new())))
}

/// The row a search hit opened. It outlives the page, which is drawn anew when it changes.
pub fn focus() -> RwSignal<Option<SettingRow>> {
    FOCUS.with(|cell| *cell.get_or_init(|| RwSignal::new(None)))
}

fn changed(marks: Option<Marks>, row: SettingRow) -> bool {
    let (Some(marks), Some(key)) = (marks, row.key()) else {
        return false;
    };
    marks.panel.with(|panel| {
        panel
            .as_ref()
            .is_some_and(|settings| settings.changed.iter().any(|changed| changed == key))
    })
}

fn reset(keys: Vec<String>, marks: Marks) {
    run(api::reset_settings(keys), move |()| marks.reload.run(()));
}

/// A row with a name, a line and a control, under the row's shared name; `hint` replaces
/// the shared line when it says more, such as the value now.
#[component]
pub fn Setting(
    row: SettingRow,
    #[prop(optional, into)] hint: Option<String>,
    children: Children,
) -> impl IntoView {
    let marks = use_context::<Marks>();
    let node = NodeRef::<leptos::html::Div>::new();
    let lit = move || focus().get() == Some(row);
    // Scrolled to once drawn, whether the hit opened this page or the one already open.
    Effect::new(move |_| {
        if lit()
            && let Some(element) = node.get()
        {
            element.scroll_into_view_with_bool(true);
        }
    });
    let hint = hint.unwrap_or_else(|| row.hint().to_owned());
    view! {
        <div class="row setting" class:lit=lit node_ref=node>
            <div class="row-text">
                <div class="row-name">
                    {row.label()}
                    <Show when=move || changed(marks, row)>
                        <span class="changed-dot" title="Changed from the default"></span>
                    </Show>
                </div>
                <div class="row-hint">{hint}</div>
            </div>
            <div class="row-control">
                <Show when=move || changed(marks, row)>
                    <button class="ghost reset" title="Back to the default" on:click=move |_| {
                        if let (Some(marks), Some(key)) = (marks, row.key()) {
                            reset(vec![key.to_owned()], marks);
                        }
                    }>"Reset"</button>
                </Show>
                {children()}
            </div>
        </div>
    }
}

/// Beside the page's title while a row on it differs from the default: resets them all
/// once the user agrees.
#[component]
pub fn PageReset(page: Page) -> impl IntoView {
    let marks = use_context::<Marks>();
    let keys = move || -> Vec<String> {
        let Some(marks) = marks else {
            return Vec::new();
        };
        let changed = marks
            .panel
            .with(|panel| panel.as_ref().map(|p| p.changed.clone()))
            .unwrap_or_default();
        SettingRow::page_keys(page)
            .into_iter()
            .filter(|key| changed.contains(key))
            .collect()
    };
    view! {
        <Show when=move || !keys().is_empty()>
            <button class="ghost page-reset" title="Every changed setting on this page back to its default" on:click=move |_| {
                let keys = keys();
                let count = match keys.len() {
                    1 => "1 setting".to_owned(),
                    count => format!("{count} settings"),
                };
                if let Some(marks) = marks
                    && confirm(&format!("Reset {count} on this page to the default?"))
                {
                    reset(keys, marks);
                }
            }>"Reset page"</button>
        </Show>
    }
}

/// The search field over the menu, and the hits on the pages this app has while
/// something is typed.
#[component]
pub fn Search(has: fn(Page) -> bool) -> impl IntoView {
    let app = state();
    let query = query();
    let hits = move || -> Vec<SearchHit> {
        search(&query.get())
            .into_iter()
            .filter(|hit| has(hit.page()))
            .collect()
    };
    let open = move |hit: SearchHit| {
        focus().set(match hit {
            SearchHit::Row(row) => Some(row),
            SearchHit::Page(_) => None,
        });
        app.show(View::Settings(hit.page()));
    };
    view! {
        <input type="search" class="settings-search" placeholder="Search settings" aria-label="Search settings"
            prop:value=move || query.get()
            on:input=move |ev| query.set(event_target_value(&ev))
            on:keydown=move |ev| match ev.key().as_str() {
                "Enter" => if let Some(hit) = hits().first().copied() { open(hit) },
                "Escape" => query.set(String::new()),
                _ => (),
            } />
        <Show when=move || !query.with(|q| q.trim().is_empty())>
            {move || {
                let found = hits();
                if found.is_empty() {
                    return view! { <p class="muted nav-empty">"Nothing found"</p> }.into_any();
                }
                found.into_iter().map(|hit| {
                    let place = match hit {
                        SearchHit::Page(page) => page.group().label(),
                        SearchHit::Row(row) => row.page().label(),
                    };
                    view! {
                        <button class="nav-item nav-hit" on:click=move |_| open(hit)>
                            <span>{hit.label()}</span>
                            <span class="muted">{place}</span>
                        </button>
                    }
                }).collect_view().into_any()
            }}
        </Show>
    }
}
