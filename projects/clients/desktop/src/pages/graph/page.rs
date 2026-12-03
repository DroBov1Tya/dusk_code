//! The page's frame: what the graph was built from and the buttons that have the agent
//! write it, the file list with its search, and over the middle the walk's breadcrumb
//! with the switch between the honeycomb and the trees.

use dusk_protocol::project::{
    GraphMark,
    graph::shown::{self, glyph},
};
use gpui_kit::{
    component::{
        ActiveTheme, Disableable, IconName,
        button::{Button, ButtonVariants},
        input::Input,
    },
    *,
};

use super::{calls, comb, details};
use crate::{
    ui::{
        self, Type, controls,
        controls::{Fit, Height},
        widgets,
    },
    workspace::Workspace,
};

/// The widths of the columns beside the middle.
const FILES: f32 = 228.;
const DETAILS: f32 = 272.;

pub fn render(ws: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) -> Div {
    let border = cx.theme().border;
    let page = div().size_full().flex().flex_col().child(header(ws, cx));
    if ws.selected_project().is_none() {
        return page.child(ui::empty(
            IconName::Map,
            "Pick a project: its graph shows here.",
            None,
            cx,
        ));
    }
    let Some(overview) = &ws.graph.overview else {
        return page.child(ui::loading("Reading the graph...", cx));
    };
    if overview.described == 0 {
        return page.child(empty(cx));
    }
    page.child(
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_row()
            .child(
                div()
                    .w(px(FILES))
                    .flex_none()
                    .h_full()
                    .flex()
                    .flex_col()
                    .border_r_1()
                    .border_color(border)
                    .child(
                        div()
                            .p_2()
                            .child(Input::new(&ws.graph.search).fit(Height::Compact)),
                    )
                    .child(files(ws, cx)),
            )
            .child(middle(ws, window, cx))
            .child(
                div()
                    .id("graph-details")
                    .w(px(DETAILS))
                    .flex_none()
                    .h_full()
                    .overflow_y_scroll()
                    .border_l_1()
                    .border_color(border)
                    .child(details::render(ws, cx)),
            ),
    )
}

/// Nothing is described yet: what the graph is, and the one thing to do about it.
fn empty(cx: &mut Context<Workspace>) -> Div {
    let describe = ui::action("graph-describe-empty", "Describe project")
        .on_click(cx.listener(|ws, _, window, cx| ws.graph_describe("", window, cx)));
    div()
        .flex_1()
        .flex()
        .items_center()
        .justify_center()
        .child(ui::empty(
            IconName::Map,
            "No file is described yet. The agent writes the graph when you ask: it reads the \
         project file by file and records what each file is for, its functions and types, \
         and who calls whom. Nothing is indexed on its own.",
            Some(describe),
            cx,
        ))
}

/// Back, the page's name, the project, what the graph was built from, and the buttons.
fn header(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    let theme = cx.theme();
    let (muted, border, warning) = (theme.muted_foreground, theme.border, theme.warning);
    let name = ws
        .selected_project()
        .map(|project| project.name.clone())
        .unwrap_or_default();
    let overview = ws.graph.overview.as_ref();
    let stale = overview.map_or(0, |overview| overview.stale);
    let described = overview.is_some_and(|overview| overview.described > 0);
    let built = overview.map(|overview| {
        let day = overview
            .commit
            .as_ref()
            .filter(|commit| commit.time_ms > 0)
            .and_then(|commit| chrono::DateTime::from_timestamp_millis(commit.time_ms))
            .map(|time| format!(" ({})", time.format("%Y-%m-%d")))
            .unwrap_or_default();
        // "built from 1a2b3c4d (2026-11-30) · 9/12 files · 1 stale"
        let line = overview.headline();
        match line.split_once(" \u{00B7} ") {
            Some((from, counts)) => format!("{from}{day} \u{00B7} {counts}"),
            None => line,
        }
    });
    div()
        .flex_none()
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .px_4()
        .py_2p5()
        .border_b_1()
        .border_color(border)
        .child(
            Button::new("graph-back")
                .fit_square(Height::Compact)
                .ghost()
                .icon(IconName::ArrowLeft)
                .on_click(cx.listener(|ws, _, _, cx| ws.close_graph(cx))),
        )
        .child(div().flex_none().title().child("Project graph"))
        .child(div().flex_none().small().text_color(muted).child(name))
        .children(built.map(|line| {
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .meta()
                .text_color(if stale > 0 { warning } else { muted })
                .child(line)
        }))
        .children(overview.is_none().then(|| div().flex_1()))
        .child(
            Button::new("graph-reload")
                .fit_square(Height::Compact)
                .ghost()
                .icon(IconName::RefreshCw)
                .on_click(cx.listener(|ws, _, _, cx| ws.graph_reload(cx))),
        )
        .children((stale > 0).then(|| {
            Button::new("graph-update")
                .fit(Height::Compact)
                .outline()
                .label("Update stale")
                .on_click(cx.listener(|ws, _, window, cx| ws.graph_describe("update", window, cx)))
        }))
        .children(described.then(|| {
            Button::new("graph-describe")
                .fit(Height::Compact)
                .outline()
                .label("Describe project")
                .on_click(cx.listener(|ws, _, window, cx| ws.graph_describe("", window, cx)))
        }))
}

