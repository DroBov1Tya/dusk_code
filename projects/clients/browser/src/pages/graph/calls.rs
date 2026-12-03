//! The graph's requests as the page makes them. A debug build opened with `?fake=graph`
//! answers them from a made-up graph instead of the core.

use crate::api::{self, Res};
use dusk_protocol::project::{GraphFile, GraphFix, GraphHit, GraphOverview, GraphTree};

#[cfg(debug_assertions)]
use crate::dev::graph as fake;

pub async fn overview(id: String) -> Res<GraphOverview> {
    #[cfg(debug_assertions)]
    if let Some(answer) = fake::overview() {
        return Ok(answer);
    }
    api::graph(&id).await
}

pub async fn file(id: String, path: String) -> Res<Option<GraphFile>> {
    #[cfg(debug_assertions)]
    if let Some(answer) = fake::file(&path) {
        return Ok(answer);
    }
    api::graph_file(&id, path).await
}

pub async fn tree(
    id: String,
    path: String,
    node: Option<String>,
    callers: bool,
    depth: u8,
) -> Res<GraphTree> {
    #[cfg(debug_assertions)]
    if let Some(answer) = fake::tree(&path, node.as_deref(), callers, depth) {
        return Ok(answer);
    }
    api::graph_tree(&id, path, node, callers, depth).await
}

pub async fn find(id: String, text: String) -> Res<Vec<GraphHit>> {
    #[cfg(debug_assertions)]
    if let Some(answer) = fake::find(&text) {
        return Ok(answer);
    }
    api::graph_find(&id, text).await
}

pub async fn fix(id: String, path: String, fix: GraphFix) -> Res<Option<GraphFile>> {
    #[cfg(debug_assertions)]
    if let Some(answer) = fake::fix(&path, &fix) {
        return Ok(answer);
    }
    api::graph_fix(&id, path, fix).await
}
