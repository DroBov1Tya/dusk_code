//! The Workshop's rows. A catalog row: the kind's tile, the name with the Verified seal
//! (and "Not compatible" after it, never cutting the name short), one line of what it
//! is and a muted "Kind · By author"; a click opens the listing's window. A row of what
//! is installed: the same tile and name, a state chip, "Kind · source" and a "..." menu
//! of what can be done to it here.

use crate::ui::Reported;
use crate::ui::press::Press;
use std::time::Instant;

use dusk_protocol::{
    catalog::SkillPack,
    client::Switch as CoreSwitch,
    plugin::{Incompatibility, Kind, Listing, Tier, source_label},
};
use gpui_kit::{
    component::{
        ActiveTheme, Icon, IconName,
        button::{Button, ButtonVariants},
    },
    prelude::FluentBuilder,
    *,
};

use super::{Confirm, clip, kind_word, placeholder, tier, toolbar};
use crate::{
    modal::detail::Detail,
    ui::{Type, size, widgets},
    workspace::Workspace,
};

/// The tile at the left of a row.
const TILE: f32 = 40.;
const NAME_CHARS: usize = 80;
const LINE_CHARS: usize = 200;
const MENU_WIDTH: f32 = 200.;
/// A narrower page has one column of rows.
pub const TWO_COLUMNS: f32 = 640.;
/// How far a row of a listing this duskcode cannot offer is faded.
const MUTED: f32 = 0.6;

/// What a row of the installed section is about.
#[derive(Clone, Copy)]
pub enum Yours<'a> {
    Listing(&'a Listing),
    Pack(&'a SkillPack),
}

impl Yours<'_> {
    pub fn name(&self) -> &str {
        match self {
            Self::Listing(listing) => &listing.name,
            Self::Pack(pack) if !pack.title.is_empty() => &pack.title,
            Self::Pack(pack) => &pack.name,
        }
    }

    fn key(&self) -> String {
        match self {
            Self::Listing(listing) => format!("{}-{}", listing.source, listing.name),
            Self::Pack(pack) => format!("pack-{}", pack.name),
        }
    }
}

/// The width of one row at the page's `width`: half of it less the gap, or all of it.
pub fn column(width: f32) -> f32 {
    if width >= TWO_COLUMNS {
        ((width - size::GAP_XL) / 2.).floor()
    } else {
        width
    }
}

/// Rows side by side in the page's columns.
pub fn columns(rows: impl IntoIterator<Item = Stateful<Div>>) -> Div {
    div()
        .flex()
        .flex_row()
        .flex_wrap()
        .gap_x(px(size::GAP_XL))
        .children(rows)
}

/// The name on one line, the seal after it and, for a listing this duskcode cannot
/// offer, its badge: the badge keeps its width and the name gives way only when the
/// row is too narrow for both.
fn name_line(name: &str, tier: Tier, incompatible: bool, cx: &App) -> Div {
    let warning = cx.theme().warning;
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(size::GAP_XS))
        .min_w_0()
        .child(
            div()
                .min_w_0()
                .truncate()
                .body()
                .font_weight(FontWeight::MEDIUM)
                .child(clip(name, NAME_CHARS)),
        )
        .children(tier::seal(tier, cx))
        .when(incompatible, |row| {
            row.child(
                widgets::badge(Incompatibility::BADGE, warning)
                    .flex_none()
                    .ml(px(size::GAP_XS)),
            )
        })
}

/// A row's frame: the tile, then the text, a divider under the text as wide as it.
fn frame(id: SharedString, tile: Div, text: Div, width: f32, cx: &App) -> Stateful<Div> {
    let theme = cx.theme();
    let (border, hover) = (theme.border, theme.list_hover);
    div()
        .id(id)
        .flex()
        .flex_row()
        .items_start()
        .gap(px(size::GAP_M))
        .w(px(width))
        .pt(px(size::GAP_M))
        .px(px(size::GAP_XS))
        .rounded(px(crate::ui::radius::M))
        .cursor_pointer()
        .hover(move |row| row.bg(hover))
        .press(hover, cx)
        .child(tile.mt(px(2.)))
        .child(
            text.flex_1()
                .min_w_0()
                .pb(px(size::GAP_M))
                .border_b_1()
                .border_color(border),
        )
}

