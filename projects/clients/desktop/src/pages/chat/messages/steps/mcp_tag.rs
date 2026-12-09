//! The tag of a call to an MCP server's tool: the plug and the server's name in a quiet
//! tinted pill beside the step's mark, so such a call stands out from the built-in
//! tools' without raising its voice. Under the pointer it says what it is.

use gpui_kit::{
    component::{ActiveTheme, Icon, tooltip::Tooltip},
    *,
};

use crate::ui::{Type, icons};

/// The tag of `server`: the look of `widgets::badge` with the plug before the name, as
/// wide as the name (a long one is cut) and no taller than the row's words.
pub fn tag(id: impl Into<ElementId>, server: &str, cx: &App) -> Stateful<Div> {
    let color = cx.theme().primary;
    let tip = SharedString::from(format!("MCP server {server}"));
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .gap_1()
        .max_w(px(160.))
        .px_1p5()
        .rounded_sm()
        .meta()
        .text_color(color)
        .bg(color.opacity(0.14))
        .child(
            Icon::default()
                .path(icons::KIND_CONNECTOR)
                .size(px(11.))
                .flex_none()
                .text_color(color),
        )
        .child(div().min_w_0().truncate().child(server.to_owned()))
        .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
}
