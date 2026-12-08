//! What a listing's slot holds and its buttons do, the same on a card, the hero, a pack's
//! page and a listing's window: one thing at a time, a button or a state, never both.
//! Install, Retry after a failure, Update (the one filled button: it waits on the user),
//! a turning ring while at work, or "Installed"; Remove only where there is room for it.

use crate::ui::Reported;
use dusk_protocol::plugin::{Kind, Listing};
use gpui_kit::{
    component::{
        ActiveTheme, Disableable, Icon, IconName,
        button::{Button, ButtonVariants},
    },
    *,
};

use super::super::Confirm;
use crate::{
    ui::{Type, size},
    workspace::Workspace,
};

/// The narrowest an action button is, so a row of cards keeps its buttons one width.
pub const WIDTH: f32 = 88.;
/// A button in a card's footer is a little lower than a control.
const IN_CARD: f32 = 28.;
const STATE_ICON: f32 = 14.;

/// The slot of a card (`compact`: lower buttons, "Update" without its version) or of
/// the hero. `place` tells apart the same listing's controls shown in several places at
/// once (`id`).
pub fn slot(
    listing: &Listing,
    place: &str,
    ws: &Workspace,
    compact: bool,
    cx: &mut Context<Workspace>,
) -> AnyElement {
    let height = if compact { IN_CARD } else { size::CONTROL };
    if let Some(doing) = ws.workshop.busy.get(&listing.name).copied() {
        return busy(listing, place, doing).h(px(height)).into_any_element();
    }
    let failed = ws.workshop.failed.contains_key(&listing.name);
    let connector = listing.kind == Kind::Connector;
    let button = match (&listing.installed, &listing.update) {
        (None, _) if failed => install(listing, place, "Retry".into(), false, cx),
        (None, _) if connector => install(listing, place, "Add".into(), false, cx),
        (None, _) if listing.upstream.is_some() => {
            install(listing, place, "Install from source".into(), false, cx)
        }
        (None, _) => install(listing, place, "Install".into(), false, cx),
        (Some(_), Some(version)) => {
            let label = if compact {
                "Update".to_owned()
            } else {
                format!("Update to {version}")
            };
            install(listing, place, label, true, cx)
        }
        (Some(_), None) if connector => return added(cx).into_any_element(),
        (Some(_), None) => return installed(cx).into_any_element(),
    };
    button.h(px(height)).into_any_element()
}

/// Remove, once installed and not at work: danger-coloured and set apart from the
/// primary action, never first; it asks before anything is deleted.
pub fn remove(
    listing: &Listing,
    place: &str,
    ws: &Workspace,
    cx: &mut Context<Workspace>,
) -> Option<Button> {
    if listing.installed.is_none() || ws.workshop.busy.contains_key(&listing.name) {
        return None;
    }
    let (name, kind) = (listing.name.clone(), listing.kind);
    Some(
        Button::new(id("remove", place, listing))
            .danger()
            .outline()
            .min_w(px(WIDTH))
            .label("Remove")
            .on_press(
                "workshop.remove",
                cx.listener(move |ws, _, window, cx| {
                    cx.stop_propagation();
                    ws.confirm_store(Confirm::Remove(name.clone(), kind), window, cx)
                }),
            ),
    )
}

/// "Installed" with its check, in the success colour: a state, not a button.
pub fn installed(cx: &App) -> Div {
    state(IconName::Check, "Installed", cx.theme().success)
}

/// "Added" with its check: a connector among the connectors here.
pub fn added(cx: &App) -> Div {
    state(IconName::Check, "Added", cx.theme().success)
}

/// A glyph and a word in one colour: a state of a listing.
pub fn state(icon: IconName, word: impl Into<SharedString>, color: Hsla) -> Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(size::GAP_XS))
        .meta()
        .font_weight(FontWeight::MEDIUM)
        .text_color(color)
        .child(Icon::new(icon).size(px(STATE_ICON)).text_color(color))
        .child(word.into())
}

pub fn busy(listing: &Listing, place: &str, doing: &'static str) -> Button {
    Button::new(id("busy", place, listing))
        .ghost()
        .min_w(px(WIDTH))
        // The kit turns the ring only in the place of an icon.
        .icon(Icon::new(IconName::LoaderCircle))
        .loading(true)
        .label(doing)
        .disabled(true)
}

/// Install, Retry or Update: it asks first, and it is off where the listing cannot run.
pub fn install(
    listing: &Listing,
    place: &str,
    label: String,
    filled: bool,
    cx: &mut Context<Workspace>,
) -> Button {
    let shown = listing.clone();
    let button = Button::new(id("install", place, listing)).min_w(px(WIDTH));
    let button = if filled {
        button.primary()
    } else {
        button.outline()
    };
    let button = match &listing.unfit {
        Some(why) => button.tooltip(why.clone()),
        None => button,
    };
    button
        .label(label)
        .disabled(listing.unfit.is_some())
        .on_press(
            "workshop.install",
            cx.listener(move |ws, _, window, cx| {
                cx.stop_propagation();
                ws.confirm_store(Confirm::Install(Box::new(shown.clone())), window, cx)
            }),
        )
}

/// An element's id: names repeat across sources, so it carries both, and the same
/// listing shows in several places at once (the landing's sections, the hero, a listing's
/// window over the page), so it carries the place too. gpui keeps an element's press,
/// hover and click by its id: two elements with one id light up together and only the
/// first takes the click.
pub fn id(what: &str, place: &str, listing: &Listing) -> SharedString {
    SharedString::from(format!(
        "store-{place}-{what}-{}-{}",
        listing.source, listing.name
    ))
}
