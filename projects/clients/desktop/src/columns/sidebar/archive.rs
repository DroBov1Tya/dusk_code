//! The way into the archive, at the foot of the sidebar, with how much it holds.

use gpui_kit::{
    component::{ActiveTheme, Icon},
    prelude::FluentBuilder,
    *,
};

use crate::{
    ui::{Type, icons, widgets},
    workspace::{Center, Workspace},
};

pub fn entry(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    let theme = cx.theme();
    let muted = theme.muted_foreground;
    let count = ws.archive.list.len();
    div()
        .px_2()
        .py_2()
        .border_t_1()
        .border_color(theme.border)
        .child(
            widgets::row("sidebar-archive", ws.center == Center::Archive, cx)
                .child(widgets::icon(Icon::default().path(icons::ARCHIVE), muted))
                .child(div().flex_1().body().child("Archive"))
                .when(count > 0, |row| {
                    row.child(div().meta().text_color(muted).child(count.to_string()))
                })
                .on_click(cx.listener(|ws, _, _, cx| ws.open_archive(cx))),
        )
}
