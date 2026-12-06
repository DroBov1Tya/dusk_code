//! The way into the archive, at the foot of the sidebar, with how much it holds.

use gpui_kit::{component::ActiveTheme, prelude::FluentBuilder, *};

use crate::{
    ui::{Type, icons, widgets},
    workspace::{Center, Workspace},
};

pub fn entry(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    let theme = cx.theme();
    let muted = theme.muted_foreground;
    let count = ws.archive.list.len();
    let shown = ws.center == Center::Archive;
    div()
        .px_2()
        .py_2()
        .border_t_1()
        .border_color(theme.border)
        .child(
            widgets::row("sidebar-archive", shown, cx)
                .child(widgets::icon(
                    icons::filled(icons::ARCHIVE, shown),
                    if shown { theme.foreground } else { muted },
                ))
                .child(div().flex_1().body().child("Archive"))
                .when(count > 0, |row| {
                    row.child(div().meta().text_color(muted).child(count.to_string()))
                })
                .on_click(cx.listener(|ws, _, _, cx| ws.open_archive(cx))),
        )
}
