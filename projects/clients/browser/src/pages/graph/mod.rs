//! The project graph: what agents wrote about a project's files, one file at a time. The
//! file list on the left, the focused file in the middle as a honeycomb (or as trees of
//! what it calls and what uses it), the selected node's record on the right. The agent
//! writes the graph when asked (`/graph`); this page reads it and lets the user correct it.

mod calls;
mod comb;
pub mod data;
mod details;
mod files;
mod tree;

use crate::{
    state::{AppState, View, state},
    ui::{Icon, IconName, run},
};
use dusk_protocol::project::{GraphFile, GraphMark, GraphOverview};
use leptos::prelude::*;

/// A place the view can go back to: a file and its selected node.
type Place = (String, Option<String>);

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Comb,
    Tree,
}

/// What the page shows, shared by its parts.
#[derive(Clone, Copy)]
struct Graph {
    id: StoredValue<String>,
    overview: RwSignal<Option<GraphOverview>>,
    /// The focused file's path, and its record once read (none: not in the graph).
    focus: RwSignal<Option<String>>,
    file: RwSignal<Option<GraphFile>>,
    /// The node selected in the focused file; none shows the file itself.
    selected: RwSignal<Option<String>>,
    back: RwSignal<Vec<Place>>,
    forward: RwSignal<Vec<Place>>,
    mode: RwSignal<Mode>,
    /// Counts the files asked for, so an answer that arrives late does not replace a newer one.
    asked: StoredValue<u64>,
}

impl Graph {
    fn new(id: String) -> Self {
        Self {
            id: StoredValue::new(id),
            overview: RwSignal::new(None),
            focus: RwSignal::new(None),
            file: RwSignal::new(None),
            selected: RwSignal::new(None),
            back: RwSignal::new(Vec::new()),
            forward: RwSignal::new(Vec::new()),
            mode: RwSignal::new(Mode::Comb),
            asked: StoredValue::new(0),
        }
    }

    fn id(self) -> String {
        self.id.get_value()
    }

    fn here(self) -> Option<Place> {
        let path = self.focus.get_untracked()?;
        Some((path, self.selected.get_untracked()))
    }

    fn load_overview(self) {
        run(calls::overview(self.id()), move |overview| {
            // The first look goes to the file with the most nodes.
            // Only while the page is there and nothing was picked yet.
            if self.focus.try_get_untracked() == Some(None)
                && let Some(entry) = (overview.files.iter())
                    .filter(|entry| entry.mark != GraphMark::Missing)
                    .max_by_key(|entry| entry.nodes)
            {
                self.show(entry.path.clone(), None);
            }
            self.overview.set(Some(overview));
        });
    }

    /// Re-centres on `path` with `node` selected, keeping where the view was to go back.
    fn go(self, path: String, node: Option<String>) {
        if self.focus.get_untracked().as_deref() == Some(path.as_str()) {
            self.selected.set(node);
            return;
        }
        if let Some(here) = self.here() {
            self.back.update(|back| back.push(here));
        }
        self.forward.update(Vec::clear);
        self.show(path, node);
    }

    fn step(self, back: bool) {
        let (from, to) = match back {
            true => (self.back, self.forward),
            false => (self.forward, self.back),
        };
        let Some(place) = from.try_update(Vec::pop).flatten() else {
            return;
        };
        if let Some(here) = self.here() {
            to.update(|places| places.push(here));
        }
        self.show(place.0, place.1);
    }

    fn show(self, path: String, node: Option<String>) {
        self.asked.update_value(|asked| *asked += 1);
        let asked = self.asked.get_value();
        self.focus.set(Some(path.clone()));
        self.selected.set(node);
        run(calls::file(self.id(), path), move |file| {
            // The page may be gone by the time the answer comes.
            if self.asked.try_get_value() == Some(asked) {
                self.file.set(file);
            }
        });
    }

