//! The focused file as a honeycomb: a hexagonal cell a node, and the files it reaches
//! as smaller clusters around it, each showing only the nodes touched there. The places
//! are the protocol's (`graph::layout`); here they are painted on one canvas, with a
//! box over each cell for its words, the pointer and the click.
//!
//! What a cell says at a glance: a leaf is a quiet filled cell, a node that calls only
//! inside the file has a firmer outline, and a node that reaches another file is drawn
//! in the accent with a line to what it reaches. Kinds differ by their glyph and by how
//! strong the fill is, never by a colour of their own.

use dusk_protocol::project::{
    GraphFile, Reach,
    graph::{
        layout::{self, Point as Place},
        shown::{self, Focus, glyph, short},
    },
};
use gpui_kit::{
    component::{ActiveTheme, tooltip::Tooltip},
    *,
};

use super::Hover;
use crate::{
    ui::{Type, motion},
    workspace::Workspace,
};

/// Room around the picture, and under a cluster for its file's name.
const MARGIN: f32 = 26.;
const LABEL: f32 = 22.;
/// A reached file's cell beside a cell of the focus, and the smallest a cell gets.
const SMALL: f32 = 0.72;
const SMALLEST: f32 = 30.;

/// A hexagon to paint.
struct Hex {
    at: Place,
    size: f32,
    fill: Hsla,
    stroke: Hsla,
    width: f32,
    dashed: bool,
}

struct Line {
    from: Place,
    to: Place,
    color: Hsla,
    width: f32,
}

/// The size of a cell for a file of `count` nodes: large while few, so names fit.
fn cell_size(count: usize) -> f32 {
    match count {
        0..=7 => 46.,
        8..=19 => 42.,
        20..=37 => 38.,
        38..=91 => 32.,
        _ => 26.,
    }
}

/// How strong a kind's fill is: what is called, what holds data, the rest.
fn weight(kind: &str) -> f32 {
    match kind {
        "function" | "method" | "test" => 0.04,
        "type" | "trait" | "impl" | "enum" => 0.1,
        _ => 0.,
    }
}

