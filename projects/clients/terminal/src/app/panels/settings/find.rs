//! Search in the settings, and the rows that differ from the default: where each shared
//! row stands in this app's lists, the hits on what is typed, and what a reset asks.

use super::types::SettingCategory;
use super::view::SettingsView;
use crate::app::{Action, Input};
use dusk_protocol::config::{ApprovalPolicy, SearchHit, SettingRow, search};

/// Where a shared row stands here: its category and its index in the list.
///
/// Rows that cannot apply to a terminal stand nowhere, so search leaves them out: the
/// sky and the mist (the header glow and the rising mist are the desktop's; the idle
/// screen is this app's), the fireflies over the message box, the diffs drawn under the
/// steps (this app always draws them), and the interface size, code size and interface
/// font (a terminal's text is the terminal's own).
pub fn place(row: SettingRow) -> Option<(SettingCategory, usize)> {
    use super::pages::chat::{AUTO_COMPACT_ROW, COMPACT_AT_ROW, ECONOMY_START, MODE_ROW};
    use super::pages::keys::HIDE_KEYS_ROW;
    use super::view::{
        ARBITER_MODEL_ROW, ARBITER_PROMPT_ROW, BY_NAME_ROW, CONTEXT_ROW, EFFORT_ROW, MODEL_ROW,
        TIER_ROW,
    };
    use SettingCategory as C;
    use SettingRow as R;
    Some(match row {
        R::Model => (C::Models, MODEL_ROW),
        R::Effort => (C::Models, EFFORT_ROW),
        R::ContextWindow => (C::Models, CONTEXT_ROW),
        R::ModelByName => (C::Models, BY_NAME_ROW),
        R::StrongModel => (C::Models, TIER_ROW),
        R::DefaultModel => (C::Models, TIER_ROW + 1),
        R::WeakModel => (C::Models, TIER_ROW + 2),
        R::Mode => (C::Chat, MODE_ROW),
        R::AutoCompact => (C::Chat, AUTO_COMPACT_ROW),
        R::CompactAt => (C::Chat, COMPACT_AT_ROW),
        R::DropOldOutputs => (C::Chat, ECONOMY_START),
        R::DropKeepTurns => (C::Chat, ECONOMY_START + 1),
        R::StubResults => (C::Chat, ECONOMY_START + 2),
        R::ShapeOutput => (C::Chat, ECONOMY_START + 3),
        R::CompactEarly => (C::Chat, ECONOMY_START + 4),
        R::StablePrefix => (C::Chat, ECONOMY_START + 5),
        R::Approvals => (C::Access, 0),
        R::ArbiterModel => (C::Access, ARBITER_MODEL_ROW),
        R::ArbiterPrompt => (C::Access, ARBITER_PROMPT_ROW),
        R::ServeChats => (C::WebAccess, 0),
        R::OtherDevices => (C::WebAccess, 1),
        R::HideKeys => (C::Secrets, HIDE_KEYS_ROW),
        R::AgentsAtOnce => (C::Limits, 0),
        R::ModelTimeout => (C::Limits, 1),
        R::Attempts => (C::Limits, 2),
        R::Teams => (C::Limits, 3),
        R::TeamAtOnce => (C::Limits, 4),
        R::WaitForProvider => (C::Limits, 5),
        R::ResumeWithin => (C::Limits, 6),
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
        R::KeepReasoning => (C::Advanced, 1),
        R::RecordChanges => (C::Advanced, 2),
        // The terminal rings its bell and opens no editor.
        R::NotificationSound
        | R::OpenFilesWith
        | R::PlanText
        | R::Sky
        | R::Mist
        | R::Fireflies
        | R::ReduceMotion
        | R::EditDiffs
        | R::AnswerTime
        | R::MessageTime
        | R::ComposerGlow
        | R::LinkPreviews
        | R::TimeFormat
        | R::InterfaceSize
        | R::CodeSize
        | R::InterfaceFont => {
            return None;
        }
    })
}

/// The row a reset on this line of a list removes. The approval modes are one setting
/// over four lines, so none of them is marked; the category resets it.
pub fn row_at(category: SettingCategory, index: usize) -> Option<SettingRow> {
    if category == SettingCategory::Access && index < ApprovalPolicy::ALL.len() {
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Every row that applies to a terminal is placed, on the page the protocol puts it,
    /// and no two rows share a line.
    #[test]
    fn every_terminal_row_has_its_place() {
        let mut seen = Vec::new();
        for row in SettingRow::ALL {
            let Some((category, index)) = place(row) else {
                continue;
            };
            assert_eq!(category.page(), row.page(), "{row:?}");
            assert!(!seen.contains(&(category, index)), "{row:?}");
            seen.push((category, index));
        }
        let unplaced = SettingRow::ALL
            .into_iter()
            .filter(|row| place(*row).is_none())
            .count();
        assert_eq!(unplaced, 16);
    }

    /// `/settings access` opens the approvals, not the web access page whose name only
    /// holds the word; a prefix of a page's name opens it too.
    #[test]
    fn a_page_name_wins_over_a_word_in_another() {
        let mut view = crate::app::panels::settings::tests::view();
        view.find("access");
        assert_eq!(view.category, Some(SettingCategory::Access));
        view.find("notif");
        assert_eq!(view.category, Some(SettingCategory::Notifications));
    }

    /// The chat page's rows are found by search and open on their line.
    #[test]
    fn chat_hits_open_the_chat_page() {
        let mut view = crate::app::panels::settings::tests::view();
        view.find("compact between");
        assert_eq!(view.category, Some(SettingCategory::Chat));
        assert_eq!(view.selected, place(SettingRow::CompactEarly).unwrap().1);
    }
}
