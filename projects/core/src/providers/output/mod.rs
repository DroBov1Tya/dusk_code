//! What the model sends back. Every provider turns its stream into `ModelEvent`s;
//! `ModelOutput` assembles them into text, reasoning and tool calls. Some servers leave
//! reasoning and calls in the text: `inline_tags` and `text_calls` take them out.

pub mod inline_tags;
pub mod text_calls;

use std::collections::HashSet;

use anyhow::{Context, Result, bail, ensure};
use serde_json::Value;
use uuid::Uuid;

use super::errors::{OutputLimit, ProviderError, ProviderErrorKind};
use crate::BoxFuture;

pub use dusk_protocol::model::{FinishReason, ModelEvent, ToolCall, Usage};

/// Bounds memory for a provider that never finishes; every kind of output counts.
const MAX_OUTPUT_BYTES: usize = 8 * 1024 * 1024;

/// A streamed model response.
pub trait ChatStream: Send {
    /// Returns `None` once the response has ended; an error ends the stream.
    fn next_event(&mut self) -> BoxFuture<'_, Option<ModelEvent>>;
}

/// The response assembled so far. It stays usable when the stream stops early.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct ModelOutput {
    pub text: String,
    pub reasoning: String,
    pub usage: Option<Usage>,
    calls: Vec<PendingCall>,
    finish: Option<FinishReason>,
    size: usize,
}

#[derive(Debug, PartialEq, Eq)]
struct PendingCall {
    id: String,
    name: String,
    arguments: String,
}

impl ModelOutput {
    /// Whether the model wrote any of its answer or a tool call; reasoning alone is not.
    pub fn answered(&self) -> bool {
        !self.text.trim().is_empty() || !self.calls.is_empty()
    }

    pub fn apply(&mut self, event: &ModelEvent) -> Result<()> {
        match event {
            ModelEvent::Reasoning(text) => self.grow(text, |output| &mut output.reasoning)?,
            ModelEvent::Text(text) => self.grow(text, |output| &mut output.text)?,
            ModelEvent::ToolCall { index, id, name } => {
                ensure!(
                    *index as usize == self.calls.len(),
                    "tool calls arrived out of order"
                );
                ensure!(!name.trim().is_empty(), "tool call has no name");
                self.size += id.len() + name.len();
                ensure!(self.size <= MAX_OUTPUT_BYTES, "model answer is too large");
                self.calls.push(PendingCall {
                    id: id.clone(),
                    name: name.clone(),
                    arguments: String::new(),
                });
            }
            ModelEvent::ToolArguments { index, fragment } => {
                let index = *index as usize;
                ensure!(
                    index < self.calls.len(),
                    "arguments for an unknown tool call"
                );
                self.grow(fragment, |output| &mut output.calls[index].arguments)?;
            }
            ModelEvent::Usage(usage) => self.usage = Some(*usage),
            ModelEvent::Finished(reason) => self.finish = Some(*reason),
        }
        Ok(())
    }

