//! The left column: the project's files as a tree with a mark each, and a search over
//! file paths (here) and node names (the core's `GraphFind`).

use super::{
    Graph, calls,
    data::{self, Row},
};
use crate::ui::run;
use dusk_protocol::project::{GraphHit, GraphMark};
use leptos::prelude::*;
use std::collections::BTreeSet;

fn mark(mark: GraphMark) -> (&'static str, &'static str) {
    match mark {
        GraphMark::Described => ("mark described", "Described"),
        GraphMark::Stale => ("mark stale", "Stale: changed since it was described"),
        GraphMark::Missing => ("mark missing", "Not described"),
    }
}

#[component]
pub fn Files(graph: Graph) -> impl IntoView {
    let rows = Memo::new(move |_| {
        graph.overview.with(|o| {
            o.as_ref()
                .map(|o| data::file_tree(&o.files))
                .unwrap_or_default()
        })
    });
    let closed = RwSignal::new(BTreeSet::<String>::new());
    let query = RwSignal::new(String::new());
    let hits = RwSignal::new(Vec::<GraphHit>::new());
    // Counts the searches, so the answer to an older one is dropped.
    let searched = StoredValue::new(0u64);
    let search = move |text: String| {
        query.set(text.clone());
        searched.update_value(|n| *n += 1);
        let asked = searched.get_value();
        if text.trim().chars().count() < 2 {
            hits.set(Vec::new());
            return;
        }
        run(
            calls::find(graph.id(), text.trim().to_owned()),
            move |found| {
                if searched.try_get_value() == Some(asked) {
                    hits.set(found);
                }
            },
        );
    };
    let list = move || {
        let closed_now = closed.get();
        rows.with(|rows| {
            data::visible(rows, &closed_now)
                .into_iter()
                .map(|row| row_view(graph, row, closed_now.contains(&row.path), closed))
                .collect_view()
        })
    };
    let found = move || {
        let text = query.get().trim().to_lowercase();
        let files = rows.with(|rows| {
            rows.iter()
                .filter(|row| !row.is_folder() && row.path.to_lowercase().contains(&text))
                .take(50)
                .map(|row| {
                    let (path, active) = (row.path.clone(), row.path.clone());
                    let (class, tip) = mark(row.mark.unwrap_or(GraphMark::Missing));
                    view! {
                        <li>
                            <button class="graph-row" class:active=move || graph.focus.get().as_deref() == Some(active.as_str())
                                on:click={let path = path.clone(); move |_| graph.go(path.clone(), None)}>
                                <i class=class title=tip></i><span class="graph-row-name">{path.clone()}</span>
                            </button>
                        </li>
                    }
                })
                .collect_view()
        });
        let nodes = hits.with(|hits| {
            hits.iter()
                .filter(|hit| hit.node.is_some())
                .take(50)
                .map(|hit| {
                    let (path, node) = (hit.path.clone(), hit.node.clone());
                    let name = node.clone().unwrap_or_default();
                    let glyph = data::glyph(&hit.kind);
                    view! {
                        <li>
                            <button class="graph-row" title=hit.summary.clone()
                                on:click=move |_| graph.go(path.clone(), node.clone())>
                                <span class="graph-glyph">{glyph}</span>
                                <span class="graph-row-name">{name}</span>
                                <span class="muted graph-row-path">{hit.path.clone()}</span>
                            </button>
                        </li>
                    }
                })
                .collect_view()
        });
        view! {
            <ul class="graph-list">{files}</ul>
            <Show when=move || hits.with(|hits| hits.iter().any(|hit| hit.node.is_some()))>
                <p class="graph-list-head muted">"Nodes"</p>
            </Show>
            <ul class="graph-list">{nodes}</ul>
        }
    };
    view! {
        <aside class="graph-files" aria-label="Files">
            <input class="search" type="search" placeholder="Search files and nodes"
                aria-label="Search files and nodes"
                prop:value=move || query.get()
                on:input=move |ev| search(event_target_value(&ev)) />
            <div class="graph-files-scroll">
                {move || match query.with(|q| q.trim().is_empty()) {
                    true => view! { <ul class="graph-list">{list}</ul> }.into_any(),
                    false => found().into_any(),
                }}
            </div>
        </aside>
    }
}

fn row_view(graph: Graph, row: &Row, folded: bool, closed: RwSignal<BTreeSet<String>>) -> AnyView {
    let indent = format!("{}px", 6 + 14 * row.depth);
    let path = row.path.clone();
    match row.mark {
        None => view! {
            <li>
                <button class="graph-row folder" style:padding-left=indent.clone() aria-expanded=(!folded).to_string()
                    on:click=move |_| closed.update(|closed| {
                        if !closed.remove(&path) {
                            closed.insert(path.clone());
                        }
                    })>
                    <span class="fold" class:folded=folded>"▾"</span>
                    <span class="graph-row-name">{row.name.clone()}</span>
                </button>
            </li>
        }
        .into_any(),
        Some(row_mark) => {
            let (class, tip) = mark(row_mark);
            let nodes = (row.nodes > 0).then(|| row.nodes.to_string());
            let active = path.clone();
            view! {
                <li>
                    <button class="graph-row" style:padding-left=indent
                        class:active=move || graph.focus.get().as_deref() == Some(active.as_str())
                        on:click=move |_| graph.go(path.clone(), None)>
                        <i class=class title=tip></i>
                        <span class="graph-row-name">{row.name.clone()}</span>
                        <span class="muted graph-count">{nodes}</span>
                    </button>
                </li>
            }
            .into_any()
        }
    }
}
