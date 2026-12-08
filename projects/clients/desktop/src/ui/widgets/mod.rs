//! Small pieces every column draws with.

pub mod avatar;
pub mod clipboard;
pub mod controls;
pub mod phone;
pub mod usage;
pub mod wordmark;

use crate::ui::Reported;
use crate::ui::Type;
use crate::ui::elevation::{Elevation, Level};
use crate::ui::hover::wash;
use crate::ui::motion;
use crate::ui::press::Press;
use gpui_kit::{
    component::{ActiveTheme, Icon},
    *,
};

/// A section's label: sentence case in the muted color, closer to its items than to
/// the section above.
pub fn caption(text: impl Into<SharedString>, cx: &App) -> Div {
    crate::ui::group(text, cx)
}

pub fn heading(text: impl Into<SharedString>, cx: &App) -> Div {
    caption(text, cx)
}

/// A chat's title cut to its room, its full text in a tooltip once the pointer has rested
/// on it a while: long enough not to cover the list while the pointer passes over it.
pub fn chat_title(id: impl Into<ElementId>, title: String) -> Stateful<Div> {
    let full = SharedString::from(title);
    div()
        .id(id)
        .min_w_0()
        .truncate()
        .child(full.clone())
        .tooltip(move |window, cx| {
            gpui_kit::component::tooltip::Tooltip::new(full.clone()).build(window, cx)
        })
        .tooltip_show_delay(std::time::Duration::from_secs(2))
}

/// A row that highlights under the pointer and when `active`; both fills fade (`hover`).
pub fn row(id: impl Into<ElementId>, active: bool, cx: &App) -> Stateful<Div> {
    let theme = cx.theme();
    let (hover, selected) = (theme.list_hover, theme.list_active);
    div()
        .id(id)
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .mx_1()
        .px_2()
        .h(px(crate::ui::ROW))
        .rounded(px(super::radius::M))
        .cursor_pointer()
        .child(
            wash(hover)
                .chosen(active.then_some(selected))
                .over_edge()
                .rounded(px(crate::ui::radius::M)),
        )
        .press(selected, cx)
        .focusable_row(cx)
}

/// A row of a menu or a window over the page. Its pointer color is the accent, as a menu's
/// own surface is the very color a list's hover would be.
pub fn menu_item(id: impl Into<ElementId>, cx: &App) -> Stateful<Div> {
    let hover = cx.theme().accent;
    div()
        .id(id)
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .mx_1()
        .px_2()
        .h(px(crate::ui::ROW))
        .rounded(px(super::radius::inner(super::radius::L, 4.)))
        .cursor_pointer()
        .child(wash(hover).over_edge().rounded(px(crate::ui::radius::M)))
        .press(hover.opacity(0.7), cx)
        .focusable_row(cx)
}

pub fn icon(name: impl Into<Icon>, color: Hsla) -> Icon {
    name.into()
        .size(px(crate::ui::size::ICON))
        .text_color(color)
}

/// "1 file", "2 files", as every client says it.
pub use dusk_protocol::thread::plural as count;

/// A short label in a tinted pill, such as a chat's source.
pub fn badge(text: impl Into<SharedString>, color: Hsla) -> Div {
    div()
        .px_1p5()
        .rounded_sm()
        .meta()
        .text_color(color)
        .bg(color.opacity(0.14))
        .child(text.into())
}

/// A quiet line. One that ends in "..." is a wait, and gets the turning ring.
pub fn muted(text: impl Into<SharedString>, cx: &App) -> Div {
    let text = text.into();
    if text.ends_with("...") {
        return crate::ui::loading(&text, cx);
    }
    div()
        .px_3()
        .py_2()
        .small()
        .text_color(cx.theme().muted_foreground)
        .child(text)
}

/// What every pressable row has: a place in the Tab order, a ring in the accent color while
/// the keyboard is on it, and Enter or Space to press it. The ring is a border that is
/// always there and clear until then, so the row does not move.
pub trait Focusable: Sized {
    fn focusable_row(self, cx: &App) -> Self;
}

