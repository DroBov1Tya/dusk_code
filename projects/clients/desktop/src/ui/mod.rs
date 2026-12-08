//! The design system: the few values every column is built from, and the pieces made of
//! them. A column places modules inside this structure; it does not choose its own sizes.
//!
//! - Space is a 4 px grid: 4, 8, 12, 16, 24, 32. Rows and controls are 32 px.
//! - Type is one family on a scale of five sizes, set in rems so the user's size choice
//!   scales all of it: meta, small, body, title, display. Weight 400 for reading, 500 for
//!   what can be pressed or names a group, 600 for titles. No capitals for labels.
//! - Surfaces step up in lightness: panel, page, surface, raised. Structure is told by
//!   those steps and by space; a hairline appears only where two areas of one surface meet.
//! - One accent (selection, focus, the primary action) and one signal (work going on).
//! - Motion answers a person's action or what arrived, eased and played once; `motion`
//!   holds the whole language: what enters, what leaves, what follows, what never moves.

pub mod brand;
pub mod elevation;
pub mod icons;
pub mod layout;
pub mod motion;
pub mod reported;
pub mod selection;
pub mod sticky;
pub mod theme;
pub mod widgets;

pub use motion::{hover, looping, press};
pub use reported::Reported;
pub use selection::{EndsSelection, OwnsPress, plain_text};
pub use widgets::{avatar, clipboard, controls, phone, usage};

use std::time::Duration;

use gpui_kit::{
    component::{ActiveTheme, Icon, IconName, Sizable, button::Button},
    *,
};

use self::{controls::Fit, looping::Loop};

pub use motion::{OPEN, UNFOLD};

/// Corner radii: one scale for every rounded surface. A shape set inside another keeps
/// their corners concentric: its radius is the outer one less the room between them
/// (`inner`), so a row 4 px inside a menu of `L` is `M`, and a control 10 px inside the
/// message box of `XL` is `M`. gpui rounds corners as circular arcs only, and a
/// continuous (squircle) corner starts bending earlier and covers more of the edge than
/// a circle of the same radius, so a plain circle reads tighter. The values here are the
/// nominal radii of the design (6, 8, 12, 16) raised by about 1.2 to 1.25, the nearest a
/// circle comes to the continuous corner. A real squircle must not be raised again: the
/// browser client uses the nominal values where it can draw one.
pub mod radius {
    /// Small marks: a chip's inner fill, a tag.
    pub const S: f32 = 7.;
    /// Rows, buttons and fields.
    pub const M: f32 = 10.;
    /// Cards, menus and windows over the page.
    pub const L: f32 = 14.;
    /// The message box and what stands on it.
    pub const XL: f32 = 20.;

    /// The share of a shape's shorter side a corner may take before a control reads as a
    /// pill.
    const CAP: f32 = 0.45;

    /// The radius of a shape `inset` px inside one rounded by `outer`, so the two curves
    /// stay concentric; never sharper than half of `S`.
    pub fn inner(outer: f32, inset: f32) -> f32 {
        (outer - inset).max(S / 2.)
    }

    /// `radius` held to 45 % of the shape's shorter side `side`, for shapes small enough
    /// that the scale would round them into pills.
    pub fn fit(radius: f32, side: f32) -> f32 {
        radius.min(side * CAP)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn nested_corners_follow_the_scale() {
            assert_eq!(inner(L, 4.), M);
            assert_eq!(inner(XL, 10.), M);
            assert_eq!(inner(M, 8.), S / 2.);
        }

        #[test]
        fn small_shapes_do_not_become_pills() {
            assert_eq!(fit(M, 32.), M);
            assert!((fit(M, 20.) - 9.).abs() < 1e-4);
            assert!((fit(S, 12.) - 5.4).abs() < 1e-4);
        }

        #[test]
        fn scale_rises_by_a_continuous_corner_share() {
            for (circle, nominal) in [(S, 6.), (M, 8.), (L, 12.), (XL, 16.)] {
                let ratio = circle / nominal;
                assert!((1.15..=1.26).contains(&ratio), "{circle} / {nominal}");
            }
        }
    }
}