pub fn render(ws: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) -> Div {
    let Some(file) = ws.graph.file.clone() else {
        return div();
    };
    let theme = cx.theme();
    let (muted, foreground, accent, surface, border, warning) = (
        theme.muted_foreground,
        theme.foreground,
        theme.primary,
        theme.background,
        theme.border,
        theme.warning,
    );
    let mut column = div().flex_1().min_h_0().flex().flex_col();
    if !file.summary.is_empty() {
        column = column.child(
            div()
                .px_4()
                .pb_1()
                .small()
                .text_color(foreground.opacity(0.85))
                .line_clamp(2)
                .child(file.summary.clone()),
        );
    }
    if file.nodes.is_empty() {
        return column.child(
            div().flex_1().flex().items_center().justify_center().child(
                div()
                    .small()
                    .text_color(muted)
                    .child(match file.summary.is_empty() {
                        true => "Nothing is recorded about this file yet.",
                        false => "No nodes are recorded in this file.",
                    }),
            ),
        );
    }
    let focus = shown::focus(&file);
    let satellites: Vec<_> = focus
        .reached
        .iter()
        .map(shown::Reached::satellite)
        .collect();
    // The picture is fitted to the room the last frame measured: cells shrink until the
    // whole stands in sight, down to the smallest a name still reads in.
    let room = match ws.graph.room.get() {
        (width, height) if width > 1. && height > 1. => (width, height),
        _ => {
            let window = window.viewport_size();
            (
                f32::from(window.width) - 1000.,
                f32::from(window.height) - 240.,
            )
        }
    };
    let mut size = cell_size(file.nodes.len());
    let mut comb = layout::honeycomb(&focus.cells, &satellites, size, size * SMALL);
    for _ in 0..2 {
        let width = comb.max.x - comb.min.x + MARGIN * 2.;
        let height = comb.max.y - comb.min.y + MARGIN * 2. + LABEL;
        let fit = (room.0 / width).min(room.1 / height);
        if fit >= 1. || size <= SMALLEST {
            break;
        }
        size = (size * fit).floor().max(SMALLEST);
        comb = layout::honeycomb(&focus.cells, &satellites, size, size * SMALL);
    }
    let small = size * SMALL;
    let shift = |place: Place| Place {
        x: place.x - comb.min.x + MARGIN,
        y: place.y - comb.min.y + MARGIN,
    };
    let width = comb.max.x - comb.min.x + MARGIN * 2.;
    let height = comb.max.y - comb.min.y + MARGIN * 2. + LABEL;
    let picked = ws
        .graph
        .node
        .as_ref()
        .and_then(|name| file.nodes.iter().position(|node| node.name == *name));
    let hover = ws.graph.hover;
    // The cell whose edges are lit: the one under the pointer, else the selected one.
    let lit = match hover {
        Some(Hover::Cell(index)) => Some(index),
        _ => picked,
    };

    let mut lines = Vec::new();
    for edge in &focus.edges {
        let on = lit.is_none_or(|lit| lit == edge.from);
        lines.push(Line {
            from: shift(comb.cells[edge.from]),
            to: shift(comb.satellites[edge.satellite].cells[edge.to]),
            color: match (lit.is_some(), on) {
                (true, true) => accent,
                (true, false) => accent.opacity(0.12),
                _ => accent.opacity(0.5),
            },
            width: if lit.is_some() && on { 1.8 } else { 1.2 },
        });
    }
    // Inside the file, only the lit cell's edges: all of them at once would be a knot.
    let tied = lit.map(|lit| inside(&file, lit)).unwrap_or_default();
    if let Some(lit) = lit {
        for &other in &tied {
            lines.push(Line {
                from: shift(comb.cells[lit]),
                to: shift(comb.cells[other]),
                color: foreground.opacity(0.5),
                width: 1.2,
            });
        }
    }
    let mut hexes = Vec::new();
    let mut boxes: Vec<AnyElement> = Vec::new();
    // Characters of a line in a cell, in the small type.
    let chars = |size: f32| (((size * 3f32.sqrt()) - 10.) / 5.7).floor().max(2.) as usize;
    for (index, node) in file.nodes.iter().enumerate() {
        let at = shift(comb.cells[index]);
        let reach = focus.cells[index].reach;
        let chosen = picked == Some(index);
        let under = hover == Some(Hover::Cell(index));
        let (fill, stroke, line) = match reach {
            // A leaf is whole in itself: filled, with no edge of its own.
            Reach::Leaf => (foreground.opacity(0.1 + weight(&node.kind)), border, 1.),
            Reach::Local => (
                foreground.opacity(weight(&node.kind) / 2.),
                foreground.opacity(0.42),
                1.4,
            ),
            Reach::Out => (accent.opacity(0.14), accent, 1.6),
        };
        hexes.push(Hex {
            at,
            size: size - 2.,
            fill: if chosen { accent.opacity(0.24) } else { fill },
            stroke: match (chosen, under || tied.contains(&index)) {
                (true, _) => accent,
                (false, true) => foreground,
                _ => stroke,
            },
            width: if chosen { 2.6 } else { line },
            dashed: false,
        });
        let name = node.name.clone();
        let tip = match node.summary.is_empty() {
            true => format!("{} {}", node.kind, node.name),
            false => format!("{} {}: {}", node.kind, node.name, node.summary),
        };
        boxes.push(
            cell_box(("graph-cell", index), at, size)
                .child(
                    div()
                        .text_size(rems(0.68))
                        .text_color(muted)
                        .child(glyph(&node.kind)),
                )
                .children(two_lines(&node.name, chars(size)).into_iter().map(|line| {
                    div()
                        .meta()
                        .line_height(rems(0.95))
                        .text_color(if node.stale { warning } else { foreground })
                        .child(line)
                }))
                .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
                .on_hover(cx.listener(move |ws, inside: &bool, _, cx| {
                    ws.graph_hover(Hover::Cell(index), *inside, cx)
                }))
                .on_click(cx.listener(move |ws, _, _, cx| {
                    let again = ws.graph.node.as_deref() == Some(name.as_str());
                    ws.graph_pick((!again).then(|| name.clone()), cx);
                }))
                .into_any_element(),
        );
    }
    for (place, (reached, cluster)) in focus.reached.iter().zip(&comb.satellites).enumerate() {
        for (cell, node) in reached.nodes.iter().enumerate() {
            let at = shift(cluster.cells[cell]);
            let touched = lit.is_some_and(|lit| {
                focus
                    .edges
                    .iter()
                    .any(|edge| edge.from == lit && edge.satellite == place && edge.to == cell)
            });
            let under = hover == Some(Hover::Reached(place, cell));
            hexes.push(Hex {
                at,
                size: small - 1.5,
                fill: foreground.opacity(0.05),
                stroke: match (touched, under) {
                    (true, _) => accent,
                    (false, true) => foreground,
                    _ => foreground.opacity(0.32),
                },
                width: if touched { 1.6 } else { 1. },
                dashed: reached.path.is_none(),
            });
            let name = node.clone().unwrap_or_else(|| "file".to_owned());
            let tip = match (&reached.path, node) {
                (Some(path), Some(node)) => format!("{path}#{node}"),
                (Some(path), None) => path.clone(),
                (None, _) => format!("{name}: not in the graph"),
            };
            let (path, node) = (reached.path.clone(), node.clone());
            let mut cell_box = cell_box(("graph-reached", place * 1000 + cell), at, small)
                .children(two_lines(&name, chars(small)).into_iter().map(|line| {
                    div()
                        .text_size(rems(0.7))
                        .line_height(rems(0.85))
                        .text_color(foreground.opacity(0.8))
                        .child(line)
                }))
                .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
                .on_hover(cx.listener(move |ws, inside: &bool, _, cx| {
                    ws.graph_hover(Hover::Reached(place, cell), *inside, cx)
                }));
            if let Some(path) = path {
                cell_box =
                    cell_box.on_click(cx.listener(move |ws, _, _, cx| {
                        ws.graph_focus(path.clone(), node.clone(), cx)
                    }));
            }
            boxes.push(cell_box.into_any_element());
        }
        // The file's name under its cluster; a click walks there.
        let lowest = cluster
            .cells
            .iter()
            .map(|cell| cell.y)
            .fold(f32::MIN, f32::max);
        let under = shift(Place {
            x: cluster.center.x,
            y: lowest + small,
        });
        let path = reached.path.clone();
        let mut label = div()
            .id(("graph-reached-name", place))
            .absolute()
            .left(px(under.x - 90.))
            .top(px(under.y + 2.))
            .w(px(180.))
            .flex()
            .justify_center()
            .meta()
            .text_color(muted)
            .child(div().truncate().child(reached.label().to_owned()));
        if let Some(path) = path {
            label = label
                .cursor_pointer()
                .hover(move |label| label.text_color(foreground))
                .on_click(cx.listener(move |ws, _, _, cx| ws.graph_focus(path.clone(), None, cx)));
        }
        boxes.push(label.into_any_element());
    }
    let picture = div()
        .relative()
        .flex_none()
        .w(px(width))
        .h(px(height))
        .child(paint(lines, hexes, surface))
        .children(boxes);
    // A new focus fades in over the last; with less motion asked for it just stands.
    let picture = match motion::still(cx) {
        true => picture.into_any_element(),
        false => picture
            .with_animation(
                ("graph-comb", ws.graph.moves),
                motion::once(motion::SWITCH, motion::ease_out),
                |picture, t| picture.opacity(t),
            )
            .into_any_element(),
    };
    column = column.child(
        div()
            .id("graph-comb-scroll")
            .relative()
            .flex_1()
            .min_h_0()
            .overflow_scroll()
            .child(measure(ws.graph.room.clone()))
            .child(
                div()
                    .min_w_full()
                    .min_h_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(picture),
            ),
    );
    column.child(legend(&focus, cx))
}

