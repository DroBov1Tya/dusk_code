//! The record of the selected node, or of the focused file when none is: what it is, what
//! it calls and what uses it, how old the record is, and the user's corrections.

use super::{Graph, calls};
use crate::ui::{confirm, run};
use dusk_protocol::project::{GraphCommit, GraphFile, GraphFix, GraphLink, GraphMark};
use leptos::prelude::*;

/// What the panel shows, taken from the file once per change.
#[derive(Clone, PartialEq)]
struct Shown {
    path: String,
    /// None for the file itself.
    node: Option<String>,
    kind: String,
    tags: Vec<String>,
    line: Option<u32>,
    summary: String,
    by_user: bool,
    stale: bool,
    commit: Option<GraphCommit>,
    out: Vec<GraphLink>,
    used_by: Vec<GraphLink>,
}

fn shown(file: &GraphFile, selected: Option<&str>) -> Shown {
    let node = selected.and_then(|name| file.nodes.iter().find(|n| n.name == name));
    match node {
        Some(node) => Shown {
            path: file.path.clone(),
            node: Some(node.name.clone()),
            kind: node.kind.clone(),
            tags: node.tags.clone(),
            line: node.line,
            summary: node.summary.clone(),
            by_user: node.by_user,
            stale: node.stale || file.mark == GraphMark::Stale,
            commit: file.commit.clone(),
            out: node.out.clone(),
            used_by: node.used_by.clone(),
        },
        None => Shown {
            path: file.path.clone(),
            node: None,
            kind: format!("file · {} lines", file.lines),
            tags: Vec::new(),
            line: None,
            summary: file.summary.clone(),
            by_user: file.by_user,
            stale: file.mark == GraphMark::Stale,
            commit: file.commit.clone(),
            out: file.out.clone(),
            used_by: file.used_by.clone(),
        },
    }
}

#[component]
pub fn Details(graph: Graph) -> impl IntoView {
    let current = Memo::new(move |_| {
        let selected = graph.selected.get();
        graph
            .file
            .with(|file| file.as_ref().map(|file| shown(file, selected.as_deref())))
    });
    view! {
        <aside class="graph-details" aria-label="Details">
            {move || current.get().map(|shown| panel(graph, shown))}
        </aside>
    }
}

fn panel(graph: Graph, shown: Shown) -> impl IntoView {
    let editing = RwSignal::new(None::<String>);
    let place = match shown.line {
        Some(line) => format!("{}:{line}", shown.path),
        None => shown.path.clone(),
    };
    let title = shown.node.clone().unwrap_or_else(|| {
        let name = shown.path.rsplit('/').next().unwrap_or(&shown.path);
        name.to_owned()
    });
    let stale = shown.stale.then(|| {
        let at = shown
            .commit
            .as_ref()
            .map(|commit| format!(" at {}", commit.short()))
            .unwrap_or_default();
        view! { <p class="graph-stale">{format!("Written{at}; the file changed since. \"Update stale\" has the agent describe it again.")}</p> }
    });
    let tags = shown
        .tags
        .iter()
        .map(|tag| view! { <span class="chip">{tag.clone()}</span> })
        .collect_view();
    let summary = shown.summary.clone();
    let save = {
        let (path, node) = (shown.path.clone(), shown.node.clone());
        move |_| {
            let Some(text) = editing.get_untracked() else {
                return;
            };
            let fix = match node.clone() {
                Some(name) => GraphFix::Node { name, text },
                None => GraphFix::Summary { text },
            };
            let path = path.clone();
            let of = path.clone();
            run(calls::fix(graph.id(), path, fix), move |file| {
                editing.set(None);
                graph.fixed(file, &of);
            });
        }
    };
    // Only opening and closing the editor draws it again; typing keeps the box (and focus).
    let open = Memo::new(move |_| editing.with(Option::is_some));
    let area = NodeRef::<leptos::html::Textarea>::new();
    Effect::new(move |_| {
        if let Some(area) = area.get() {
            let _ = area.focus();
        }
    });
    let description = move || match open.get() {
        true => view! {
            <textarea rows="5" aria-label="Description" node_ref=area
                prop:value=move || editing.get().unwrap_or_default()
                on:input=move |ev| editing.set(Some(event_target_value(&ev)))></textarea>
            <div class="row-actions">
                <button class="primary" on:click=save.clone()>"Save"</button>
                <button class="ghost" on:click=move |_| editing.set(None)>"Cancel"</button>
            </div>
        }
        .into_any(),
        false => {
            let text = summary.clone();
            let empty = text.trim().is_empty();
            let start = summary.clone();
            view! {
                <p class="graph-summary" class:muted=empty>{if empty { "No description.".to_owned() } else { text }}</p>
                <button class="under" on:click=move |_| editing.set(Some(start.clone()))>"Correct the description"</button>
            }
            .into_any()
        }
    };
    let calls_list = links(graph, &shown, false);
    let used_list = links(graph, &shown, true);
    view! {
        <div class="graph-panel">
            <h3 class="graph-name">{title}</h3>
            <p class="muted graph-meta">{shown.kind.clone()}" · "<code>{place}</code>
                {shown.by_user.then_some(" · corrected by you")}</p>
            <div class="graph-tags">{tags}</div>
            {stale}
            {description}
            <h4>"Calls"</h4>
            {calls_list}
            <h4>"Used by"</h4>
            {used_list}
        </div>
    }
}

