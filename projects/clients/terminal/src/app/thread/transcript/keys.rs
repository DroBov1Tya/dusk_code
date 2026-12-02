//! API keys and tokens in the chat, drawn hidden as their first characters and dots. An
//! entry is drawn from a copy with its keys hidden, so every widget that draws it shows
//! the same, and the entry itself keeps the real text for copy and edit. The user reveals
//! the keys of one message at a time; that lives here only, so a chat opened again hides
//! them all.

use std::borrow::Cow;

use dusk_protocol::{
    system::now_ms,
    text::{find_keys, mask_keys, show_keys},
};

use super::{Entry, Transcript, next_stamp};

/// `text` as a list, preview or title draws it: its keys hidden while the setting `hide`
/// is on. Nothing there reveals a key; the chat itself does.
pub fn keys_hidden(hide: bool, text: &str) -> Cow<'_, str> {
    match hide {
        true => mask_keys(text),
        false => Cow::Borrowed(text),
    }
}

impl Transcript {
    /// Follows the setting; a change draws every entry again.
    pub fn set_hide_keys(&mut self, hide: bool) {
        if self.keys_shown == !hide {
            return;
        }
        self.keys_shown = !hide;
        for stamp in &mut self.stamps {
            *stamp = next_stamp();
        }
    }

    /// Whether the entry at `index` holds a key the setting hides.
    pub fn has_keys(&self, index: usize) -> bool {
        !self.keys_shown
            && self
                .entries
                .get(index)
                .is_some_and(|entry| texts(entry).iter().any(|text| !find_keys(text).is_empty()))
    }

    /// Reveals the keys of the entry at `index`, or hides them again; false when it has
    /// none to hide.
    pub fn toggle_keys(&mut self, index: usize) -> bool {
        if !self.has_keys(index) {
            return false;
        }
        let Some(key) = self.keys.get(index) else {
            return false;
        };
        if !self.revealed.remove(key) {
            self.revealed.insert(*key);
        }
        self.stamps[index] = next_stamp();
        true
    }

    /// The entry at `index` as drawn: a copy with its keys hidden, or none when it is
    /// drawn as it is. The answer still being written holds back a key it is in the
    /// middle of, so the key never shows whole for a frame.
    pub fn shown(&self, index: usize) -> Option<Entry> {
        let entry = self.entries.get(index)?;
        let revealed = self
            .keys
            .get(index)
            .is_some_and(|key| self.revealed.contains(key));
        if self.keys_shown || revealed {
            return None;
        }
        let growing = index + 1 == self.entries.len() && self.work(now_ms()).is_some();
        let hides = |text: &str| match growing {
            true => !show_keys(text, true, |_| false).keys.is_empty(),
            false => !find_keys(text).is_empty(),
        };
        if !texts(entry).iter().any(|text| hides(text)) {
            return None;
        }
        let mut copy = entry.clone();
        for text in texts_mut(&mut copy) {
            let shown = show_keys(text, growing, |_| false);
            if !shown.keys.is_empty() {
                *text = shown.text;
            }
        }
        Some(copy)
    }
}

/// The texts of an entry that come from the user, the model or a tool. Blocks, Workshop
/// cards and run cards are the agent's structured output and are drawn as they are.
fn texts(entry: &Entry) -> Vec<&str> {
    match entry {
        Entry::User { text, answered, .. } => std::iter::once(text.as_str())
            .chain(answered.iter().flat_map(|answer| {
                [answer.question.as_str(), answer.own.as_str()]
                    .into_iter()
                    .chain(answer.options.iter().map(|(option, _)| option.as_str()))
            }))
            .collect(),
        Entry::Answer(text)
        | Entry::Reasoning { text, .. }
        | Entry::Summary { text, .. }
        | Entry::FromAgent { text, .. }
        | Entry::Notice { text, .. } => vec![text],
        Entry::Job { result, .. } => vec![&result.output],
        Entry::Goal { evaluation, .. } => vec![&evaluation.reason],
        Entry::Tool { tool, .. } => vec![&tool.detail, &tool.arguments, &tool.output],
        Entry::Command(run) => {
            let mut texts = vec![run.command.as_str()];
            if let Some(Ok(output) | Err(output)) = &run.result {
                texts.push(output);
            }
            texts
        }
        Entry::Proposal { proposal, .. } => vec![&proposal.title, &proposal.brief],
        Entry::Activity { .. }
        | Entry::Skill { .. }
        | Entry::Block(_)
        | Entry::Suggestion(_)
        | Entry::Run { .. } => Vec::new(),
    }
}

/// The same texts as `texts`, to replace.
fn texts_mut(entry: &mut Entry) -> Vec<&mut String> {
    match entry {
        Entry::User { text, answered, .. } => std::iter::once(text)
            .chain(answered.iter_mut().flat_map(|answer| {
                [&mut answer.question, &mut answer.own]
                    .into_iter()
                    .chain(answer.options.iter_mut().map(|(option, _)| option))
            }))
            .collect(),
        Entry::Answer(text)
        | Entry::Reasoning { text, .. }
        | Entry::Summary { text, .. }
        | Entry::FromAgent { text, .. }
        | Entry::Notice { text, .. } => vec![text],
        Entry::Job { result, .. } => vec![&mut result.output],
        Entry::Goal { evaluation, .. } => vec![&mut evaluation.reason],
        Entry::Tool { tool, .. } => vec![&mut tool.detail, &mut tool.arguments, &mut tool.output],
        Entry::Command(run) => {
            let mut texts = vec![&mut run.command];
            if let Some(Ok(output) | Err(output)) = &mut run.result {
                texts.push(output);
            }
            texts
        }
        Entry::Proposal { proposal, .. } => vec![&mut proposal.title, &mut proposal.brief],
        Entry::Activity { .. }
        | Entry::Skill { .. }
        | Entry::Block(_)
        | Entry::Suggestion(_)
        | Entry::Run { .. } => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dusk_protocol::text::KEY_DOTS;

    const KEY: &str = "s\x6b-proj-AbCdEfGhIjKlMnOpQrStUvWxYz0123456789";

    fn chat(text: &str) -> Transcript {
        let mut transcript = Transcript::default();
        transcript.add_user(text);
        transcript
    }

    fn drawn(transcript: &Transcript) -> String {
        let shown = transcript.shown(0);
        match shown.as_ref().unwrap_or(&transcript.entries[0]) {
            Entry::User { text, .. } => text.clone(),
            _ => String::new(),
        }
    }

    #[test]
    fn a_key_is_drawn_hidden_and_copied_whole() {
        let transcript = chat(&format!("my key is {KEY} ok"));
        let shown = drawn(&transcript);
        assert!(shown.contains(KEY_DOTS));
        assert!(!shown.contains(KEY));
        assert!(transcript.text(0).is_some_and(|text| text.contains(KEY)));
    }

    #[test]
    fn a_revealed_message_and_the_setting_off_draw_the_key() {
        let mut transcript = chat(KEY);
        assert!(transcript.toggle_keys(0));
        assert!(drawn(&transcript).contains(KEY));
        assert!(transcript.toggle_keys(0));
        assert!(!drawn(&transcript).contains(KEY));
        transcript.set_hide_keys(false);
        assert!(drawn(&transcript).contains(KEY));
        assert!(!transcript.has_keys(0));
    }

    #[test]
    fn a_message_without_keys_is_drawn_as_it_is() {
        let mut transcript = chat("nothing secret here");
        assert!(transcript.shown(0).is_none());
        assert!(!transcript.toggle_keys(0));
    }
}
