//! Controls made of several parts, drawn the same wherever they appear: a number with
//! minus and plus, a value to copy, a measured figure. Each part is at least 28 px, the
//! size a pointer finds without aiming.

use crate::ui::Reported;
use crate::ui::elevation::{Elevation, Level};
use gpui_kit::{
    component::{
        ActiveTheme, Disableable, Icon, IconName, Sizable,
        button::{Button, ButtonCustomVariant, ButtonVariants},
    },
    *,
};

use crate::ui::{Type, clipboard};

/// The height of a control on a settings row.
pub const CONTROL: f32 = crate::ui::size::CONTROL_FORM;

/// The role a control plays, which sets its height (see `ui::size`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Height {
    /// 36 px: inputs, selects, a form's or a settings row's buttons.
    Form,
    /// 32 px: a secondary button inside a row of a list.
    Inline,
    /// 28 px: a toolbar over a list, a chip, a floating note.
    Compact,
}

impl Height {
    pub fn px(self) -> f32 {
        match self {
            Height::Form => crate::ui::size::CONTROL_FORM,
            Height::Inline => crate::ui::size::CONTROL,
            Height::Compact => crate::ui::size::CONTROL_COMPACT,
        }
    }

    /// The side padding: a third of the height, so a taller box is not a cramped one.
    fn pad(self) -> f32 {
        match self {
            Height::Form => 12.,
            Height::Inline => 10.,
            Height::Compact => 8.,
        }
    }
}

/// Sizes a kit button or input by its role instead of `.small()` and hand-set heights.
/// The kit's own size still picks the text; this sets only the box.
pub trait Fit: Styled + Sized {
    /// A button with words, or a one-line input.
    fn fit(self, height: Height) -> Self {
        self.h(px(height.px())).px(px(height.pad())).py_0()
    }

    /// A button with only an icon: a square as tall as the role.
    fn fit_square(self, height: Height) -> Self {
        self.size(px(height.px()))
    }
}

impl Fit for Button {}
impl Fit for gpui_kit::component::input::Input {}

type Click = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// One of a row of choices. The chosen one is tinted with the accent and written in it,
/// not filled: a page of such rows stays calm, and the full accent is left to the one
/// button that acts.
pub fn choice(button: Button, chosen: bool, cx: &App) -> Button {
    if !chosen {
        return button.ghost();
    }
    let accent = cx.theme().primary;
    button.custom(
        ButtonCustomVariant::new(cx)
            .color(accent.opacity(0.26))
            .foreground(accent)
            .hover(accent.opacity(0.32))
            .active(accent.opacity(0.36)),
    )
}

/// One of a few words separated by `pipe`, as "Discover | Installed": the chosen one in
/// the text colour and heavier, the others muted. The caller adds the click.
pub fn text_choice(
    id: impl Into<ElementId>,
    label: &'static str,
    chosen: bool,
    cx: &App,
) -> Stateful<Div> {
    let theme = cx.theme();
    let foreground = theme.foreground;
    let color = if chosen {
        foreground
    } else {
        theme.muted_foreground
    };
    div()
        .id(id)
        .px_1()
        .rounded_sm()
        .cursor_pointer()
        .body()
        .font_weight(if chosen {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::NORMAL
        })
        .text_color(color)
        .hover(move |word| word.text_color(foreground))
        .child(label)
}

/// The quiet bar between two `text_choice` words.
pub fn pipe(cx: &App) -> Div {
    div().body().text_color(cx.theme().border).child("|")
}