    /// The record a correction answered with. A correction of another file (an edge into
    /// this one) leaves the view where it is and reads the focused file again.
    fn fixed(self, file: Option<GraphFile>, of: &str) {
        // The page is gone, or showed no file: nothing to bring up to date.
        let Some(Some(path)) = self.focus.try_get_untracked() else {
            return;
        };
        match path == of {
            true => {
                let kept = self.selected.get_untracked().filter(|name| {
                    (file.as_ref()).is_some_and(|file| file.nodes.iter().any(|n| n.name == *name))
                });
                self.selected.set(kept);
                self.file.set(file);
            }
            false => self.show(path, self.selected.get_untracked()),
        }
        self.load_overview();
    }
}

/// Opens the graph of the project `id`.
pub fn open(id: String) {
    state().show(View::Graph(id));
}

/// Sends `text` (a `/graph` command) into the project's chat open on this page, or a new
/// chat of the project, and shows that chat so the user sees the agent work.
fn describe(app: AppState, project_id: &str, text: &str) {
    let Some(project) = app.project_by_id(project_id) else {
        return app.fail("This project is gone.");
    };
    let dir = project.dir.display().to_string();
    let open = app.threads.with_untracked(|threads| {
        threads
            .iter()
            .filter(|thread| thread.project.as_deref() == Some(dir.as_str()))
            .find(|thread| app.chat(&thread.id).is_some() && !app.reads_archived(&thread.id))
            .map(|thread| thread.id.clone())
    });
    match open {
        Some(thread_id) => {
            app.send(Some(thread_id.clone()), text.to_owned(), false, Vec::new());
            app.show(View::Chat(Some(thread_id)));
        }
        None => {
            app.new_chat(Some(project_id.to_owned()));
            app.send(None, text.to_owned(), false, Vec::new());
        }
    }
}

#[component]
pub fn GraphPage(id: String) -> impl IntoView {
    let app = state();
    let Some(project) = app.project_by_id(&id) else {
        return view! { <p class="muted pad">"This project is gone."</p> }.into_any();
    };
    let graph = Graph::new(id.clone());
    graph.load_overview();
    let headline = move || {
        graph
            .overview
            .with(|o| o.as_ref().map(GraphOverview::headline))
    };
    let stale = move || graph.overview.with(|o| o.as_ref().map_or(0, |o| o.stale));
    // Read, and empty: only a change of these draws the body again, so a fresh overview
    // after a correction keeps the search and the folded folders.
    let phase = Memo::new(move |_| {
        graph
            .overview
            .with(|o| (o.is_some(), o.as_ref().is_some_and(|o| o.described == 0)))
    });
    let (describe_id, update_id) = (id.clone(), id.clone());
    view! {
        <div class="graph-page">
            <header class="graph-head">
                <div class="graph-title">
                    <h2>{project.name.clone()}" · Project graph"</h2>
                    <p class="muted">{move || headline().unwrap_or_else(|| "Reading the graph…".into())}</p>
                </div>
                <span class="grow"></span>
                <Show when=move || { stale() > 0 }>
                    <button class="ghost" title="Has the agent describe the files that changed since"
                        on:click={let id = update_id.clone(); move |_| describe(app, &id, "/graph update")}>
                        <Icon name=IconName::RefreshCw />"Update stale"
                    </button>
                </Show>
                // The empty page holds its own, under what it explains.
                <Show when=move || phase.get() != (true, true)>
                    <button class="primary" title="Has the agent describe the files not described yet"
                        on:click={let id = describe_id.clone(); move |_| describe(app, &id, "/graph")}>
                        "Describe project"
                    </button>
                </Show>
            </header>
            {move || match phase.get() {
                (false, _) => view! { <p class="muted pad">"Reading the graph…"</p> }.into_any(),
                (true, true) => view! {
                    <div class="graph-empty">
                        <h3>"Nothing described yet"</h3>
                        <p class="muted">"The agent writes the graph when you ask it: what each file is for, what is in it and what it uses. Nothing reads the code on its own."</p>
                        <button class="primary" on:click={let id = id.clone(); move |_| describe(app, &id, "/graph")}>"Describe project"</button>
                    </div>
                }.into_any(),
                (true, false) => view! {
                    <div class="graph-body">
                        <files::Files graph />
                        <Centre graph />
                        <details::Details graph />
                    </div>
                }.into_any(),
            }}
        </div>
    }
    .into_any()
}

