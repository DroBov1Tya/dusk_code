//! Keys of the Workshop. Letters narrow the list, so its own keys are arrows, Enter,
//! Tab, Esc and Ctrl: Tab steps the kind tabs, Left/Right the categories, Ctrl+O the
//! order, Ctrl+V, Ctrl+N and Ctrl+P the switches, Ctrl+E switches what is installed on or
//! off. A pack's page has no filter, so there `i` installs. The wheel moves the choice; a
//! click chooses a row and a click on the chosen one opens it.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use dusk_protocol::{client::Switch, plugin::Kind};

use crate::app::{
    Action, App, FilterSwitch, Panel,
    panels::{Choice, Confirm, Item, PackPage, Row, Workshop, choices, step},
};

impl App {
    pub(super) fn workshop_key(&mut self, key: KeyEvent) -> Action {
        let Some(Panel::Workshop(view)) = &mut self.panel else {
            return Action::None;
        };
        if view.confirm.is_some() {
            return confirm_key(view, key);
        }
        if view.pack.is_some() {
            return self.pack_key(key);
        }
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let alt = key.modifiers.contains(KeyModifiers::ALT);
        match key.code {
            KeyCode::Char('r') if ctrl => return Action::LoadStore,
            KeyCode::Char('u') if ctrl => return Action::UpdateAll,
            KeyCode::Char('f') if ctrl => return self.open_contents(),
            KeyCode::Char('e') if ctrl => {
                let listing = match view.shown().get(view.selected) {
                    Some(Row::Listing(listing)) => Some((*listing).clone()),
                    _ => None,
                };
                let item = listing.as_ref().and_then(Item::of);
                return match (item, listing.and_then(|listing| view.is_on(&listing))) {
                    (Some(item), Some(on)) => Action::WorkshopSwitch(item, !on),
                    (Some(_), None) => {
                        self.flash = Some("it is not found here; ctrl+r reads again".into());
                        Action::None
                    }
                    (None, _) => {
                        self.flash =
                            Some("only what is installed switches; a pack on its page".into());
                        Action::None
                    }
                };
            }
            KeyCode::Char('o') if ctrl => view.next_sort(),
            KeyCode::Char('v') if ctrl => view.flip(FilterSwitch::Verified),
            KeyCode::Char('n') if ctrl => view.flip(FilterSwitch::Installed),
            KeyCode::Char('p') if ctrl => view.flip(FilterSwitch::Compatible),
            KeyCode::Tab => view.step_tab(true),
            KeyCode::BackTab => view.step_tab(false),
            KeyCode::Right => view.step_category(true),
            KeyCode::Left => view.step_category(false),
            KeyCode::Up | KeyCode::Down => {
                let count = view.shown().len();
                step(&mut view.selected, count, key.code == KeyCode::Down);
            }
            KeyCode::Enter => {
                let (section, pack, listing) = match view.shown().get(view.selected) {
                    Some(Row::More(section)) => (Some(*section), None, None),
                    Some(Row::Pack(pack)) => (None, Some(pack.name.clone()), None),
                    Some(Row::Listing(listing)) if listing.kind == Kind::Pack => {
                        (None, Some(listing.name.clone()), None)
                    }
                    Some(Row::Listing(listing)) => (None, None, Some((*listing).clone())),
                    None => (None, None, None),
                };
                if let Some(listing) = listing {
                    return self.ask(listing);
                }
                if let Some(section) = section {
                    view.open(section);
                }
                if let Some(name) = pack {
                    view.pack = Some(PackPage { name, selected: 0 });
                }
            }
            KeyCode::Backspace => view.backspace(),
            KeyCode::Char(c) if !ctrl && !alt && !c.is_control() => view.type_char(c),
            // Nothing matches: one Esc clears the search, the section and the switches.
            KeyCode::Esc
                if view.listings.is_some()
                    && view.shown().is_empty()
                    && (!view.landing() || view.switched()) =>
            {
                view.clear_all();
            }
            KeyCode::Esc if !view.filter.is_empty() => view.clear_search(),
            KeyCode::Esc if view.open.is_some() => view.close_section(),
            KeyCode::Esc if view.from_plugins => {
                self.panel = Some(Panel::Plugins {
                    selected: 0,
                    entry: None,
                });
            }
            KeyCode::Esc => self.panel = None,
            _ => {}
        }
        Action::None
    }

