//! The skill check of a chat (`limits.skill_nudges`): the signals a turn gives, and the
//! note its steps carry while one is due. See `runtime::agent::skill_nudge`.

use crate::catalog::graph::{Graph, SKILL_FILE};
use crate::catalog::skills::{builtin_dir, is_builtin};
use crate::plugins::store::origin::Origins;
use crate::runtime::agent::agent::Agent;
use crate::runtime::agent::skill_nudge::{
    EVOLVE, Editable, Signal, correction, named_skills, recent_skills,
};
use crate::runtime::thread::Conversation;
use crate::state::MessageRole;

impl Agent {
    /// At a turn's start: the skills the work before used are still in use, and the
    /// user's new words may correct that work or state a rule in its domain.
    pub(in crate::runtime::agent::agent) async fn begin_skill_check(
        &self,
        conversation: &Conversation,
        turn_id: &str,
    ) {
        let newest = conversation
            .messages
            .iter()
            .rev()
            .filter(|message| message.sequence > conversation.answered_through)
            .find(|message| {
                message.role == MessageRole::User
                    && message.from_thread_id.is_none()
                    && message.from_job_id.is_none()
            });
        let before = newest.map_or(conversation.answered_through + 1, |m| m.sequence);
        let recent = recent_skills(&conversation.messages, before);
        self.skill_nudge.lock().begin(turn_id, recent.clone());
        let Some(newest) = newest else {
            return;
        };
        let Some(signal) = correction(&newest.content) else {
            return;
        };
        let mut skills = named_skills(&conversation.messages, &newest.content);
        skills.extend(recent);
        self.raise_nudge(turn_id, skills, signal).await;
    }

    /// After a call that ended a loop: the skill in use should perhaps have prevented it.
    pub(in crate::runtime::agent::agent) async fn notice_repeat(&self, turn_id: &str, count: u32) {
        let skills = self.skill_nudge.lock().in_use();
        self.raise_nudge(turn_id, skills, Signal::RepeatedError(count))
            .await;
    }

    /// A skill the model loaded is in use from now on; loading skill-evolve takes the
    /// note up.
    pub(in crate::runtime::agent::agent) fn skill_loaded(&self, skill: &str) {
        let mut nudges = self.skill_nudge.lock();
        if skill == EVOLVE {
            nudges.settle();
        } else {
            nudges.use_skill(skill);
        }
    }

    /// A skill changed in this chat: its note, if due, is taken up, and none comes later.
    pub(in crate::runtime::agent::agent) fn skill_changed(&self, skill: &str) {
        let mut nudges = self.skill_nudge.lock();
        nudges.mark_given(skill);
        nudges.settle();
    }

    /// The note for a step of `turn_id`, while one is due.
    pub(in crate::runtime::agent::agent) fn skill_note(&self, turn_id: &str) -> Option<String> {
        self.skill_nudge.lock().note(turn_id)
    }

    /// Makes a note due for the first of `skills` that may get one.
    async fn raise_nudge(&self, turn_id: &str, skills: Vec<String>, signal: Signal) {
        // Only a chat has a user to correct it; a subagent reports to its asker.
        if self.depth > 0 || !self.config.current().limits().skill_nudges {
            return;
        }
        if !skills
            .iter()
            .any(|skill| self.skill_nudge.lock().may_raise(skill))
        {
            return;
        }
        let Some(directory) = self.skill_watch.skills_dir().map(ToOwned::to_owned) else {
            return;
        };
        // A change the chat made to a skill already counts as its note, also after a
        // restart.
        let changed = match self.skill_state.skill_changes(&self.thread_id).await {
            Ok(changes) => changes,
            Err(error) => {
                tracing::warn!("cannot read the chat's skill changes: {error:#}");
                return;
            }
        };
        let candidates: Vec<String> = {
            let mut nudges = self.skill_nudge.lock();
            for change in &changed {
                nudges.mark_given(&change.skill);
            }
            skills
                .into_iter()
                .filter(|skill| nudges.may_raise(skill))
                .collect()
        };
        if candidates.is_empty() {
            return;
        }
        let config = self.config_now().await;
        let found = tokio::task::spawn_blocking(move || {
            let graph = Graph::load(&directory, SKILL_FILE);
            let builtin = builtin_dir();
            let builtin = builtin.as_deref();
            // The note points to skill-evolve; without it there is nothing to propose with.
            if graph.get(EVOLVE).is_none() || !config.skill_enabled_in(EVOLVE, builtin) {
                return None;
            }
            let origins = Origins::beside(&directory);
            candidates.into_iter().find_map(|name| {
                let skill = graph.get(&name)?;
                // A third party's skill is data; it never leads to an edit.
                if !config.skill_enabled_in(&name, builtin)
                    || origins.unverified("skills", &name).is_some()
                {
                    return None;
                }
                let replaced = is_builtin(&name, builtin) || skill.source.is_some();
                let editable = match replaced {
                    true => Editable::Replaced,
                    false => Editable::Own,
                };
                Some((name, editable))
            })
        })
        .await;
        let Ok(Some((skill, editable))) = found else {
            return;
        };
        let raised = self
            .skill_nudge
            .lock()
            .raise(turn_id, &skill, signal, editable);
        if raised {
            tracing::info!(
                "thread {} turn {turn_id}: skill check for {skill} ({signal:?})",
                self.thread_id
            );
        }
    }
}
