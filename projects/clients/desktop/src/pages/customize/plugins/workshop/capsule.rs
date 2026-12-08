//! The pieces of a listing's picture and text every Workshop view shares: its cover cut
//! to a size and corners, and a third party's text as one plain line.

use dusk_protocol::plugin::Kind;
use gpui_kit::*;

use super::{covers::Shown, grid, placeholder};

/// A third party's text as one plain line of at most `max` characters: line breaks and
/// controls become spaces, runs of space one.
pub fn clip(text: &str, max: usize) -> String {
    let mut line = String::with_capacity(text.len().min(max * 4));
    let mut count = 0;
    let mut space = false;
    for c in text.trim().chars() {
        if c.is_whitespace() || c.is_control() {
            space = true;
            continue;
        }
        if count >= max {
            line.push('\u{2026}');
            break;
        }
        if space && !line.is_empty() {
            line.push(' ');
            count += 1;
        }
        space = false;
        line.push(c);
        count += 1;
    }
    line
}

/// Rounds an element's corners one by one.
pub fn rounded<E: Styled>(element: E, corners: Corners<Pixels>) -> E {
    element
        .rounded_tl(corners.top_left)
        .rounded_tr(corners.top_right)
        .rounded_br(corners.bottom_right)
        .rounded_bl(corners.bottom_left)
}

/// The cover at `width` and the art's aspect, cropped to fill, or the placeholder in its
/// place. The picture carries the corners itself, since gpui clips a child to its
/// parent's rectangle, not its radius.
pub fn art(
    shown: Shown,
    name: &str,
    kind: Kind,
    width: f32,
    corners: Corners<Pixels>,
    cx: &App,
) -> Div {
    match shown {
        Shown::Ready(image) => div()
            .flex_none()
            .w(px(width))
            .h(px(grid::cover_height(width)))
            .child(rounded(
                img(image).size_full().object_fit(ObjectFit::Cover),
                corners,
            )),
        Shown::Placeholder(look) => placeholder::render(name, kind, look, width, corners, cx),
    }
}

#[cfg(test)]
mod tests {
    use super::clip;

    #[test]
    fn clip_makes_one_plain_line_of_whole_characters() {
        assert_eq!(clip("  a\nb\r\n\tc\u{1b}[2J  ", 50), "a b c [2J");
        assert_eq!(clip("ééééé", 3), "ééé\u{2026}");
        assert_eq!(clip("👍🏽👍🏽", 1), "👍\u{2026}");
        assert_eq!(clip("abc", 3), "abc");
        assert_eq!(clip("", 5), "");
    }
}
