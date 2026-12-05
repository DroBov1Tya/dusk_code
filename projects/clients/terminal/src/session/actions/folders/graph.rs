//! The project graph with the core: this folder's project and its graph, one file, who
//! uses a node, and the nodes a search finds. Each answer lands in the level that waits
//! for it; a failure walks back to where the user was and says why.

use anyhow::{Result, bail};
use dusk_core::client::Client;

use super::projects::here;
use crate::app::{
    App, FileFocus, GraphAction, GraphLevel, GraphView, Panel, UsersFocus, graph::USERS_DEPTH,
};

/// `/graph show`: the panel, open on this folder's project.
pub async fn open(client: &Client, app: &mut App) {
    app.panel = Some(Panel::Graph(Box::default()));
    apply(client, app, GraphAction::Open).await;
}

pub async fn apply(client: &Client, app: &mut App, action: GraphAction) {
    let projects = client.projects();
    let walked = matches!(action, GraphAction::File { .. } | GraphAction::Users { .. });
    let result: Result<()> = async {
        if let GraphAction::Open = action {
            let Some(project) = here(client).await? else {
                bail!("this folder is not a saved project; /projects adds it");
            };
            let overview = projects.graph(&project.id).await?;
            if let Some(view) = graph_view(app) {
                view.project = Some((project.id, project.name));
                view.overview = Some(overview);
            }
            return Ok(());
        }
        let Some(id) = graph_view(app).and_then(|view| view.project_id().map(str::to_owned)) else {
            bail!("this folder is not a saved project; /projects adds it");
        };
        match action {
            GraphAction::Open => {}
            GraphAction::File { path, node } => {
                let Some(file) = projects.graph_file(&id, &path).await? else {
                    bail!("{path} is not in the graph");
                };
                let focus = FileFocus::new(file, node.as_deref());
                if let Some(view) = graph_view(app) {
                    view.arrive(GraphLevel::File(focus));
                }
            }
            GraphAction::Users { path, node } => {
                let tree = projects
                    .graph_tree(&id, &path, node.as_deref(), true, USERS_DEPTH)
                    .await?;
                let focus = UsersFocus {
                    path,
                    node,
                    tree,
                    selected: 0,
                };
                if let Some(view) = graph_view(app) {
                    view.arrive(GraphLevel::Users(focus));
                }
            }
            GraphAction::Find(text) => {
                let found = projects.graph_find(&id, &text).await?;
                // A later key changed the search: its own answer is on the way.
                if let Some(view) = graph_view(app)
                    && view.filter.as_deref().map(str::trim) == Some(text.as_str())
                {
                    view.found = found;
                }
            }
        }
        Ok(())
    }
    .await;
    if let Err(error) = result {
        let text = format!("{error:#}");
        match graph_view(app) {
            Some(view) => {
                if walked && matches!(view.level, GraphLevel::Loading(_)) {
                    view.back();
                }
                view.note = Some(Err(text));
            }
            None => app.error(text),
        }
    }
}

fn graph_view(app: &mut App) -> Option<&mut GraphView> {
    match &mut app.panel {
        Some(Panel::Graph(view)) => Some(view),
        _ => None,
    }
}
