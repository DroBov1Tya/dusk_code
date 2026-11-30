//! Search in the settings, and the rows that differ from the default: where each shared
//! row stands in this app's lists, the hits on what is typed, and what a reset asks.

use super::types::SettingCategory;
use super::view::SettingsView;
use crate::app::{Action, Input};
use dusk_protocol::config::{SearchHit, SettingRow, search};

/// Where a shared row stands here: its category and its index in the list. Rows this app
/// has elsewhere, such as the subagent models under `/tier`, stand nowhere.
pub fn place(row: SettingRow) -> Option<(SettingCategory, usize)> {
    use SettingCategory as C;
    use SettingRow as R;
    Some(match row {
        R::ContextWindow => (C::Models, 0),
        R::Effort => (C::Models, 6),
        R::Model => (C::Models, 7),
        R::Approvals => (C::Access, 0),
        R::AgentsAtOnce => (C::Limits, 0),
        R::ModelTimeout => (C::Limits, 1),
        R::Attempts => (C::Limits, 2),
        R::AutoCompact => (C::Limits, 3),
        R::CompactAt => (C::Limits, 4),
        R::Teams => (C::Limits, 5),
        R::TeamAtOnce => (C::Limits, 6),
        R::WaitForProvider => (C::Limits, 7),
        R::ResumeWithin => (C::Limits, 8),
        R::DropOldOutputs => (C::Limits, 9),
        R::DropKeepTurns => (C::Limits, 10),
        R::StubResults => (C::Limits, 11),
        R::ShapeOutput => (C::Limits, 12),
        R::CompactEarly => (C::Limits, 13),
        R::StablePrefix => (C::Limits, 14),
        R::Memory => (C::Personalize, 0),
        R::MemorySize => (C::Personalize, 1),
        R::WorkHistory => (C::Personalize, 2),
        R::WorkHistorySize => (C::Personalize, 3),
        R::SkillNudges => (C::Personalize, 4),
        R::BranchPrefix => (C::VersionControl, 0),
        R::IdleMinutes => (C::Appearance, 0),
        R::Theme => (C::Appearance, 1),
        R::Notifications => (C::Notifications, 0),
        R::Sound => (C::Notifications, 1),
        R::DevBuilds => (C::Updates, 0),
        R::LogFiles => (C::Advanced, 0),
        R::Traces => (C::Advanced, 1),
        R::KeepReasoning => (C::Advanced, 2),
        R::RecordChanges => (C::Advanced, 3),
        _ => return None,
    })
}

/// The row a reset on this line of a list removes. The approval modes are one setting
/// over four lines, so none of them is marked; the category resets it.
pub fn row_at(category: SettingCategory, index: usize) -> Option<SettingRow> {
    if category == SettingCategory::Access {
        return None;
    }
    SettingRow::ALL
        .into_iter()
        .find(|row| place(*row) == Some((category, index)))
}

fn category_of(page: dusk_protocol::config::SettingsPage) -> Option<SettingCategory> {
    SettingCategory::ALL
        .into_iter()
        .find(|category| category.page() == page)
}

impl SettingsView {
    /// The hits on what is typed in the search, on what this app shows.
    pub fn hits(&self) -> Vec<SearchHit> {
        let Some(input) = &self.search else {
            return Vec::new();
        };
        search(&input.text)
            .into_iter()
            .filter(|hit| match hit {
                SearchHit::Page(page) => category_of(*page).is_some(),
                SearchHit::Row(row) => place(*row).is_some(),
            })
            .collect()
    }

    /// Opens the search, with `text` in it.
    pub fn open_search(&mut self, text: &str) {
        let mut input = Input::default();
        input.set(text.to_owned());
        self.search = Some(input);
        self.selected = 0;
        self.top = 0;
    }

    /// Opens what a hit points at: a category, or the row selected in it.
    pub fn open_hit(&mut self, hit: SearchHit) {
        let (category, row) = match hit {
            SearchHit::Page(page) => (category_of(page), 0),
            SearchHit::Row(row) => match place(row) {
                Some((category, index)) => (Some(category), index),
                None => (None, 0),
            },
        };
        let Some(category) = category else {
            return;
        };
        self.search = None;
        self.category = Some(category);
        self.selected = row;
        self.top = 0;
    }

    /// `/settings <text>`: opens the first hit, or the search with the text when none.
    pub fn find(&mut self, text: &str) {
        self.open_search(text);
        if let Some(hit) = self.hits().first().copied() {
            self.open_hit(hit);
        }
    }

    /// Whether the row's value differs from the default.
    pub fn changed(&self, row: SettingRow) -> bool {
        row.key()
            .is_some_and(|key| self.changed.iter().any(|changed| changed == key))
    }

    /// Whether the line at `index` of the open category holds a changed value.
    pub fn marked(&self, index: usize) -> bool {
        self.search.is_none()
            && self
                .category
                .and_then(|category| row_at(category, index))
                .is_some_and(|row| self.changed(row))
    }

    /// The selected row back to its default, when it differs.
    pub fn reset_row(&self) -> Action {
        let key = self
            .category
            .and_then(|category| row_at(category, self.selected))
            .filter(|row| self.changed(*row))
            .and_then(SettingRow::key);
        match key {
            Some(key) => Action::ResetSettings(vec![key.to_owned()]),
            None => Action::None,
        }
    }

    /// The keys of the changed rows in this category, which its reset removes.
    pub fn changed_here(&self) -> Vec<String> {
        let Some(category) = self.category else {
            return Vec::new();
        };
        SettingRow::ALL
            .into_iter()
            .filter(|row| place(*row).is_some_and(|(at, _)| at == category))
            .filter(|row| self.changed(*row))
            .filter_map(SettingRow::key)
            .map(str::to_owned)
            .collect()
    }
}