/// A file's mark: filled when described, in the warning colour when stale, hollow when
/// nothing is recorded.
fn mark(mark: GraphMark, cx: &App) -> Div {
    let theme = cx.theme();
    let (glyph, color) = match mark {
        GraphMark::Described => ("\u{25CF}", theme.foreground.opacity(0.55)),
        GraphMark::Stale => ("\u{25CF}", theme.warning),
        GraphMark::Missing => ("\u{25CB}", theme.muted_foreground.opacity(0.6)),
    };
    div()
        .flex_none()
        .w(px(14.))
        .meta()
        .text_color(color)
        .child(glyph)
}

/// The file list: folders that fold, or what the search found.
fn files(ws: &Workspace, cx: &mut Context<Workspace>) -> Stateful<Div> {
    let muted = cx.theme().muted_foreground;
    let list = div()
        .id("graph-files")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .pb_4();
    let Some(overview) = &ws.graph.overview else {
        return list;
    };
    let focused = ws.graph.file.as_ref().map(|file| file.path.as_str());
    let query = ws.graph.search.read(cx).value().trim().to_lowercase();
    let mut column = div().flex().flex_col();
    let file_row = |path: &str,
                    name: String,
                    depth: usize,
                    of: GraphMark,
                    nodes: u32,
                    cx: &mut Context<Workspace>| {
        let target = path.to_owned();
        widgets::row(
            SharedString::from(format!("graph-file-{path}")),
            focused == Some(path),
            cx,
        )
        .h(px(28.))
        .pl(px(8. + depth as f32 * 12.))
        .small()
        .child(mark(of, cx))
        .child(div().flex_1().min_w_0().truncate().child(name))
        .children((nodes > 0).then(|| div().meta().text_color(muted).child(nodes.to_string())))
        .on_click(cx.listener(move |ws, _, _, cx| ws.graph_focus(target.clone(), None, cx)))
    };
    if !query.is_empty() {
        let found: Vec<_> = overview
            .files
            .iter()
            .filter(|file| file.path.to_lowercase().contains(&query))
            .take(60)
            .collect();
        for file in &found {
            let row = file_row(&file.path, file.path.clone(), 0, file.mark, file.nodes, cx);
            column = column.child(row);
        }
        let hits = match ws.graph.hits.0.to_lowercase() == query {
            true => ws.graph.hits.1.as_slice(),
            false => &[],
        };
        for (index, hit) in hits.iter().filter(|hit| hit.node.is_some()).enumerate() {
            let (path, node) = (hit.path.clone(), hit.node.clone());
            column = column.child(
                widgets::row(("graph-hit", index), false, cx)
                    .h(px(28.))
                    .small()
                    .child(
                        div()
                            .flex_none()
                            .w(px(22.))
                            .meta()
                            .text_color(muted)
                            .child(glyph(&hit.kind)),
                    )
                    .child(
                        div()
                            .flex_none()
                            .child(hit.node.clone().unwrap_or_default()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .meta()
                            .text_color(muted)
                            .child(hit.path.clone()),
                    )
                    .on_click(cx.listener(move |ws, _, _, cx| {
                        ws.graph_focus(path.clone(), node.clone(), cx)
                    })),
            );
        }
        if found.is_empty() && hits.is_empty() {
            column = column.child(div().p_3().child(widgets::muted("Nothing matches.", cx)));
        }
        return list.child(column);
    }
    let rows = shown::file_tree(&overview.files);
    for row in shown::visible(&rows, &ws.graph.closed) {
        let Some(of) = row.mark else {
            let folded = ws.graph.closed.contains(&row.path);
            let path = row.path.clone();
            column = column.child(
                widgets::row(
                    SharedString::from(format!("graph-folder-{}", row.path)),
                    false,
                    cx,
                )
                .h(px(28.))
                .pl(px(8. + row.depth as f32 * 12.))
                .small()
                .text_color(muted)
                .child(widgets::icon(
                    if folded {
                        IconName::ChevronRight
                    } else {
                        IconName::ChevronDown
                    },
                    muted,
                ))
                .child(div().flex_1().min_w_0().truncate().child(row.name.clone()))
                .on_click(cx.listener(move |ws, _, _, cx| {
                    if !ws.graph.closed.remove(&path) {
                        ws.graph.closed.insert(path.clone());
                    }
                    cx.notify();
                })),
            );
            continue;
        };
        column = column.child(file_row(
            &row.path,
            row.name.clone(),
            row.depth,
            of,
            row.nodes,
            cx,
        ));
    }
    list.child(column)
}

/// The middle: where the walk stands, then the honeycomb or the trees.
fn middle(ws: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) -> Div {
    let muted = cx.theme().muted_foreground;
    let column = div().flex_1().min_w_0().h_full().flex().flex_col();
    let Some(file) = &ws.graph.file else {
        return column.child(
            div().flex_1().flex().items_center().justify_center().child(
                div()
                    .max_w(px(380.))
                    .text_center()
                    .small()
                    .text_color(muted)
                    .child(
                        "Pick a file on the left. Its functions and types show as cells, and the \
                 files it reaches stand around it.",
                    ),
            ),
        );
    };
    let page = &ws.graph;
    let step =
        |id: &'static str, icon: IconName, back: bool, on: bool, cx: &mut Context<Workspace>| {
            Button::new(id)
                .fit_square(Height::Compact)
                .ghost()
                .icon(icon)
                .disabled(!on)
                .on_click(cx.listener(move |ws, _, _, cx| ws.graph_step(back, cx)))
        };
    let mut crumb = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_row()
        .items_center()
        .gap_1()
        .small()
        .overflow_hidden();
    let parts: Vec<&str> = file.path.split('/').collect();
    for (index, part) in parts.iter().enumerate() {
        let last = index + 1 == parts.len();
        let mut word = div().flex_none().child((*part).to_owned());
        if !last {
            word = word.text_color(muted);
        } else if page.node.is_some() {
            // The file's own name selects the file again.
            word = word.cursor_pointer();
        } else {
            word = word.font_weight(FontWeight::MEDIUM);
        }
        crumb = crumb.child(word);
        if !last {
            crumb = crumb.child(div().flex_none().text_color(muted.opacity(0.6)).child("/"));
        }
    }
    if let Some(node) = &page.node {
        crumb = crumb
            .child(div().flex_none().text_color(muted).child("\u{203A}"))
            .child(
                div()
                    .flex_none()
                    .font_weight(FontWeight::MEDIUM)
                    .child(node.clone()),
            );
    }
    let trees = page.trees;
    let bar = div()
        .flex_none()
        .flex()
        .flex_row()
        .items_center()
        .gap_1()
        .px_3()
        .py_2()
        .child(step(
            "graph-step-back",
            IconName::ChevronLeft,
            true,
            page.at > 0,
            cx,
        ))
        .child(step(
            "graph-step-forward",
            IconName::ChevronRight,
            false,
            page.at + 1 < page.history.len(),
            cx,
        ))
        .child(
            div()
                .id("graph-crumb")
                .flex_1()
                .min_w_0()
                .child(crumb)
                .on_click(cx.listener(|ws, _, _, cx| ws.graph_pick(None, cx))),
        )
        .child(
            controls::text_choice("graph-view-comb", "Honeycomb", !trees, cx).on_click(
                cx.listener(|ws, _, _, cx| {
                    ws.graph.trees = false;
                    cx.notify();
                }),
            ),
        )
        .child(controls::pipe(cx))
        .child(
            controls::text_choice("graph-view-tree", "Tree", trees, cx).on_click(cx.listener(
                |ws, _, _, cx| {
                    ws.graph.trees = true;
                    ws.graph_trees(cx);
                    cx.notify();
                },
            )),
        );
    let body = match trees {
        true => calls::render(ws, cx).into_any_element(),
        false => comb::render(ws, window, cx).into_any_element(),
    };
    column.child(bar).child(body)
}

/// The row that opens the page from the right column's Files module.
pub fn module_row(ws: &Workspace, cx: &mut Context<Workspace>) -> Stateful<Div> {
    let muted = cx.theme().muted_foreground;
    let line = ws
        .graph
        .overview
        .as_ref()
        .filter(|_| ws.graph.project == ws.project)
        .map(|overview| format!("{}/{} described", overview.described, overview.files.len()));
    widgets::row("files-graph", false, cx)
        .child(widgets::icon(IconName::Map, muted))
        .child(div().flex_1().min_w_0().truncate().child("Project graph"))
        .children(line.map(|line| div().meta().text_color(muted).child(line)))
        .child(widgets::icon(IconName::ChevronRight, muted))
        .on_click(cx.listener(|ws, _, _, cx| ws.open_graph(cx)))
}
