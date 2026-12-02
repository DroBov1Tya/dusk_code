//! The focused file as a honeycomb: a cell per node where the shared layout puts it, the
//! files it reaches as small clusters around it, and a line from each cell that calls out
//! to what it reaches. Plain SVG elements built once per file; nothing moves per frame.

use super::{
    Graph,
    data::{self, Focus, glyph, short},
};
use dusk_protocol::project::{
    GraphFile, Reach,
    graph::layout::{Honeycomb, Point, hexagon, honeycomb},
};
use leptos::prelude::*;

/// Middle to corner of a cell of the focused file, and of a satellite's.
const SIZE: f32 = 30.;
const SMALL: f32 = 13.;
/// Room around the picture for the satellites' names.
const MARGIN: f32 = 28.;

/// The corners of a hexagon as SVG `points`.
fn points(center: Point, size: f32) -> String {
    hexagon(center, size)
        .iter()
        .map(|p| format!("{:.1},{:.1}", p.x, p.y))
        .collect::<Vec<_>>()
        .join(" ")
}

fn reach_class(reach: Reach) -> &'static str {
    match reach {
        Reach::Leaf => "cell leaf",
        Reach::Local => "cell local",
        Reach::Out => "cell out",
    }
}

/// What one file is drawn from: its record, the grouping and the places.
#[derive(PartialEq)]
struct Picture {
    file: GraphFile,
    focus: Focus,
    comb: Honeycomb,
}

fn picture(file: &GraphFile) -> Picture {
    let focus = data::focus(file);
    let satellites: Vec<_> = focus.reached.iter().map(data::Reached::satellite).collect();
    let comb = honeycomb(&focus.cells, &satellites, SIZE, SMALL);
    Picture {
        file: file.clone(),
        focus,
        comb,
    }
}

#[component]
pub fn Comb(graph: Graph) -> impl IntoView {
    let drawn = Memo::new(move |_| graph.file.with(|file| file.as_ref().map(picture)));
    view! {
        <div class="comb-wrap">
            {move || drawn.with(|drawn| drawn.as_ref().map(|picture| draw(graph, picture)))}
            <Legend />
            {move || drawn.with(|drawn| drawn.as_ref().and_then(|picture| folded(graph, picture)))}
        </div>
    }
}

