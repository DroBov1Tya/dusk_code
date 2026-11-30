//! When to suggest improving a skill (`limits.skill_nudges`). The core notices that a
//! skill in use fell short: the user corrected the agent or asked it to remember a rule
//! right after the skill was used, or the same error came back while it was in use. The
//! turn then carries one short note, said last at each of its steps, that asks the model
//! to propose a small fix once the task is done. One note per skill per chat; it stops
//! once the model takes it up.

mod signals;
#[cfg(test)]
mod tests;

use std::collections::HashSet;

pub use signals::{Signal, correction, named_skills, recent_skills};

/// The skill that edits skills; the note points to it.
pub const EVOLVE: &str = "skill-evolve";

/// Skills that write skills: a note about them would only loop.
pub fn is_editor(name: &str) -> bool {
    name == EVOLVE || name == "skill-creator"
}

/// Whether the agent may edit the skill: the user's own, or a built-in or store one that
/// a release or the store would replace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Editable {
    Own,
    Replaced,
}

/// The note due in a turn.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Due {
    turn: String,
    skill: String,
    note: String,
}

/// Kept per chat for as long as its agent runs.
#[derive(Debug, Default)]
pub struct Nudges {
    /// Skills a note was given for in this chat; each gets one.
    given: HashSet<String>,
    due: Option<Due>,
    /// Skills in use in the turn at hand, newest first: those the work before it loaded,
    /// then those it loads.
    in_use: Vec<String>,
}

impl Nudges {
    /// A turn starts: `recent` are the skills the work before it loaded, newest first.
    pub fn begin(&mut self, turn: &str, recent: Vec<String>) {
        if self.due.as_ref().is_some_and(|due| due.turn != turn) {
            self.due = None;
        }
        self.in_use = recent;
    }

    /// The model loaded `skill` in this turn.
    pub fn use_skill(&mut self, skill: &str) {
        self.in_use.retain(|known| known != skill);
        self.in_use.insert(0, skill.to_owned());
    }

    /// The skills in use, newest first.
    pub fn in_use(&self) -> Vec<String> {
        self.in_use.clone()
    }

    /// Whether a note about `skill` may still be given in this chat.
    pub fn may_raise(&self, skill: &str) -> bool {
        !is_editor(skill) && !self.given.contains(skill)
    }

    /// Makes a note about `skill` due for the rest of `turn`. Refused when the chat had
    /// one for that skill, or the turn has one already: one at a time is enough.
    pub fn raise(&mut self, turn: &str, skill: &str, signal: Signal, editable: Editable) -> bool {
        let busy = self.due.as_ref().is_some_and(|due| due.turn == turn);
        if busy || !self.may_raise(skill) {
            return false;
        }
        self.given.insert(skill.to_owned());
        self.due = Some(Due {
            turn: turn.to_owned(),
            skill: skill.to_owned(),
            note: note(skill, signal, editable),
        });
        true
    }

    /// The note for a step of `turn`, while one is due.
    pub fn note(&self, turn: &str) -> Option<String> {
        self.due
            .as_ref()
            .filter(|due| due.turn == turn)
            .map(|due| due.note.clone())
    }

    /// The model took the note up (it loaded skill-evolve or changed a skill), or the
    /// turn ended: nothing more is said.
    pub fn settle(&mut self) {
        self.due = None;
    }

    /// A change to `skill` made in this chat counts as its note: none is given after.
    pub fn mark_given(&mut self, skill: &str) {
        self.given.insert(skill.to_owned());
    }

    /// The skill the due note is about.
    #[cfg(test)]
    pub fn due_skill(&self, turn: &str) -> Option<&str> {
        self.due
            .as_ref()
            .filter(|due| due.turn == turn)
            .map(|due| due.skill.as_str())
    }
}

/// The note itself: why, and what to do once the task is done.
fn note(skill: &str, signal: Signal, editable: Editable) -> String {
    let why = match signal {
        Signal::Corrected => format!("The user corrected you right after skill {skill} was used."),
        Signal::Remember => {
            format!("The user asked you to remember a rule right after skill {skill} was used.")
        }
        Signal::RepeatedError(count) => {
            format!("The same error came back {count} times while skill {skill} was in use.")
        }
    };
    let what = match editable {
        Editable::Own => format!(
            "load {EVOLVE} and make the smallest edit to {skill}; the user sees the diff and \
             can undo it"
        ),
        Editable::Replaced => format!(
            "do not edit it, an update replaces it: end your answer with one line, \
             \"Skill {skill} could say: ...\""
        ),
    };
    format!(
        "[skill check] {why} Not now: finish the task first. Then, if {skill} misses this or \
         says it wrongly, {what}. If it is fine, say nothing about it."
    )
}
