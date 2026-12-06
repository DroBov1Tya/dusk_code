//! The app's name as it is drawn wherever it stands as a name: "Dusk" in the colours of a
//! sunset, amber through rose into iris, with "code" quiet beside it.
//!
//! The window paints a run of text in one colour, so the sunset is a colour to a letter,
//! taken along the gradient; the browser, which can, paints the same gradient across the
//! word. The size is the caller's: set it on what holds the name.

use gpui_kit::{component::ActiveTheme, *};

const NAME: &str = "Dusk";

pub fn wordmark(cx: &App) -> Div {
    let colors = crate::ui::theme::sunset(NAME.len(), cx);
    let mut name = div().flex().flex_row().font_weight(FontWeight::BOLD);
    for (letter, color) in NAME.chars().zip(colors) {
        name = name.child(div().text_color(color).child(letter.to_string()));
    }
    name.child(
        div()
            .font_weight(FontWeight::NORMAL)
            .text_color(cx.theme().foreground.opacity(0.72))
            .child("code"),
    )
}
