//! Customize: agents, skills, connectors (the MCP servers), plugins, tools and voice.

use super::editor::Editor;
use crate::{
    api,
    ui::{Icon, IconName, Switch, run},
};
use dusk_protocol::{catalog::AgentNode, client::Switch as Flag, config::Settings};
use leptos::prelude::*;

#[component]
pub fn Agents(
    panel: RwSignal<Option<Settings>>,
    reload: impl Fn() + Clone + Send + Sync + 'static,
) -> impl IntoView {
    let open = RwSignal::new(None::<String>);
    let text = RwSignal::new(String::new());
    let edit = move |name: String| {
        let shown = name.clone();
        run(async move { api::agent(&name).await }, move |node| {
            text.set(node.text);
            open.set(Some(shown));
        });
    };
    view! {
        {move || panel.get().map(|p| {
            let (reload, edit) = (reload.clone(), edit);
            view! {
                {p.agents.problems.clone().into_iter().map(|problem| view! {
                    <p class="bad">{format!("{}: {}", problem.node, problem.reason)}</p>
                }).collect_view()}
                <ul class="agent-tree">{node_view(p.agents.root.clone(), 0, reload, edit)}</ul>
            }
        })}
        {move || open.get().map(|name| {
            let title = format!("Agent {name}");
            let saved = name.clone();
            view! {
                <Editor title text
                    save=move |t| { let saved = saved.clone(); run(async move { api::save_agent(&saved, t).await }, |_| ()); }
                    close=move || open.set(None) />
            }
        })}
    }
}

/// An agent and the agents it may ask, indented under it. A group under the top one
/// starts folded, so the tree reads as its first level until a group is opened.
pub fn node_view(
    node: AgentNode,
    depth: usize,
    reload: impl Fn() + Clone + Send + Sync + 'static,
    edit: impl Fn(String) + Copy + 'static,
) -> impl IntoView {
    let name = node.name.clone();
    let (toggle, edit_name) = (name.clone(), name.clone());
    let about = node.about();
    let count = node.children.len();
    let children: Vec<_> = node
        .children
        .into_iter()
        .map(|c| node_view(c, depth + 1, reload.clone(), edit).into_any())
        .collect();
    let reload_toggle = reload.clone();
    let open = RwSignal::new(depth == 0);
    let fold = (count > 0).then(|| {
        let label = format!("Agents {name} may ask");
        view! {
            <button class="icon fold" aria-label=label aria-expanded=move || open.get().to_string()
                title=move || if open.get() { "Collapse" } else { "Expand" }
                data-ui="customize.fold_agent" on:click=move |_| open.update(|open| *open = !*open)>
                <Icon name=IconName::ChevronDown />
            </button>
        }
    });
    view! {
        <li>
            <div class="node">
                {fold.map(IntoAny::into_any).unwrap_or_else(|| view! { <span class="fold-space"></span> }.into_any())}
                <Switch on=node.enabled label=name.clone()
                    change=move |on| {
                        let (toggle, reload) = (toggle.clone(), reload_toggle.clone());
                        run(api::switch(Flag::Agent(toggle), on), move |()| reload());
                    } />
                <span class="muted">{about}</span>
                {(count > 0).then(|| view! {
                    <Show when=move || !open.get()>
                        <span class="node-count num">{format!("{count} more")}</span>
                    </Show>
                })}
                <button class="ghost" data-ui="customize.edit_agent" on:click=move |_| edit(edit_name.clone())>"Edit"</button>
            </div>
            {(!children.is_empty()).then(|| view! { <ul hidden=move || !open.get()>{children}</ul> })}
        </li>
    }
}