/// The middle: where the view is, and the focused file as a honeycomb or as trees.
#[component]
fn Centre(graph: Graph) -> impl IntoView {
    let app = state();
    let missing = move || {
        graph.file.with(|file| match file {
            None => Some(None),
            Some(file) if file.mark == GraphMark::Missing && file.nodes.is_empty() => {
                Some(Some(file.path.clone()))
            }
            Some(_) => None,
        })
    };
    view! {
        <section class="graph-centre">
            <div class="graph-bar">
                <button class="icon" title="Back" aria-label="Back"
                    disabled=move || graph.back.with(Vec::is_empty)
                    on:click=move |_| graph.step(true)><Icon name=IconName::ChevronLeft /></button>
                <button class="icon" title="Forward" aria-label="Forward"
                    disabled=move || graph.forward.with(Vec::is_empty)
                    on:click=move |_| graph.step(false)><Icon name=IconName::ChevronRight /></button>
                <Crumbs graph />
                <span class="grow"></span>
                <div class="graph-toggle" role="group" aria-label="View">
                    <button class:on=move || graph.mode.get() == Mode::Comb
                        aria-pressed=move || (graph.mode.get() == Mode::Comb).to_string()
                        on:click=move |_| graph.mode.set(Mode::Comb)>"Honeycomb"</button>
                    <button class:on=move || graph.mode.get() == Mode::Tree
                        aria-pressed=move || (graph.mode.get() == Mode::Tree).to_string()
                        on:click=move |_| graph.mode.set(Mode::Tree)>"Tree"</button>
                </div>
            </div>
            {move || match (graph.focus.get().is_some(), missing()) {
                (false, _) => view! { <p class="muted pad">"Pick a file on the left."</p> }.into_any(),
                (true, Some(None)) => view! { <p class="muted pad">"This file is not in the graph."</p> }.into_any(),
                (true, Some(Some(path))) => view! {
                    <div class="graph-empty">
                        <p class="muted">"This file is not described yet."</p>
                        <button class="ghost" on:click=move |_| {
                            let text = format!("/graph {path}");
                            describe(app, &graph.id(), &text)
                        }>"Describe this file"</button>
                    </div>
                }.into_any(),
                (true, None) => match graph.mode.get() {
                    Mode::Comb => view! { <comb::Comb graph /> }.into_any(),
                    Mode::Tree => view! { <tree::Trees graph /> }.into_any(),
                },
            }}
        </section>
    }
}

/// The focused path, a part at a time, and the selected node after it.
#[component]
fn Crumbs(graph: Graph) -> impl IntoView {
    let parts = move || {
        graph.focus.get().map(|path| {
            let parts: Vec<String> = path.split('/').map(str::to_owned).collect();
            let last = parts.len().saturating_sub(1);
            parts
                .into_iter()
                .enumerate()
                .map(|(index, part)| match index == last {
                    true => view! {
                        <button class="crumb-file" title="Show the file itself"
                            on:click=move |_| graph.selected.set(None)>{part}</button>
                    }
                    .into_any(),
                    false => {
                        view! { <span>{part}</span><span class="crumb-sep">"/"</span> }.into_any()
                    }
                })
                .collect_view()
        })
    };
    view! {
        <nav class="graph-crumbs" aria-label="Focused file">
            {parts}
            {move || graph.selected.get().map(|node| view! {
                <span class="crumb-sep">"›"</span>
                <span class="crumb-node">{node}</span>
            })}
        </nav>
    }
}
