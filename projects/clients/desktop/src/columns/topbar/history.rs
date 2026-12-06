//! Back and forward through the places the user went: the page, the chat shown, the
//! settings page. A place is recorded when it changes, whatever changed it.

use std::time::Instant;

use crate::{
    pages::settings::SettingsPage,
    workspace::{Center, Workspace},
};

/// How many places back are kept.
const DEPTH: usize = 50;

#[derive(Clone, PartialEq)]
pub struct Place {
    center: Center,
    shown: Option<String>,
    settings: SettingsPage,
}

impl Place {
    fn visible_change(&self, next: &Self) -> bool {
        self.center != next.center
            || (next.center == Center::Chat && self.shown != next.shown)
            || (next.center == Center::Settings && self.settings != next.settings)
    }
}

#[derive(Default)]
pub struct History {
    back: Vec<Place>,
    forward: Vec<Place>,
    current: Option<Place>,
    navigation: u64,
    pub entered_at: Option<Instant>,
}

impl History {
    pub fn navigation(&self) -> u64 {
        self.navigation
    }

    pub fn moved(&mut self) {
        self.navigation = self.navigation.wrapping_add(1);
    }

    pub fn can_go_back(&self) -> bool {
        !self.back.is_empty()
    }

    pub fn can_go_forward(&self) -> bool {
        !self.forward.is_empty()
    }

    /// The page shown last before the window went to `center`.
    pub fn last_away_from(&self, center: Center) -> Option<Center> {
        self.back
            .iter()
            .rev()
            .map(|place| place.center)
            .find(|shown| *shown != center)
    }

    /// Notes where the window is; a new place ends the way forward.
    fn record(&mut self, place: Place) {
        match self.current.replace(place.clone()) {
            Some(previous) if previous != place => {
                if previous.visible_change(&place) {
                    self.entered_at = Some(Instant::now());
                }
                self.moved();
                self.back.push(previous);
                if self.back.len() > DEPTH {
                    self.back.remove(0);
                }
                self.forward.clear();
            }
            _ => {}
        }
    }

    fn step(&mut self, back: bool) -> Option<Place> {
        let (from, to) = if back {
            (&mut self.back, &mut self.forward)
        } else {
            (&mut self.forward, &mut self.back)
        };
        let place = from.pop()?;
        self.navigation = self.navigation.wrapping_add(1);
        if let Some(current) = self.current.replace(place.clone()) {
            if current.visible_change(&place) {
                self.entered_at = Some(Instant::now());
            }
            to.push(current);
        }
        Some(place)
    }
}

impl Workspace {
    fn place(&self) -> Place {
        Place {
            center: self.center,
            shown: self.shown.clone(),
            settings: self.settings_page,
        }
    }

    /// Called on every draw, so every way of moving is caught in one place.
    pub fn record_place(&mut self) {
        if self.history.current.as_ref().is_some_and(|place| {
            place.center == self.center
                && place.shown == self.shown
                && place.settings == self.settings_page
        }) {
            return;
        }
        let place = self.place();
        self.history.record(place);
    }

    pub fn go(&mut self, back: bool, cx: &mut gpui_kit::Context<Self>) {
        let Some(place) = self.history.step(back) else {
            return;
        };
        self.settings_page = place.settings;
        if place.center == Center::Settings {
            self.load_page(place.settings, cx);
        }
        if place.shown != self.shown {
            match &place.shown {
                Some(thread_id) => self.open_chat(thread_id, cx),
                None => {
                    self.drafts.new_chat();
                    self.shown = None;
                    self.access_next = None;
                }
            }
        }
        self.center = place.center;
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(center: Center) -> Place {
        Place {
            center,
            shown: None,
            settings: SettingsPage::Appearance,
        }
    }

    #[test]
    fn only_a_change_to_the_visible_page_starts_its_entrance() {
        let mut history = History::default();
        let mut thread = at(Center::Chat);
        history.record(thread.clone());
        assert!(history.entered_at.is_none());
        thread.shown = Some("first".into());
        history.record(thread.clone());
        let entered = history.entered_at.unwrap();
        history.record(thread.clone());
        assert_eq!(history.entered_at, Some(entered));

        let mut settings = at(Center::Settings);
        history.record(settings.clone());
        history.entered_at = None;
        settings.shown = Some("background-chat".into());
        history.record(settings);
        assert!(history.entered_at.is_none());
        history.step(true);
        assert!(history.entered_at.is_none());
        assert!(history.step(true) == Some(thread));
        assert!(history.entered_at.is_some());
    }

    #[test]
    fn back_and_forward_walk_the_places_and_a_new_one_ends_the_way_forward() {
        let mut history = History::default();
        for center in [Center::Chat, Center::Settings, Center::Artifacts] {
            history.record(at(center));
        }
        assert!(history.step(true) == Some(at(Center::Settings)));
        assert!(history.step(true) == Some(at(Center::Chat)));
        assert!(history.step(true).is_none());
        assert!(history.step(false) == Some(at(Center::Settings)));
        history.record(at(Center::Schedules));
        assert!(!history.can_go_forward());
        assert!(history.step(true) == Some(at(Center::Settings)));
    }
}
