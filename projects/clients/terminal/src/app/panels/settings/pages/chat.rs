//! The chat page: the mode, when a chat compacts, and the switches that keep its context
//! small (the economy), as the desktop's Chat page has them.

use super::super::SwitchKind;
use super::super::view::{SettingsView, turn};
use crate::app::Action;
use dusk_protocol::{
    client::Saver,
    config::bounds::{MAX_DROP_KEEP_TURNS, MIN_DROP_KEEP_TURNS},
    thread::{MAX_AUTO_COMPACT_PERCENT, MIN_AUTO_COMPACT_PERCENT},
};

pub const MODE_ROW: usize = 0;
pub const AUTO_COMPACT_ROW: usize = 1;
pub const COMPACT_AT_ROW: usize = 2;
/// The rows from here on keep a chat's context small, in this order; the one without a
/// switch is the turns kept whole.
pub const ECONOMY_START: usize = 3;
pub const ECONOMY: [Option<Saver>; 6] = [
    Some(Saver::DropOldOutputs),
    None,
    Some(Saver::StubResults),
    Some(Saver::ShapeOutput),
    Some(Saver::CompactEarly),
    Some(Saver::StablePrefix),
];
const ECONOMY_TURNS: usize = ECONOMY_START + 1;
pub const CHAT_ROWS: usize = ECONOMY_START + ECONOMY.len();

/// What a saver is called where it is switched.
fn saver_name(saver: Saver) -> &'static str {
    match saver {
        Saver::DropOldOutputs => "dropping old tool outputs",
        Saver::StubResults => "putting away long results",
        Saver::ShapeOutput => "trimming command output",
        Saver::CompactEarly => "compacting between turns",
        Saver::StablePrefix => "fixed tool descriptions",
    }
}

impl SettingsView {
    /// What left or right asks on the selected row of the chat page.
    pub(in crate::app::panels::settings) fn chat_action(&self, more: bool) -> Action {
        let step = |value: u32, floor: u32, ceil: u32| match more {
            true => (value + 1).min(ceil),
            false => value.saturating_sub(1).max(floor),
        };
        match self.selected {
            AUTO_COMPACT_ROW => turn(
                SwitchKind::AutoCompact,
                "auto-compaction",
                self.auto_compact,
                more,
            ),
            // The share means nothing while auto-compaction is off.
            COMPACT_AT_ROW if !self.auto_compact => Action::None,
            COMPACT_AT_ROW => {
                let (min, max) = (
                    MIN_AUTO_COMPACT_PERCENT as u32,
                    MAX_AUTO_COMPACT_PERCENT as u32,
                );
                let percent = step(self.auto_compact_percent as u32, min, max);
                Action::SetAutoCompactPercent(percent.into())
            }
            ECONOMY_TURNS => Action::SetDropKeepTurns(step(
                self.drop_keep_turns,
                MIN_DROP_KEEP_TURNS,
                MAX_DROP_KEEP_TURNS,
            )),
            row => match self.saver(row) {
                Some((saver, on)) => turn(SwitchKind::Saver(saver), saver_name(saver), on, more),
                None => Action::None,
            },
        }
    }

    /// What switching a row of the chat page asks; the mode row opens its picker instead.
    pub(in crate::app::panels::settings) fn chat_switch(&self, row: usize) -> Option<Action> {
        let (kind, name, on) = match row {
            AUTO_COMPACT_ROW => (
                SwitchKind::AutoCompact,
                "auto-compaction".to_owned(),
                self.auto_compact,
            ),
            row => {
                let (saver, on) = self.saver(row)?;
                (SwitchKind::Saver(saver), saver_name(saver).to_owned(), on)
            }
        };
        Some(Action::Switch {
            kind,
            name,
            on: !on,
        })
    }

    /// The saver switch on a row of the chat page, and whether it is on.
    fn saver(&self, row: usize) -> Option<(Saver, bool)> {
        let saver = *ECONOMY.get(row.checked_sub(ECONOMY_START)?)?.as_ref()?;
        let on = match saver {
            Saver::DropOldOutputs => self.drop_old_outputs,
            Saver::StubResults => self.stub_results,
            Saver::ShapeOutput => self.shape_output,
            Saver::CompactEarly => self.compact_early,
            Saver::StablePrefix => self.stable_prefix,
        };
        Some((saver, on))
    }
}