/// A catalog row, opening the listing's window. `place` is where the row stands (a
/// section of the landing, a section whole, a listing's window): the same listing shows
/// in several at once, and each row needs an id of its own (`actions::id`).
pub fn catalog(
    ws: &Workspace,
    listing: &Listing,
    place: &str,
    width: f32,
    cx: &mut Context<Workspace>,
) -> Stateful<Div> {
    let muted = cx.theme().muted_foreground;
    let mut meta = vec![kind_word(listing.kind).to_owned()];
    if listing.tier == Tier::Unverified {
        meta.push(format!("from {}", clip(&listing.source, 32)));
    }
    if !listing.author.is_empty() {
        let by = if listing.tier == Tier::Unverified {
            "says by"
        } else {
            "By"
        };
        meta.push(format!("{by} {}", clip(&listing.author, 64)));
    }
    if listing.installed.is_some() {
        meta.push("Installed".to_owned());
    }
    let failed = ws.workshop.failed.get(&listing.name);
    let line = match failed.or(listing.unfit.as_ref()) {
        Some(notice) => div()
            .text_color(cx.theme().warning)
            .child(clip(notice, LINE_CHARS)),
        None => div().child(clip(&listing.description, LINE_CHARS)),
    };
    let text = div()
        .flex()
        .flex_col()
        .gap(px(2.))
        .child(name_line(
            &listing.name,
            listing.tier,
            listing.incompatible.is_some(),
            cx,
        ))
        .child(line.small().text_color(muted).truncate())
        .child(
            div()
                .meta()
                .text_color(muted.opacity(0.85))
                .truncate()
                .child(meta.join(" \u{b7} ")),
        );
    let opened = listing.clone();
    frame(
        super::actions::id("row", place, listing),
        placeholder::tile(&listing.name, listing.kind, TILE, cx),
        text,
        width,
        cx,
    )
    .when(listing.incompatible.is_some(), |row| row.opacity(MUTED))
    .on_press(
        "workshop.open",
        cx.listener(move |ws, _, window, cx| ws.open_listing(&opened, window, cx)),
    )
}

/// A row of the installed section, with its state chip and menu; `place` as for
/// `catalog`.
pub fn yours(
    ws: &Workspace,
    item: Yours,
    place: &str,
    width: f32,
    cx: &mut Context<Workspace>,
) -> Stateful<Div> {
    let theme = cx.theme();
    let (muted, accent) = (theme.muted_foreground, theme.primary);
    let (tile, tier, incompatible, chip, line) = match item {
        Yours::Listing(listing) => {
            let off = ws
                .status
                .plugins
                .iter()
                .any(|plugin| plugin.name == listing.name && !plugin.enabled);
            let chip = if listing.incompatible.is_some() {
                None
            } else if listing.update.is_some() {
                Some(("Update available".to_owned(), accent))
            } else if listing.tier == Tier::Local {
                Some(("Local".to_owned(), muted))
            } else if off && listing.kind == Kind::Plugin {
                Some(("Off".to_owned(), muted))
            } else {
                None
            };
            let line = format!(
                "{} \u{b7} {}",
                kind_word(listing.kind),
                clip(source_label(&listing.source), 48)
            );
            (
                placeholder::tile(&listing.name, listing.kind, TILE, cx),
                listing.tier,
                listing.incompatible.is_some(),
                chip,
                line,
            )
        }
        Yours::Pack(pack) => {
            let word = if pack.builtin { "Included" } else { "Local" };
            let on = pack.skills.iter().filter(|skill| skill.enabled).count();
            let line = format!(
                "Pack \u{b7} {on} of {} on",
                widgets::count(pack.skills.len(), "skill")
            );
            let chip = if pack.enabled {
                (word.to_owned(), muted)
            } else {
                ("Off".to_owned(), muted)
            };
            (
                placeholder::tile(&pack.name, Kind::Pack, TILE, cx),
                Tier::Local,
                false,
                Some(chip),
                line,
            )
        }
    };
    let key = format!("{place}-{}", item.key());
    let head =
        name_line(item.name(), tier, incompatible, cx).when_some(chip, |row, (word, color)| {
            row.child(
                div()
                    .flex_none()
                    .ml(px(size::GAP_XS))
                    .child(widgets::badge(word, color)),
            )
        });
    let text = div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(size::GAP_S))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .flex_1()
                .min_w_0()
                .child(head)
                .child(div().small().text_color(muted).truncate().child(line)),
        )
        .child(menu_button(ws, item, &key, cx));
    let opened = match item {
        Yours::Listing(listing) => Some(listing.clone()),
        Yours::Pack(_) => None,
    };
    let pack = match item {
        Yours::Pack(pack) => Some(pack.name.clone()),
        Yours::Listing(_) => None,
    };
    frame(
        SharedString::from(format!("workshop-yours-{key}")),
        tile,
        text,
        width,
        cx,
    )
    .when(incompatible, |row| row.opacity(MUTED))
    .on_press(
        "workshop.open_yours",
        cx.listener(move |ws, _, window, cx| {
            if let Some(listing) = &opened {
                ws.open_listing(listing, window, cx);
            } else if let Some(pack) = &pack {
                ws.workshop.pack = Some(pack.clone());
                cx.notify();
            }
        }),
    )
}

