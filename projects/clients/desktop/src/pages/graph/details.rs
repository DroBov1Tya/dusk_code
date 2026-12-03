//! The selected node, or the focused file when none is: what it is, where it is, its
//! description and its edges both ways. A description can be corrected and a wrong edge
//! removed here; the core keeps both as the user's, so an agent's later record does not
//! write over them while the file is unchanged.

use dusk_protocol::project::{GraphFix, GraphLink, GraphMark};
use gpui_kit::{
    component::{
        ActiveTheme, IconName,
        button::{Button, ButtonVariants},
        input::Input,
    },
    *,
};

use crate::{
    ui::{
        Type,
        controls::{Fit, Height},
        widgets,
    },
    workspace::Workspace,
};

pub fn render(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    let theme = cx.theme();
    let (muted, foreground, warning, accent) = (
        theme.muted_foreground,
        theme.foreground,
        theme.warning,
        theme.primary,
    );
    let Some(file) = &ws.graph.file else {
        return div();
    };
    let node = ws.graph.picked();
    let own = file.path.clone();
    let name = match node {
        Some(node) => node.name.clone(),
        None => own.rsplit('/').next().unwrap_or_default().to_owned(),
    };
    let kind = node.map_or("file", |node| node.kind.as_str()).to_owned();
    let place = match node.and_then(|node| node.line) {
        Some(line) => format!("{own}:{line}"),
        None => own.clone(),
    };
    let summary = node.map_or(&file.summary, |node| &node.summary).clone();
    let by_user = node.map_or(file.by_user, |node| node.by_user);
    let stale = node.map_or(file.mark == GraphMark::Stale, |node| node.stale);
    let mut column = div().flex().flex_col().gap_3().p_4();
    column = column.child(
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(div().meta().text_color(muted).child(kind))
            .child(div().body().font_weight(FontWeight::SEMIBOLD).child(name))
            .child(
                div()
                    .id("graph-source")
                    .meta()
                    .text_color(accent)
                    .cursor_pointer()
                    .truncate()
                    .child(place)
                    .on_click(cx.listener(|ws, _, _, cx| ws.graph_open_source(cx))),
            ),
    );
    if let Some(node) = node.filter(|node| !node.tags.is_empty()) {
        let mut tags = div().flex().flex_row().flex_wrap().gap_1();
        for tag in &node.tags {
            tags = tags.child(widgets::badge(tag.clone(), muted));
        }
        column = column.child(tags);
    }
    if stale {
        let at = match &file.commit {
            Some(commit) => format!(" It was written at {}.", commit.short()),
            None => String::new(),
        };
        column = column.child(div().small().text_color(warning).child(format!(
            "Stale: the file changed since this was written.{at}"
        )));
    }
    // The description, or the box that corrects it.
    if ws.graph.editing {
        column = column.child(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(Input::new(&ws.graph.edit).fit(Height::Compact))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .child(
                            Button::new("graph-edit-save")
                                .fit(Height::Compact)
                                .outline()
                                .label("Save")
                                .on_click(cx.listener(|ws, _, _, cx| ws.graph_save_edit(cx))),
                        )
                        .child(
                            Button::new("graph-edit-cancel")
                                .fit(Height::Compact)
                                .ghost()
                                .label("Cancel")
                                .on_click(cx.listener(|ws, _, _, cx| {
                                    ws.graph.editing = false;
                                    cx.notify();
                                })),
                        ),
                ),
        );
    } else {
        let text = summary.clone();
        column = column.child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(match summary.is_empty() {
                    true => div()
                        .small()
                        .text_color(muted)
                        .child("No description recorded."),
                    false => div().small().text_color(foreground).child(summary),
                })
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .meta()
                        .text_color(muted)
                        .children(by_user.then_some("corrected by you \u{00B7}"))
                        .child(
                            div()
                                .id("graph-edit")
                                .cursor_pointer()
                                .hover(move |link| link.text_color(foreground))
                                .child("Correct the description")
                                .on_click(cx.listener(move |ws, _, window, cx| {
                                    let text = text.clone();
                                    ws.graph.edit.update(cx, |edit, cx| {
                                        edit.set_value(text, window, cx);
                                        edit.focus(window, cx);
                                    });
                                    ws.graph.editing = true;
                                    cx.notify();
                                })),
                        ),
                ),
        );
    }
    if let Some(commit) = file.commit.as_ref().filter(|_| node.is_none()) {
        let dirty = if commit.dirty {
            ", with uncommitted changes"
        } else {
            ""
        };
        column = column.child(
            div()
                .meta()
                .text_color(muted)
                .child(format!("Recorded at {}{dirty}", commit.short())),
        );
    }
    let (out, used_by) = match node {
        Some(node) => (&node.out, &node.used_by),
        None => (&file.out, &file.used_by),
    };
    let from = node.map(|node| node.name.clone());
    column = column.child(links(
        "graph-out",
        "Calls",
        out,
        &own,
        from.as_deref(),
        true,
        cx,
    ));
    column.child(links(
        "graph-in",
        "Used by",
        used_by,
        &own,
        from.as_deref(),
        false,
        cx,
    ))
}