    /// Checks that the model finished normally and parses the tool call arguments.
    pub fn finish(&self) -> Result<Vec<ToolCall>> {
        match self.finish.context("model response has no finish reason")? {
            FinishReason::Stop | FinishReason::ToolCalls => {}
            FinishReason::Length => return Err(OutputLimit.into()),
            FinishReason::ContentFilter => bail!("model answer was blocked by the content filter"),
        }
        let mut calls = self
            .calls
            .iter()
            .map(|call| {
                // An empty string is how some servers send "no arguments". Text that is not
                // JSON is kept as it came: the tool call fails, and the model is told why.
                let arguments = match call.arguments.trim() {
                    "" => Value::Object(Default::default()),
                    json => serde_json::from_str(json)
                        .unwrap_or_else(|_| Value::String(call.arguments.clone())),
                };
                Ok(ToolCall {
                    id: call.id.clone(),
                    name: call.name.clone(),
                    arguments,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        unique_ids(&mut calls, HashSet::new());
        // Some servers end a stream with nothing after a long think; asking again helps.
        // A call written at the end of the reasoning is the step's to read instead.
        if self.text.trim().is_empty()
            && calls.is_empty()
            && !text_calls::ends_in_call(&self.reasoning)
        {
            let kind = ProviderErrorKind::Interrupted;
            return Err(ProviderError::new(kind, "model returned an empty answer").into());
        }
        Ok(calls)
    }

    fn grow(&mut self, text: &str, field: impl FnOnce(&mut Self) -> &mut String) -> Result<()> {
        self.size += text.len();
        ensure!(self.size <= MAX_OUTPUT_BYTES, "model answer is too large");
        field(self).push_str(text);
        Ok(())
    }
}

/// Results are matched to calls by ID, and a turn's IDs must differ, so a call whose ID
/// is empty, repeats one before it, or is in `taken` (the IDs the turn used already)
/// gets a fresh one. Local servers send the same ID for parallel calls, or `call_0`
/// at every step. The new ID is the one the model, the records and the clients see.
pub fn unique_ids(calls: &mut [ToolCall], mut taken: HashSet<String>) {
    for call in calls {
        if call.id.trim().is_empty() || taken.contains(&call.id) {
            call.id = format!("call_{}", Uuid::now_v7().simple());
        }
        taken.insert(call.id.clone());
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn assemble(events: &[ModelEvent]) -> Result<(ModelOutput, Vec<ToolCall>)> {
        let mut output = ModelOutput::default();
        for event in events {
            output.apply(event)?;
        }
        let calls = output.finish()?;
        Ok((output, calls))
    }

    fn call(index: u32, id: &str, name: &str) -> ModelEvent {
        ModelEvent::ToolCall {
            index,
            id: id.into(),
            name: name.into(),
        }
    }

    fn arguments(index: u32, fragment: &str) -> ModelEvent {
        ModelEvent::ToolArguments {
            index,
            fragment: fragment.into(),
        }
    }

    #[test]
    fn assembles_interleaved_tool_call_arguments() {
        let (_, calls) = assemble(&[
            call(0, "a", "weather"),
            arguments(0, "{\"city\":"),
            call(1, "b", "weather"),
            arguments(1, "{\"city\": \"Kazan\"}"),
            arguments(0, " \"Moscow\"}"),
            ModelEvent::Finished(FinishReason::ToolCalls),
        ])
        .unwrap();
        assert_eq!(calls[0].arguments, json!({"city": "Moscow"}));
        assert_eq!(calls[1].id, "b");
        assert_eq!(calls[1].arguments, json!({"city": "Kazan"}));
    }

    #[test]
    fn missing_and_repeated_call_ids_are_made_unique() {
        let (_, calls) = assemble(&[
            call(0, "same", "weather"),
            call(1, "same", "weather"),
            call(2, "", "weather"),
            ModelEvent::Finished(FinishReason::ToolCalls),
        ])
        .unwrap();
        assert_eq!(calls[0].id, "same");
        assert_ne!(calls[1].id, "same");
        assert!(!calls[2].id.trim().is_empty());
        assert_ne!(calls[1].id, calls[2].id);
    }

    #[test]
    fn a_fresh_id_never_meets_one_the_server_sent() {
        let (_, calls) = assemble(&[
            call(0, "call_1", "weather"),
            call(1, "call_1", "weather"),
            call(2, "call_2", "weather"),
            ModelEvent::Finished(FinishReason::ToolCalls),
        ])
        .unwrap();
        let ids: HashSet<&str> = calls.iter().map(|call| call.id.as_str()).collect();
        assert_eq!(ids.len(), 3);
    }

    #[test]
    fn ids_the_turn_used_are_replaced() {
        let mut calls = vec![
            ToolCall {
                id: "call_0".into(),
                name: "read".into(),
                arguments: json!({}),
            },
            ToolCall {
                id: "new".into(),
                name: "read".into(),
                arguments: json!({}),
            },
        ];
        unique_ids(&mut calls, HashSet::from(["call_0".to_owned()]));
        assert_ne!(calls[0].id, "call_0");
        assert_eq!(calls[1].id, "new");
    }

    #[test]
    fn arguments_that_are_not_json_stay_as_written() {
        let (_, calls) = assemble(&[
            call(0, "a", "read_file"),
            arguments(0, "{\"path\": \"cut"),
            ModelEvent::Finished(FinishReason::ToolCalls),
        ])
        .unwrap();
        assert_eq!(calls[0].arguments, json!("{\"path\": \"cut"));
    }

    #[test]
    fn reasoning_alone_is_empty_unless_it_ends_in_a_call() {
        let done = ModelEvent::Finished(FinishReason::Stop);
        let thought = ModelEvent::Reasoning("Let me think.".into());
        assert!(assemble(&[thought, done.clone()]).is_err());
        let call = ModelEvent::Reasoning("Search.\n<tool_call><function=x></tool_call>".into());
        assert_eq!(assemble(&[call, done]).unwrap().1, []);
    }

    #[test]
    fn rejects_oversized_output() {
        let mut output = ModelOutput::default();
        let half = "a".repeat(MAX_OUTPUT_BYTES / 2 + 1);
        output.apply(&ModelEvent::Reasoning(half.clone())).unwrap();
        assert!(output.apply(&ModelEvent::Text(half)).is_err());
    }
}