impl Focusable for Stateful<Div> {
    fn focusable_row(self, cx: &App) -> Self {
        let ring = cx.theme().ring;
        self.border_1()
            .border_color(gpui_kit::transparent_black())
            .key_context("Row")
            .tab_stop(true)
            .tab_index(0)
            .focus_visible(move |style| style.border_color(ring))
    }
}

/// A menu or a list that opens over the page: painted after everything else, so no text
/// or button beside it shows through, and it takes the mouse so nothing below reacts.
/// Give it an opaque background too, such as the theme's popover color.
pub fn on_top(popup: impl IntoElement + 'static) -> Deferred {
    deferred(popup).with_priority(1)
}

/// A popup that fades in and settles the last 4 px into place as it opens: the click that
/// opened it is answered at once, and the menu does not jump. It plays when the element
/// first appears.
pub fn appear<E>(id: impl Into<ElementId>, popup: E) -> AnimationElement<E>
where
    E: IntoElement + Styled + 'static,
{
    popup.with_animation(
        id,
        motion::once(crate::ui::OPEN, motion::ease_out_quint),
        |popup, delta| popup.opacity(delta).mt(px((1. - delta) * 4.)),
    )
}

/// What a fold shows as it opens: it fades in and slides the last 6 px down into place,
/// so the eye follows where the new rows came from.
pub fn unfold<E>(id: impl Into<ElementId>, body: E) -> AnimationElement<E>
where
    E: IntoElement + Styled + 'static,
{
    body.with_animation(
        id,
        motion::once(crate::ui::UNFOLD, motion::ease_out_quint),
        |body, delta| body.opacity(delta).mt(px((delta - 1.) * 6.)),
    )
}

/// `12.3k` for a token count, as every client says it.
pub use dusk_protocol::thread::short_count as short;

pub fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// A card: the one surface the page is built of.
pub fn card(cx: &App) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_3()
        .p_4()
        .rounded(px(super::radius::L))
        .elevation(Level::Raised, cx)
}

/// A field's label above its box.
pub fn labeled(label: &'static str, hint: &'static str, cx: &App) -> Div {
    let muted = cx.theme().muted_foreground;
    div().flex().flex_col().gap_1().child(
        div()
            .flex()
            .flex_row()
            .items_baseline()
            .gap_2()
            .child(div().small().font_weight(FontWeight::MEDIUM).child(label))
            .child(div().meta().text_color(muted).child(hint)),
    )
}

/// The line under a box where a provider or a model is named, once the name typed is
/// the one the models' menu keeps for itself: said there, before anything is sent.
pub fn reserved_name(reserved: bool, cx: &App) -> Option<Div> {
    reserved.then(|| {
        div()
            .small()
            .text_color(cx.theme().danger)
            .child(dusk_protocol::config::RESERVED_NAME_WARNING)
    })
}

/// A small button that copies `text`; it comes up while the pointer is over `group`.
/// Every kind of message has one, the folded ones under their heading too.
pub fn copy(id: SharedString, group: &SharedString, text: &str, cx: &App) -> Div {
    copy_shown(id, text, cx)
        .opacity(0.)
        .group_hover(group.clone(), |button| button.opacity(1.))
}

/// The copy button always in sight, for a folded text that is read by copying it whole,
/// such as an agent's report.
pub fn copy_shown(id: SharedString, text: &str, cx: &App) -> Div {
    use gpui_kit::component::{
        Sizable,
        button::{Button, ButtonVariants},
    };
    let text = text.to_owned();
    div().flex_none().child(
        Button::new(id.clone())
            .ghost()
            .xsmall()
            .icon(crate::ui::clipboard::icon(&id, cx))
            .tooltip("Copy")
            .on_press("chat.copy", move |_, _, cx| {
                cx.stop_propagation();
                crate::ui::clipboard::copy(&id, text.clone(), cx);
            }),
    )
}

/// The text colour of a tone the protocol names, such as a task's status.
pub fn tone(tone: dusk_protocol::thread::Tone, cx: &App) -> Hsla {
    use dusk_protocol::thread::Tone;
    let theme = cx.theme();
    match tone {
        Tone::Neutral => theme.muted_foreground,
        Tone::Info => theme.info,
        Tone::Success => theme.success,
        Tone::Warning => theme.warning,
        Tone::Danger => theme.danger,
        Tone::Accent => theme.primary,
    }
}
