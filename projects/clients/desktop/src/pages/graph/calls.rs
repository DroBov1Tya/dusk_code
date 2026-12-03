//! The focus as two trees: what the selected node calls, level by level downward, and
//! everything that uses it, upward. The second is the impact view: what to check when
//! the node changes. A row seen higher up is shown and not opened again, so a cycle
//! ends; a click on a row walks to it.

use dusk_protocol::project::{GraphTree, graph::MAX_TREE_DEPTH};
use gpui_kit::{component::ActiveTheme, *};

use crate::{
    ui::{Type, widgets},
    workspace::Workspace,
};

pub fn render(ws: &Workspace, cx: &mut Context<Workspace>) -> Stateful<Div> {
    let page = &ws.graph;
    let muted = cx.theme().muted_foreground;
    let own = page
        .file
        .as_ref()
        .map(|file| file.path.clone())
        .unwrap_or_default();
    let subject = page
        .node
        .clone()
        .unwrap_or_else(|| own.rsplit('/').next().unwrap_or_default().to_owned());
    let mut column = div().flex().flex_col().gap_5().px_4().pt_1().pb_6();
    column = column.child(tree(
        "graph-users",
        "Used by",
        format!("what to check when {subject} changes"),
        "Nothing recorded uses it.",
        page.users.as_ref(),
        &own,
        cx,
    ));
    column = column.child(tree(
        "graph-calls",
        "Calls",
        format!("what {subject} reaches, level by level"),
        "It calls nothing: a leaf.",
        page.calls.as_ref(),
        &own,
        cx,
    ));
    let cut = [&page.calls, &page.users]
        .iter()
        .any(|tree| tree.as_ref().is_some_and(|tree| tree.more));
    if cut && page.depth < MAX_TREE_DEPTH {
        column = column.child(
            div()
                .id("graph-deeper")
                .small()
                .text_color(muted)
                .cursor_pointer()
                .hover(|link| link.text_color(cx.theme().foreground))
                .child(format!("Show one more level ({} shown)", page.depth))
                .on_click(cx.listener(|ws, _, _, cx| {
                    ws.graph.depth = (ws.graph.depth + 1).min(MAX_TREE_DEPTH);
                    ws.graph_trees(cx);
                })),
        );
    }
    div()
        .id("graph-trees")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .child(column)
}

/// One tree under its name: a row a node, indented by how far it is from the selection.
fn tree(
    id: &'static str,
    name: &'static str,
    caption: String,
    none: &'static str,
    tree: Option<&GraphTree>,
    own: &str,
    cx: &mut Context<Workspace>,
) -> Div {
    let theme = cx.theme();
    let (muted, foreground) = (theme.muted_foreground, theme.foreground);
    let mut section = div().flex().flex_col().child(
        div()
            .flex()
            .flex_row()
            .items_baseline()
            .gap_2()
            .pb_1()
            .child(div().small().font_weight(FontWeight::MEDIUM).child(name))
            .child(div().meta().text_color(muted).truncate().child(caption)),
    );
    let Some(tree) = tree else {
        return section.child(widgets::muted("Reading...", cx));
    };
    if tree.rows.len() <= 1 {
        return section.child(widgets::muted(none, cx));
    }
    for (index, row) in tree.rows.iter().enumerate().skip(1) {
        let label = match (&row.path, &row.node) {
            (Some(path), Some(node)) if path == own => node.clone(),
            (Some(path), Some(node)) => format!("{path}#{node}"),
            (Some(path), None) => path.clone(),
            (None, node) => format!("{} (not in the graph)", node.clone().unwrap_or_default()),
        };
        let mut line = widgets::row((id, index), false, cx)
            .h(px(26.))
            .pl(px(8. + f32::from(row.depth.saturating_sub(1)) * 18.))
            .small()
            .child(
                div()
                    .flex_none()
                    .w(px(74.))
                    .meta()
                    .text_color(muted)
                    .child(row.kind.clone()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(if row.seen { muted } else { foreground })
                    .child(label),
            )
            .children(
                row.seen
                    .then(|| div().meta().text_color(muted).child("seen above")),
            );
        if let Some(path) = row.path.clone() {
            let node = row.node.clone();
            line = line.on_click(
                cx.listener(move |ws, _, _, cx| ws.graph_focus(path.clone(), node.clone(), cx)),
            );
        }
        section = section.child(line);
    }
    section
}