/// The edges out of what is shown (`incoming` false) or into it, each a way to walk on
/// and to remove a wrong one.
fn links(graph: Graph, shown: &Shown, incoming: bool) -> AnyView {
    let list = if incoming { &shown.used_by } else { &shown.out };
    if list.is_empty() {
        return view! { <p class="muted">"None recorded."</p> }.into_any();
    }
    let rows = list
        .iter()
        .map(|link| {
            let name = match (&link.path, &link.node) {
                (Some(path), Some(node)) if *path == shown.path => node.clone(),
                (Some(path), Some(node)) => format!("{path} › {node}"),
                (Some(path), None) => path.clone(),
                (None, _) => format!("{} (not in the graph)", link.to),
            };
            let walk = link.path.clone().map(|path| (path, link.node.clone()));
            // Removing an edge in is a correction of the file it starts in.
            let (fix_path, from) = match incoming {
                false => (Some(shown.path.clone()), shown.node.clone()),
                true => (link.path.clone(), link.node.clone()),
            };
            let remove = fix_path.map(|path| {
                let fix = GraphFix::RemoveEdge {
                    from,
                    to: link.to.clone(),
                    kind: link.kind.clone(),
                };
                let question = format!("Remove the edge \"{} {}\" from the graph?", link.kind, link.to);
                view! {
                    <button class="icon edge-remove" title="Remove this edge" aria-label="Remove this edge"
                        on:click=move |_| {
                            if !confirm(&question) {
                                return;
                            }
                            let (path, fix) = (path.clone(), fix.clone());
                            let of = path.clone();
                            run(calls::fix(graph.id(), path, fix), move |file| graph.fixed(file, &of));
                        }>"×"</button>
                }
            });
            let stale = link.stale.then_some(view! { <span class="muted">" (stale)"</span> });
            view! {
                <li>
                    <span class="edge-kind">{link.kind.clone()}</span>
                    {match walk {
                        Some((path, node)) => view! {
                            <button class="link" on:click=move |_| graph.go(path.clone(), node.clone())>{name}</button>
                        }.into_any(),
                        None => view! { <span class="muted">{name}</span> }.into_any(),
                    }}
                    {stale}
                    <span class="grow"></span>
                    {remove}
                </li>
            }
        })
        .collect_view();
    view! { <ul class="graph-links">{rows}</ul> }.into_any()
}