/// Notes the room the picture has; a room that changed is drawn for once more.
fn measure(room: std::rc::Rc<std::cell::Cell<(f32, f32)>>) -> Div {
    div().absolute().top_0().left_0().size_full().child(
        canvas(
            move |bounds, window, _| {
                let now = (f32::from(bounds.size.width), f32::from(bounds.size.height));
                let before = room.replace(now);
                if (before.0 - now.0).abs() > 1. || (before.1 - now.1).abs() > 1. {
                    window.refresh();
                }
            },
            |_, _, _, _| {},
        )
        .size_full(),
    )
}

/// The cells the lit cell is tied to inside the file: what it calls and who calls it.
fn inside(file: &GraphFile, lit: usize) -> Vec<usize> {
    let Some(node) = file.nodes.get(lit) else {
        return Vec::new();
    };
    let own = Some(file.path.as_str());
    let mut found = Vec::new();
    let links = node.out.iter().chain(&node.used_by);
    for link in links.filter(|link| link.path.as_deref() == own) {
        let other = link
            .node
            .as_ref()
            .and_then(|name| file.nodes.iter().position(|node| node.name == *name));
        if let Some(other) = other.filter(|other| *other != lit && !found.contains(other)) {
            found.push(other);
        }
    }
    found
}

/// A name on at most two lines of `per` characters, broken at `_` or a capital when one
/// is near the break; the rest is cut.
fn two_lines(name: &str, per: usize) -> Vec<String> {
    let letters: Vec<char> = name.chars().collect();
    // One letter over is let run to the cell's edge rather than stand alone below.
    if letters.len() <= per + 1 {
        return vec![name.to_owned()];
    }
    let mut at = per;
    for back in 0..per.min(4) {
        let index = per - back;
        if letters[index - 1] == '_' || letters[index].is_uppercase() || letters[index] == ':' {
            at = index;
            break;
        }
    }
    let first: String = letters[..at].iter().collect();
    let rest: String = letters[at..].iter().collect();
    vec![first, short(&rest, per.saturating_sub(1).max(1))]
}

