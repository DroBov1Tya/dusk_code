//! Models and providers grouped by what they produce: the language models' section
//! heading, and the voice page.

pub mod voice;

use gpui_kit::{component::ActiveTheme, *};

use crate::ui::Type;

pub(super) fn section(title: &str, hint: &str, cx: &App) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_0p5()
        .child(
            div()
                .body()
                .font_weight(FontWeight::SEMIBOLD)
                .child(title.to_owned()),
        )
        .child(
            div()
                .small()
                .text_color(cx.theme().muted_foreground)
                .child(hint.to_owned()),
        )
}