fn draw(graph: Graph, picture: &Picture) -> impl IntoView + use<> {
    let Picture { file, focus, comb } = picture;
    let (min, max) = (comb.min, comb.max);
    let (x, y) = (min.x - MARGIN, min.y - MARGIN);
    let (width, height) = (
        max.x - min.x + 2. * MARGIN,
        max.y - min.y + 2. * MARGIN + 8.,
    );
    let view_box = format!("{x:.1} {y:.1} {width:.1} {height:.1}");
    let selected_index = Memo::new({
        let file = file.clone();
        move |_| {
            graph.selected.with(|name| {
                name.as_ref()
                    .and_then(|name| file.nodes.iter().position(|n| n.name == *name))
            })
        }
    });
    let edges = focus
        .edges
        .iter()
        .filter_map(|edge| {
            let from = *comb.cells.get(edge.from)?;
            let to = *comb.satellites.get(edge.satellite)?.cells.get(edge.to)?;
            let index = edge.from;
            Some(view! {
                <line class="edge" class:lit=move || selected_index.get() == Some(index)
                    x1=format!("{:.1}", from.x) y1=format!("{:.1}", from.y)
                    x2=format!("{:.1}", to.x) y2=format!("{:.1}", to.y) />
            })
        })
        .collect_view();
    let cells = file
        .nodes
        .iter()
        .zip(&focus.cells)
        .zip(&comb.cells)
        .enumerate()
        .map(|(index, ((node, cell), place))| {
            let name = node.name.clone();
            let label = format!("{} {}", node.kind, node.name);
            view! {
                <g class=reach_class(cell.reach) class:selected=move || selected_index.get() == Some(index)
                    role="button" tabindex="0" aria-label=label
                    on:click={let name = name.clone(); move |_| graph.selected.set(Some(name.clone()))}
                    on:keydown={let name = name.clone(); move |ev| if ev.key() == "Enter" { graph.selected.set(Some(name.clone())) }}>
                    <title>{format!("{} ({})", node.name, node.kind)}</title>
                    <polygon points=points(*place, SIZE * 0.93) />
                    <text class="glyph-text" x=format!("{:.1}", place.x) y=format!("{:.1}", place.y - 5.)>{glyph(&node.kind)}</text>
                    <text class="name-text" x=format!("{:.1}", place.x) y=format!("{:.1}", place.y + 9.)>{short(&node.name, 7)}</text>
                </g>
            }
        })
        .collect_view();
    let satellites = focus
        .reached
        .iter()
        .zip(&comb.satellites)
        .map(|(reached, cluster)| {
            let path = reached.path.clone();
            let label_path = path.clone();
            let cells = reached
                .nodes
                .iter()
                .zip(&cluster.cells)
                .map(|(node, place)| {
                    let tip = match node {
                        Some(name) => name.clone(),
                        None => "the file as a whole".into(),
                    };
                    let (path, node) = (path.clone(), node.clone());
                    let reachable = path.is_some();
                    view! {
                        <g class="sat-cell" class:whole=node.is_none() class:open=reachable
                            on:click=move |_| if let Some(path) = path.clone() { graph.go(path, node.clone()) }>
                            <title>{tip}</title>
                            <polygon points=points(*place, SMALL * 0.9) />
                        </g>
                    }
                })
                .collect_view();
            let label = short(reached.label(), 22);
            let full = reached.path.clone().unwrap_or_else(|| data::NOT_IN_GRAPH.into());
            let (cx, cy, r) = (cluster.center.x, cluster.center.y, cluster.radius);
            view! {
                <g class="sat">
                    <circle class="sat-ring" cx=format!("{cx:.1}") cy=format!("{cy:.1}") r=format!("{r:.1}") />
                    {cells}
                    <text class="sat-label" class:open=label_path.is_some()
                        x=format!("{cx:.1}") y=format!("{:.1}", cy + r + 13.)
                        on:click=move |_| if let Some(path) = label_path.clone() { graph.go(path, None) }>
                        <title>{full}</title>
                        {label}
                    </text>
                </g>
            }
        })
        .collect_view();
    view! {
        <svg class="comb" viewBox=view_box
            // Grows with the room it has, to half again its own size, so a small file
            // reads and a large one shrinks to fit.
            style=format!("width: min(100%, {:.0}px)", width * 1.5)
            role="img" aria-label=format!("{} as a honeycomb", file.path)>
            <g class="edges">{edges}</g>
            {satellites}
            <g class="cells">{cells}</g>
        </svg>
    }
}

/// The files reached that did not fit in the picture, named under it.
fn folded(graph: Graph, picture: &Picture) -> Option<impl IntoView + use<>> {
    if picture.focus.folded.is_empty() {
        return None;
    }
    let names = picture
        .focus
        .folded
        .iter()
        .map(|reached| {
            let path = reached.path.clone();
            let text = format!("{} ({})", reached.label(), reached.edges);
            match path {
                Some(path) => view! {
                    <button class="link" title=path.clone() on:click=move |_| graph.go(path.clone(), None)>{text}</button>
                }
                .into_any(),
                None => view! { <span>{text}</span> }.into_any(),
            }
        })
        .collect_view();
    Some(view! { <p class="comb-more muted">"Also reaches: "{names}</p> })
}

#[component]
fn Legend() -> impl IntoView {
    view! {
        <div class="comb-legend muted">
            <span><i class="key leaf"></i>"Calls nothing"</span>
            <span><i class="key local"></i>"Calls inside the file"</span>
            <span><i class="key out"></i>"Reaches other files"</span>
        </div>
    }
}