/// The box over a cell: its words in the middle, the pointer and the click.
fn cell_box(id: impl Into<ElementId>, at: Place, size: f32) -> Stateful<Div> {
    let (width, height) = (size * 3f32.sqrt(), size * 1.5);
    div()
        .id(id)
        .absolute()
        .left(px(at.x - width / 2.))
        .top(px(at.y - height / 2.))
        .w(px(width))
        .h(px(height))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .overflow_hidden()
        .whitespace_nowrap()
        .cursor_pointer()
}

/// The lines under, the cells over them: a cell is filled with the page's colour first,
/// so a line seems to end at its edge.
fn paint(lines: Vec<Line>, hexes: Vec<Hex>, surface: Hsla) -> Div {
    div().absolute().top_0().left_0().size_full().child(
        canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                let place = |p: Place| point(bounds.origin.x + px(p.x), bounds.origin.y + px(p.y));
                for line in &lines {
                    let mut path = PathBuilder::stroke(px(line.width));
                    path.move_to(place(line.from));
                    path.line_to(place(line.to));
                    // A path the tessellator refuses is left out, as on the Team page.
                    if let Ok(path) = path.build() {
                        window.paint_path(path, line.color);
                    }
                }
                for hex in &hexes {
                    let corners = layout::hexagon(hex.at, hex.size);
                    let outline = |mut path: PathBuilder| {
                        path.move_to(place(corners[0]));
                        for corner in &corners[1..] {
                            path.line_to(place(*corner));
                        }
                        path.close();
                        path.build()
                    };
                    for fill in [surface, hex.fill] {
                        if let Ok(path) = outline(PathBuilder::fill()) {
                            window.paint_path(path, fill);
                        }
                    }
                    let mut stroke = PathBuilder::stroke(px(hex.width));
                    if hex.dashed {
                        stroke = stroke.dash_array(&[px(3.), px(3.)]);
                    }
                    if let Ok(path) = outline(stroke) {
                        window.paint_path(path, hex.stroke);
                    }
                }
            },
        )
        .size_full(),
    )
}

/// What the three looks of a cell mean, with their counts, and the files that did not
/// fit around the picture.
fn legend(focus: &Focus, cx: &App) -> Div {
    let theme = cx.theme();
    let (muted, foreground, accent, border) = (
        theme.muted_foreground,
        theme.foreground,
        theme.primary,
        theme.border,
    );
    let count = |reach: Reach| {
        focus
            .cells
            .iter()
            .filter(|cell| cell.reach == reach)
            .count()
    };
    let key = |fill: Hsla, edge: Hsla, text: String| {
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_1p5()
            .child(
                div()
                    .size(px(10.))
                    .rounded_sm()
                    .bg(fill)
                    .border_1()
                    .border_color(edge),
            )
            .child(text)
    };
    let mut row = div()
        .flex_none()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap_x_4()
        .gap_y_1()
        .px_4()
        .py_2()
        .meta()
        .text_color(muted)
        .child(key(
            foreground.opacity(0.16),
            border,
            format!("{} leaf", count(Reach::Leaf)),
        ))
        .child(key(
            foreground.opacity(0.03),
            foreground.opacity(0.42),
            format!("{} call inside the file", count(Reach::Local)),
        ))
        .child(key(
            accent.opacity(0.14),
            accent,
            format!("{} reach another file", count(Reach::Out)),
        ));
    if !focus.folded.is_empty() {
        let names: Vec<&str> = focus.folded.iter().map(|reached| reached.label()).collect();
        row = row.child(
            div()
                .truncate()
                .child(format!("also reaches {}", names.join(", "))),
        );
    }
    row
}

impl Workspace {
    /// The pointer came onto a cell, or left it.
    fn graph_hover(&mut self, over: Hover, inside: bool, cx: &mut Context<Self>) {
        let hover = &mut self.graph.hover;
        match inside {
            true => *hover = Some(over),
            false if *hover == Some(over) => *hover = None,
            false => return,
        }
        cx.notify();
    }
}