    pub(super) fn workshop_mouse(&mut self, mouse: MouseEvent) -> Action {
        let Some(Panel::Workshop(view)) = &mut self.panel else {
            return Action::None;
        };
        let code = match mouse.kind {
            MouseEventKind::ScrollUp => KeyCode::Up,
            MouseEventKind::ScrollDown => KeyCode::Down,
            // The box and a pack's page take keys only.
            MouseEventKind::Down(MouseButton::Left)
                if view.confirm.is_none() && view.pack.is_none() =>
            {
                match view.hit(mouse.row) {
                    Some(index) if index == view.selected => KeyCode::Enter,
                    Some(index) => {
                        view.selected = index;
                        return Action::None;
                    }
                    None => return Action::None,
                }
            }
            _ => return Action::None,
        };
        self.workshop_key(KeyEvent::from(code))
    }

    /// Opens the box for `listing`, or says why there is nothing to do.
    fn ask(&mut self, listing: dusk_protocol::plugin::Listing) -> Action {
        let Some(Panel::Workshop(view)) = &mut self.panel else {
            return Action::None;
        };
        if choices(&listing) == [Choice::Cancel] {
            self.flash = Some(match listing.incompatible {
                Some(why) => why.text().to_owned(),
                None => {
                    let why = listing.unfit.as_deref().unwrap_or("already installed");
                    format!("cannot install here: {why}")
                }
            });
        } else {
            let unverified = crate::app::reviewed_first(&listing);
            let review = Action::ReviewListing {
                source: listing.source.clone(),
                name: listing.name.clone(),
            };
            view.confirm = Some(Confirm {
                listing,
                focus: 0,
                review: unverified.then_some(crate::app::Reviewed::Reading),
            });
            // Nobody signed its list: its files are read and shown before the yes.
            if unverified {
                return review;
            }
        }
        Action::None
    }

    fn pack_key(&mut self, key: KeyEvent) -> Action {
        let Some(Panel::Workshop(view)) = &mut self.panel else {
            return Action::None;
        };
        let Some(page) = &view.pack else {
            return Action::None;
        };
        let here = view.pack_here(&page.name);
        let rows = here.map_or(0, |pack| pack.skills.len() + 1);
        // Row 0 is the pack's switch, then its skills.
        let switch = here.and_then(|pack| match page.selected {
            0 => Some((Switch::SkillPack(pack.name.clone()), !pack.enabled)),
            row => pack
                .skills
                .get(row - 1)
                .map(|skill| (Switch::Skill(skill.name.clone()), !skill.enabled)),
        });
        let listing = view.pack_listing(&page.name).cloned();
        match key.code {
            KeyCode::Up | KeyCode::Down => {
                if let Some(page) = &mut view.pack {
                    step(&mut page.selected, rows, key.code == KeyCode::Down);
                }
            }
            KeyCode::Enter | KeyCode::Char(' ') => {
                if let Some((switch, on)) = switch {
                    return Action::PackSwitch(switch, on);
                }
            }
            KeyCode::Char('i') => match listing {
                Some(listing) => return self.ask(listing),
                None => self.flash = Some("no source lists this pack".into()),
            },
            KeyCode::Esc => view.pack = None,
            _ => {}
        }
        Action::None
    }
}

fn confirm_key(view: &mut Workshop, key: KeyEvent) -> Action {
    let Some(confirm) = &mut view.confirm else {
        return Action::None;
    };
    let offered = choices(&confirm.listing);
    let count = offered.len();
    match key.code {
        KeyCode::Esc => view.confirm = None,
        KeyCode::Right | KeyCode::Tab => confirm.focus = (confirm.focus + 1) % count,
        KeyCode::Left | KeyCode::BackTab => confirm.focus = (confirm.focus + count - 1) % count,
        KeyCode::Enter => {
            let listing = &confirm.listing;
            let action = match offered.get(confirm.focus) {
                Some(Choice::Install | Choice::Update) => match confirm.agreed() {
                    Some(sha256) => Action::InstallPlugin(Box::new(listing.clone()), sha256),
                    // The files are not shown yet, or cannot be installed.
                    None => return Action::None,
                },
                Some(Choice::Remove) => Action::RemovePlugin(listing.name.clone()),
                Some(Choice::Cancel) | None => Action::None,
            };
            view.confirm = None;
            return action;
        }
        _ => {}
    }
    Action::None
}