/// The scale every size is taken from: multiples of the 4 px grid, so edges line up
/// across columns.
pub mod size {
    // Control heights: one per role, so a field and the button beside it line up and
    // nothing a person must aim at is under 28 px. The text stays at the kit's size;
    // only the box grows, and its side padding grows with it (`ui::controls::Fit`).
    /// Inputs, selects and the buttons of a form, a dialog's foot, a page's toolbar and
    /// a settings row: what a page is used through.
    pub const CONTROL_FORM: f32 = 36.;
    /// A button, an input, a menu row: what a pointer aims at. Also the secondary
    /// buttons inside a row of a list (Restore, Edit, Show all).
    pub const CONTROL: f32 = 32.;
    /// Only in dense places: a toolbar over a list, a chip, a floating note.
    pub const CONTROL_COMPACT: f32 = 28.;
    /// A row of a list in a column.
    pub const ROW: f32 = 36.;
    /// The header's height and the width of the rail and of the composer's sides.
    pub const BAR: f32 = 52.;
    /// The widest a full page's column of text and rows grows (Settings, Archive,
    /// Scheduled tasks): a reading width, not the window's.
    pub const PAGE: f32 = 880.;
    pub const ICON: f32 = 16.;
    pub const ICON_LARGE: f32 = 20.;
    /// The space scale above by name, for places that compute with it: 4, 8, 12, 16, 24, 32.
    pub const GAP_XS: f32 = 4.;
    pub const GAP_S: f32 = 8.;
    pub const GAP_M: f32 = 12.;
    pub const GAP_L: f32 = 16.;
    pub const GAP_XL: f32 = 24.;
    pub const GAP_XXL: f32 = 32.;
}

/// Row heights.
pub const ROW: f32 = size::CONTROL;

/// The type scale. Each step is a size and a weight, so a place says what the text is,
/// not how big.
pub trait Type: Styled + Sized {
    /// Counts, hints, timestamps.
    fn meta(self) -> Self {
        self.text_size(rems(0.78))
    }
    /// Secondary lines and labels of groups.
    fn small(self) -> Self {
        self.text_size(rems(0.86))
    }
    /// What people read and press.
    fn body(self) -> Self {
        self.text_size(rems(0.95))
    }
    /// A page's or a window's title.
    fn title(self) -> Self {
        self.text_size(rems(1.3)).font_weight(FontWeight::SEMIBOLD)
    }
    /// The one large name of a store page or a featured pick.
    fn display(self) -> Self {
        self.text_size(rems(1.8))
            .line_height(rems(2.2))
            .font_weight(FontWeight::BOLD)
    }
    /// The name of a group of rows.
    fn group_name(self) -> Self {
        self.small().font_weight(FontWeight::MEDIUM)
    }
}

impl Type for Div {}
impl<E: Styled + Sized> Type for Stateful<E> where Stateful<E>: Styled {}

/// A group's name above its rows, in the quiet color.
pub fn group(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .px_4()
        .pt_5()
        .pb_1p5()
        .group_name()
        .text_color(cx.theme().muted_foreground)
        .child(text.into())
}

/// A full page's content: a column of reading width in the middle of the room the page
/// has, not a strip along its left that leaves the right side empty.
pub fn page_column() -> Div {
    div()
        .w_full()
        .max_w(px(size::PAGE))
        .mx_auto()
        .px_8()
        .py_8()
        .flex()
        .flex_col()
        .gap_4()
}

/// A page's title with one line saying what the page is for.
pub fn page_title(title: &str, about: &str, cx: &App) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .pb_4()
        .child(div().title().child(title.to_owned()))
        .child(
            div()
                .small()
                .text_color(cx.theme().muted_foreground)
                .child(about.to_owned()),
        )
}

/// A ring that turns while something is read, in the signal color.
pub fn spinner(cx: &App) -> impl IntoElement {
    Icon::new(IconName::LoaderCircle)
        .small()
        .text_color(cx.theme().muted_foreground)
        .looping(Duration::from_millis(900), |icon, delta| {
            icon.rotate(percentage(delta))
        })
}

/// "Reading..." with the ring: a wait that shows it is under way.
pub fn loading(text: &str, cx: &App) -> Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .px_3()
        .py_2()
        .small()
        .text_color(cx.theme().muted_foreground)
        .child(spinner(cx))
        .child(text.to_owned())
}

/// An empty place: one line that says what goes here, and the one thing to do about it,
/// so a page with nothing on it is never a dead end. `action` is made with `action`.
pub fn empty(icon: impl Into<Icon>, line: &str, action: Option<Button>, cx: &App) -> Div {
    let theme = cx.theme();
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap_3()
        .px_6()
        .py_8()
        .text_center()
        .child(
            div()
                .size(px(48.))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(theme.muted)
                .child(
                    icon.into()
                        .size(px(size::ICON_LARGE))
                        .text_color(theme.muted_foreground),
                ),
        )
        .child(div().max_w(px(420.)).body().child(line.to_owned()))
        .children(action)
}

/// The button of an empty place; the caller adds what a click does.
pub fn action(id: impl Into<ElementId>, label: &'static str) -> Button {
    Button::new(id)
        .outline()
        .fit(controls::Height::Form)
        .label(label)
}