/// The edges one way as a list: a click walks to the other end, the cross removes the
/// edge. An edge in is another file's: its removal is written to that file's record.
fn links(
    id: &'static str,
    name: &'static str,
    links: &[GraphLink],
    own: &str,
    node: Option<&str>,
    out: bool,
    cx: &mut Context<Workspace>,
) -> Div {
    let muted = cx.theme().muted_foreground;
    let mut section = div().flex().flex_col().child(
        div()
            .pb_1()
            .small()
            .font_weight(FontWeight::MEDIUM)
            .child(format!("{name} ({})", links.len())),
    );
    if links.is_empty() {
        return section.child(div().meta().text_color(muted).child(match out {
            true => "Nothing: a leaf.",
            false => "Nothing recorded.",
        }));
    }
    for (index, link) in links.iter().enumerate() {
        let label = match (&link.path, &link.node) {
            (Some(path), Some(node)) if path == own => node.clone(),
            (Some(path), Some(node)) => {
                format!("{}#{node}", path.rsplit('/').next().unwrap_or(path))
            }
            (Some(path), None) => path.clone(),
            (None, _) => format!("{} (not in the graph)", link.to),
        };
        // Where the edge is recorded, and the node it starts at there.
        let (record, start) = match out {
            true => (Some(own.to_owned()), node.map(str::to_owned)),
            false => (link.path.clone(), link.node.clone()),
        };
        let fix = GraphFix::RemoveEdge {
            from: start,
            to: link.to.clone(),
            kind: link.kind.clone(),
        };
        let group = SharedString::from(format!("{id}-{index}"));
        let mut row = widgets::row((id, index), false, cx)
            .group(group.clone())
            .mx_0()
            .h(px(26.))
            .small()
            .child(
                div()
                    .flex_none()
                    .w(px(64.))
                    .meta()
                    .text_color(muted)
                    .child(link.kind.clone()),
            )
            .child(div().flex_1().min_w_0().truncate().child(label))
            .children(record.map(|record| {
                div()
                    .id((id, index + 10_000))
                    .flex_none()
                    .invisible()
                    .group_hover(group, |cross| cross.visible())
                    .child(widgets::icon(IconName::Close, muted))
                    .on_click(cx.listener(move |ws, _, _, cx| {
                        cx.stop_propagation();
                        ws.graph_fix(record.clone(), fix.clone(), cx);
                    }))
            }));
        if let Some(path) = link.path.clone() {
            let node = link.node.clone();
            row = row.on_click(
                cx.listener(move |ws, _, _, cx| ws.graph_focus(path.clone(), node.clone(), cx)),
            );
        }
        section = section.child(row);
    }
    section
}
