//! The selected node (or the focused file) as two trees: what it calls, level by level,
//! and what uses it, the impact of changing it.

use super::{Graph, calls};
use crate::ui::run;
use dusk_protocol::project::{GraphTree, graph::MAX_TREE_DEPTH};
use leptos::prelude::*;

/// Levels asked for at first; "One more level" asks for one more each time.
const FIRST_DEPTH: u8 = 2;

#[component]
pub fn Trees(graph: Graph) -> impl IntoView {
    view! {
        <div class="graph-trees">
            {move || {
                let path = graph.focus.get()?;
                let node = graph.selected.get();
                Some(view! {
                    <Branches graph path=path.clone() node=node.clone() callers=false title="Calls" />
                    <Branches graph path node callers=true title="Used by" />
                })
            }}
        </div>
    }
}

#[component]
fn Branches(
    graph: Graph,
    path: String,
    node: Option<String>,
    callers: bool,
    title: &'static str,
) -> impl IntoView {
    let depth = RwSignal::new(FIRST_DEPTH);
    let tree = RwSignal::new(None::<GraphTree>);
    Effect::new(move |_| {
        let asked = depth.get();
        let (path, node) = (path.clone(), node.clone());
        run(
            calls::tree(graph.id(), path, node, callers, asked),
            move |answer| {
                // A slower answer for a level asked before does not replace a newer one, and
                // none lands once the trees are gone.
                if depth.try_get_untracked() == Some(asked) {
                    tree.set(Some(answer));
                }
            },
        );
    });
    let rows = move || {
        tree.with(|tree| {
            let tree = tree.as_ref()?;
            if tree.rows.len() <= 1 {
                let none = match callers {
                    true => "Nothing recorded uses it.",
                    false => "It calls nothing recorded.",
                };
                return Some(view! { <p class="muted">{none}</p> }.into_any());
            }
            let rows = tree
                .rows
                .iter()
                .skip(1)
                .map(|row| {
                    let name = match (&row.path, &row.node) {
                        (Some(path), Some(node)) => format!("{path} › {node}"),
                        (Some(path), None) => path.clone(),
                        (None, Some(node)) => format!("{node} (not in the graph)"),
                        (None, None) => "(unnamed)".into(),
                    };
                    let indent = format!("padding-left: {}px", 8 + 16 * u32::from(row.depth.saturating_sub(1)));
                    let target = row.path.clone().map(|path| (path, row.node.clone()));
                    let seen = row.seen;
                    view! {
                        <li style=indent>
                            <span class="edge-kind">{row.kind.clone()}</span>
                            {match target {
                                Some((path, node)) => view! {
                                    <button class="link" on:click=move |_| graph.go(path.clone(), node.clone())>{name}</button>
                                }.into_any(),
                                None => view! { <span class="muted">{name}</span> }.into_any(),
                            }}
                            {seen.then_some(view! { <span class="muted">" (seen above)"</span> })}
                        </li>
                    }
                })
                .collect_view();
            Some(view! { <ul class="branch-rows">{rows}</ul> }.into_any())
        })
    };
    let more = move || {
        tree.with(|tree| tree.as_ref().is_some_and(|tree| tree.more))
            && depth.get() < MAX_TREE_DEPTH
    };
    view! {
        <section class="branches">
            <h3>{title}</h3>
            {move || match tree.with(Option::is_some) {
                false => view! { <p class="muted">"Reading…"</p> }.into_any(),
                true => rows().into_any(),
            }}
            <Show when=more>
                <button class="under" on:click=move |_| depth.update(|depth| *depth += 1)>"One more level"</button>
            </Show>
        </section>
    }
}
