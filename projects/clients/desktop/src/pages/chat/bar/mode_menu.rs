//! The mode menu over the bar, like the model's: each mode with the first sentence of
//! its prompt, a check on the one in use. Tab still walks them in order.

use crate::ui::Reported;
use gpui_kit::{
    component::{ActiveTheme, IconName},
    prelude::FluentBuilder,
    *,
};

use super::model_bar::{picker_heading, picker_hint, picker_panel};
use crate::{
    ui::{Type, widgets},
    workspace::Workspace,
};

/// The menu, opening upward from the composer's control, or downward from a settings
/// row when `down`.
pub fn render(ws: &Workspace, down: bool, cx: &mut Context<Workspace>) -> Stateful<Div> {
    let theme = cx.theme();
    let (muted, accent) = (picker_hint(cx), theme.primary);
    let list = picker_panel(cx).id("mode-menu").absolute().occlude();
    let list = if down {
        list.top(px(40.)).right_0()
    } else {
        list.bottom(px(36.)).left_0()
    };
    let mut list = list
        .w(px(336.))
        .max_h(px(400.))
        .overflow_y_scroll()
        .child(picker_heading("Mode", cx));
    let modes = ws
        .settings
        .as_ref()
        .map(|settings| settings.modes.clone())
        .unwrap_or_default();
    if modes.is_empty() {
        list = list.child(widgets::muted("Loading the modes...", cx));
    }
    for mode in modes {
        let current = mode.name == ws.status.mode;
        let name = mode.name.clone();
        list = list.child(
            widgets::row(
                SharedString::from(format!("mode-{}", mode.name)),
                current,
                cx,
            )
            .h_auto()
            .items_center()
            .min_h(px(crate::ui::ROW))
            .px_3()
            .py_2()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .gap_0p5()
                    .child(
                        div()
                            .body()
                            .font_weight(FontWeight::MEDIUM)
                            .child(title(&mode.name)),
                    )
                    // A mode that says nothing of itself is a name alone, not a name
                    // over an empty line.
                    .when(!mode.summary.trim().is_empty(), |text| {
                        text.child(
                            div()
                                .small()
                                .text_color(muted)
                                .line_clamp(2)
                                .text_ellipsis()
                                .child(mode.summary.clone()),
                        )
                    }),
            )
            .when(current, |row| {
                row.child(widgets::icon(IconName::Check, accent))
            })
            .on_press(
                "composer.pick_mode",
                cx.listener(move |ws, _, _, cx| ws.choose_mode(&name, cx)),
            ),
        );
    }
    list.on_mouse_down_out(cx.listener(|ws, _, _, cx| {
        ws.picker = None;
        ws.picker_closed = Some(std::time::Instant::now());
        cx.notify();
    }))
}

/// `PLAN` as `Plan`.
fn title(name: &str) -> String {
    let lower = name.to_lowercase();
    let mut chars = lower.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

impl Workspace {
    fn choose_mode(&mut self, name: &str, cx: &mut Context<Self>) {
        self.picker = None;
        let name = name.to_owned();
        self.core.call(
            cx,
            move |client| async move { client.settings().mode(&name).await },
            |ws, result, cx| match result {
                Ok(()) => ws.load_settings(cx),
                Err(error) => ws.fail(error, cx),
            },
        );
        cx.notify();
    }
}