impl Workspace {
    fn toggle_row_menu(&mut self, key: &str, cx: &mut Context<Self>) {
        let shop = &mut self.workshop;
        let just_closed = shop
            .row_menu_closed
            .is_some_and(|closed| closed.elapsed() < toolbar::REOPEN);
        shop.row_menu = match &shop.row_menu {
            Some(open) if open == key => None,
            _ if just_closed => None,
            _ => Some(key.to_owned()),
        };
        cx.notify();
    }
}

/// What the menu of a row offers.
#[derive(Clone)]
enum Do {
    Details(Listing),
    Settings(Detail),
    Update(Listing),
    Switch(String, bool),
    Pack(String),
    PackSwitch(String, bool),
    Remove(String, Kind),
}

/// "..." and, while open, its menu: details, the settings where it has them, Update,
/// Turn off or on, Remove apart in the danger colour.
fn menu_button(ws: &Workspace, item: Yours, key: &str, cx: &mut Context<Workspace>) -> Div {
    let open = ws.workshop.row_menu.as_deref() == Some(key);
    let toggled = key.to_owned();
    let button = Button::new(SharedString::from(format!("workshop-row-menu-{key}")))
        .ghost()
        .icon(Icon::new(IconName::Ellipsis))
        .tooltip("More")
        .on_press(
            "workshop.row_menu",
            cx.listener(move |ws, _, _, cx| {
                cx.stop_propagation();
                ws.toggle_row_menu(&toggled, cx)
            }),
        );
    // The button keeps its click, so it does not open the row too.
    let mut wrap = div()
        .relative()
        .flex_none()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(button);
    if !open {
        return wrap;
    }
    let mut items: Vec<(&'static str, String, Do)> = Vec::new();
    match item {
        Yours::Listing(listing) => {
            items.push(("details", "Details".into(), Do::Details(listing.clone())));
            let settings = match listing.kind {
                Kind::Plugin => Some(Detail::Plugin(listing.name.clone())),
                Kind::Connector => Some(Detail::Mcp(listing.name.clone())),
                _ => None,
            };
            if let Some(detail) = settings {
                items.push(("settings", "Open settings".into(), Do::Settings(detail)));
            }
            if let (Some(version), None) = (&listing.update, &listing.incompatible) {
                items.push((
                    "update",
                    format!("Update to {version}"),
                    Do::Update(listing.clone()),
                ));
            }
            if listing.kind == Kind::Plugin
                && let Some(plugin) = ws
                    .status
                    .plugins
                    .iter()
                    .find(|plugin| plugin.name == listing.name)
            {
                let word = if plugin.enabled {
                    "Turn off"
                } else {
                    "Turn on"
                };
                items.push((
                    "switch",
                    word.into(),
                    Do::Switch(plugin.name.clone(), !plugin.enabled),
                ));
            }
            if !ws.workshop.busy.contains_key(&listing.name) {
                items.push((
                    "remove",
                    "Remove".into(),
                    Do::Remove(listing.name.clone(), listing.kind),
                ));
            }
        }
        Yours::Pack(pack) => {
            items.push(("details", "Open".into(), Do::Pack(pack.name.clone())));
            let word = if pack.enabled { "Turn off" } else { "Turn on" };
            items.push((
                "switch",
                word.into(),
                Do::PackSwitch(pack.name.clone(), !pack.enabled),
            ));
        }
    }
    let danger = cx.theme().danger;
    let mut list = div().flex().flex_col().py(px(size::GAP_XS));
    for (id, label, act) in items {
        let removes = matches!(act, Do::Remove(..));
        list = list.child(
            widgets::menu_item(SharedString::from(format!("workshop-row-{id}-{key}")), cx)
                .small()
                .when(removes, |row| row.text_color(danger))
                .child(label)
                .on_press(
                    "workshop.row_action",
                    cx.listener(move |ws, _, window, cx| {
                        cx.stop_propagation();
                        ws.workshop.row_menu = None;
                        match act.clone() {
                            Do::Details(listing) => ws.open_listing(&listing, window, cx),
                            Do::Settings(Detail::Plugin(name)) => ws.open_plugin(&name, window, cx),
                            Do::Settings(detail) => ws.open_detail(detail, cx),
                            Do::Update(listing) => {
                                ws.confirm_store(Confirm::Install(Box::new(listing)), window, cx)
                            }
                            Do::Switch(name, on) => ws.plugin_enabled(&name, on, cx),
                            Do::Pack(name) => ws.workshop.pack = Some(name),
                            Do::PackSwitch(name, on) => {
                                ws.pack_switch(CoreSwitch::SkillPack(name), on, cx)
                            }
                            Do::Remove(name, kind) => {
                                ws.confirm_store(Confirm::Remove(name, kind), window, cx)
                            }
                        }
                        cx.notify();
                    }),
                ),
        );
    }
    wrap = wrap.child(toolbar::panel(
        "workshop-row-menu",
        MENU_WIDTH,
        list,
        |ws| {
            ws.workshop.row_menu = None;
            ws.workshop.row_menu_closed = Some(Instant::now());
        },
        cx,
    ));
    wrap
}