/// A number between a minus and a plus, joined in one rounded field as on macOS. A side
/// at its bound is greyed out, so the field says where the range ends. `middle` is the
/// number as drawn: its text, or a box to type it in.
pub fn stepper(
    id: &'static str,
    value: u64,
    (min, max): (u64, u64),
    middle: impl IntoElement,
    less: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    more: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Div {
    let theme = cx.theme();
    let side = |key: &str, icon: IconName, enabled: bool, click: Click| {
        Button::new(SharedString::from(format!("{id}-{key}")))
            .ghost()
            .icon(Icon::new(icon).small())
            .with_size(px(CONTROL))
            .disabled(!enabled)
            .on_press("controls.step", move |event, window, cx| {
                click(event, window, cx)
            })
    };
    div()
        .flex()
        .flex_row()
        .items_center()
        .h(px(CONTROL))
        .rounded(px(crate::ui::radius::M))
        .border_1()
        .border_color(theme.border)
        .bg(theme.background)
        .overflow_hidden()
        .child(side("less", IconName::Minus, value > min, Box::new(less)))
        .child(
            div()
                .min_w(px(44.))
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .border_x_1()
                .border_color(theme.border)
                .body()
                .font_weight(FontWeight::MEDIUM)
                .child(middle),
        )
        .child(side("more", IconName::Plus, value < max, Box::new(more)))
}

/// A value to read and copy, such as an address: one line in the code face on a sunken
/// field, cut with "..." when it is long, and a copy button inside the field's right end.
/// The whole value goes to the clipboard, not the part shown; the press reports `press`.
pub fn copy_field(id: &'static str, press: &'static str, value: SharedString, cx: &App) -> Div {
    let theme = cx.theme();
    let copied = value.clone();
    let key = SharedString::from(id);
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .w_full()
        .min_w_0()
        .h(px(CONTROL + 4.))
        .pl_3()
        .pr_1()
        .rounded(px(crate::ui::radius::M))
        .border_1()
        .border_color(theme.border)
        .bg(theme.background)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .font_family(theme.mono_font_family.clone())
                .small()
                .text_color(theme.foreground)
                .child(value),
        )
        .child(
            Button::new(id)
                .ghost()
                .small()
                .icon(clipboard::icon(&key, cx))
                .label("Copy")
                .tooltip("Copy the whole address")
                .on_press(press, move |_, _, cx| {
                    clipboard::copy(&key, copied.to_string(), cx)
                }),
        )
}

/// A measured figure on a tile: the number large, what it is under it, small.
pub fn stat(label: &str, value: String, hint: &str, cx: &App) -> Div {
    let theme = cx.theme();
    div()
        .flex()
        .flex_col()
        .gap_1()
        .p_4()
        .min_w(px(160.))
        .flex_1()
        .rounded(px(crate::ui::radius::L))
        .elevation(Level::Raised, cx)
        .child(
            div()
                .small()
                .text_color(theme.muted_foreground)
                .child(label.to_owned()),
        )
        .child(
            div()
                .text_size(rems(1.5))
                .font_weight(FontWeight::SEMIBOLD)
                .child(value),
        )
        .child(
            div()
                .meta()
                .text_color(theme.muted_foreground)
                .child(hint.to_owned()),
        )
}

/// What `mark` draws: a box to check, or a ring for one choice of several.
pub enum Mark {
    Check,
    Radio,
}

/// A box with a check, or a ring with a dot, an icon's size.
pub fn mark(kind: Mark, on: bool, cx: &App) -> Div {
    let theme = cx.theme();
    let (accent, on_accent, border) = (theme.primary, theme.primary_foreground, theme.input);
    let frame = div()
        .size(px(crate::ui::size::ICON))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .border_1();
    match (kind, on) {
        (Mark::Check, true) => frame.rounded_sm().border_color(accent).bg(accent).child(
            Icon::new(IconName::Check)
                .size(px(crate::ui::size::ICON - crate::ui::size::GAP_XS))
                .text_color(on_accent),
        ),
        (Mark::Check, false) => frame.rounded_sm().border_color(border),
        (Mark::Radio, true) => frame.rounded_full().border_color(accent).child(
            div()
                .size(px(crate::ui::size::GAP_S))
                .rounded_full()
                .bg(accent),
        ),
        (Mark::Radio, false) => frame.rounded_full().border_color(border),
    }
}
