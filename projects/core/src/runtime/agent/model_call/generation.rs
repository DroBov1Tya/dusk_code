//! One model call: streams the response to a conversation into a caller-owned `ModelOutput`.

use std::time::Duration;

use anyhow::{Result, anyhow};

use super::thinking::{Bound, Thinking};
use crate::providers::{ChatRequest, ModelEvent, ModelOutput, ModelProvider, ToolCall};

const MAX_ANSWER_TIME: Duration = Duration::from_secs(30 * 60);

/// A call that stayed silent this long is given up on, and the turn may try again.
/// Silence counts from the last model event, so keep-alive comments and pings, which
/// carry none, do not hold a stalled answer open: a model that thinks still streams.
fn silent(idle: Duration) -> anyhow::Error {
    let message = format!("the provider sent nothing for {} s", idle.as_secs());
    crate::providers::ProviderError::new(crate::providers::ProviderErrorKind::TimedOut, message)
        .into()
}

/// The output is owned by the caller so what the model wrote survives when the caller
/// stops this future early. Returns the tool calls of a normally finished response.
/// The provider applies the requested token budget. A byte estimate cannot count its tokens.
/// A call that thinks past its bound without answering is cut (`thinking`).
pub async fn generate(
    provider: &dyn ModelProvider,
    request: ChatRequest<'_>,
    output: &mut ModelOutput,
    idle: Duration,
    on_event: impl FnMut(&ModelEvent) + Send,
) -> Result<Vec<ToolCall>> {
    generate_reading(provider, request, output, idle, None, on_event).await
}

/// As `generate`; with `repeats`, reasoning that goes round that many times is cut too.
#[tracing::instrument(
    name = "model_call",
    skip_all,
    fields(
        model = request.model,
        messages = request.messages.len(),
        tools = request.tools.len(),
        input_tokens = tracing::field::Empty,
        output_tokens = tracing::field::Empty,
    )
)]
pub async fn generate_reading(
    provider: &dyn ModelProvider,
    request: ChatRequest<'_>,
    output: &mut ModelOutput,
    idle: Duration,
    repeats: Option<u32>,
    mut on_event: impl FnMut(&ModelEvent) + Send,
) -> Result<Vec<ToolCall>> {
    let mut thinking = Thinking::new(Bound::new(idle, request.effort), repeats);
    let began = tokio::time::Instant::now();
    let streamed = async {
        let mut stream = tokio::time::timeout(idle, provider.stream_chat(request))
            .await
            .map_err(|_| silent(idle))??;
        loop {
            let next = tokio::time::timeout(idle, stream.next_event())
                .await
                .map_err(|_| silent(idle))?;
            let Some(event) = next? else { break };
            output.apply(&event)?;
            on_event(&event);
            if let Some(cut) = thinking.observe(&event, began.elapsed()) {
                return Err(cut.into());
            }
        }
        Ok::<_, anyhow::Error>(())
    };
    // A server can keep a stream alive with pings and never finish it.
    tokio::time::timeout(MAX_ANSWER_TIME, streamed)
        .await
        .map_err(|_| {
            anyhow!(
                "the model answered for over {} minutes",
                MAX_ANSWER_TIME.as_secs() / 60
            )
        })??;
    if let Some(usage) = output.usage {
        let span = tracing::Span::current();
        span.record("input_tokens", usage.prompt_tokens);
        span.record("output_tokens", usage.completion_tokens);
    }
    output.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::{ChatStream, FinishReason, Model, is_transient};
    use crate::{BoxFuture, providers::ModelEvent};

    /// A server that accepts the call and then says nothing at all.
    struct Silent;

    struct Never;

    /// A server that starts the answer, then stops sending without closing the stream.
    struct Stalls;

    /// Events sent before the stall; then the stream hangs.
    struct StallsAfter(u32);

    impl ModelProvider for Stalls {
        fn list_models(&self) -> BoxFuture<'_, Vec<Model>> {
            Box::pin(async { Ok(Vec::new()) })
        }

        fn stream_chat<'a>(&'a self, _: ChatRequest<'a>) -> BoxFuture<'a, Box<dyn ChatStream>> {
            Box::pin(async { Ok(Box::new(StallsAfter(3)) as Box<dyn ChatStream>) })
        }
    }

    impl ChatStream for StallsAfter {
        fn next_event(&mut self) -> BoxFuture<'_, Option<ModelEvent>> {
            Box::pin(async {
                if self.0 == 0 {
                    std::future::pending::<()>().await;
                }
                self.0 -= 1;
                Ok(Some(ModelEvent::Text("part ".into())))
            })
        }
    }

    impl ModelProvider for Silent {
        fn list_models(&self) -> BoxFuture<'_, Vec<Model>> {
            Box::pin(async { Ok(Vec::new()) })
        }

        fn stream_chat<'a>(&'a self, _: ChatRequest<'a>) -> BoxFuture<'a, Box<dyn ChatStream>> {
            Box::pin(async { Ok(Box::new(Never) as Box<dyn ChatStream>) })
        }
    }

    impl ChatStream for Never {
        fn next_event(&mut self) -> BoxFuture<'_, Option<ModelEvent>> {
            Box::pin(async {
                tokio::time::sleep(Duration::from_secs(60)).await;
                Ok(Some(ModelEvent::Finished(FinishReason::Stop)))
            })
        }
    }

    #[tokio::test]
    async fn a_silent_stream_is_given_up_and_may_be_tried_again() {
        let request = ChatRequest {
            model: "fake",
            messages: &[],
            tools: &[],
            max_output_tokens: None,
            effort: None,
            cache_key: None,
        };
        let mut output = ModelOutput::default();
        let error = generate(
            &Silent,
            request,
            &mut output,
            Duration::from_millis(20),
            |_| {},
        )
        .await
        .expect_err("a model that never answers cannot finish a call");
        assert!(is_transient(&error), "a retry may pass: {error:#}");
        assert!(format!("{error:#}").contains("sent nothing"), "{error:#}");
    }

    #[tokio::test]
    async fn a_stream_that_stalls_mid_answer_times_out_and_keeps_what_came() {
        let request = ChatRequest {
            model: "fake",
            messages: &[],
            tools: &[],
            max_output_tokens: None,
            effort: None,
            cache_key: None,
        };
        let mut output = ModelOutput::default();
        let error = generate(
            &Stalls,
            request,
            &mut output,
            Duration::from_millis(20),
            |_| {},
        )
        .await
        .expect_err("a stream that stops sending cannot finish a call");
        assert!(is_transient(&error), "a retry may pass: {error:#}");
        let failure = crate::providers::provider_error(&error).expect("a provider failure");
        assert_eq!(failure.kind, crate::providers::ProviderErrorKind::TimedOut);
        assert!(
            format!("{error:#}").contains("the provider sent nothing for 0 s"),
            "{error:#}"
        );
        assert!(output.answered(), "the text before the stall stays");
    }

    /// A model that thinks a second per event: `repeat` says one sentence over and
    /// over, else each thought is new; with `answer_after`, it answers after that many.
    struct Thinks {
        repeat: bool,
        answer_after: Option<u32>,
        each: Duration,
        size: usize,
    }

    struct Thoughts {
        model: Thinks,
        sent: u32,
    }

    impl ModelProvider for Thinks {
        fn list_models(&self) -> BoxFuture<'_, Vec<Model>> {
            Box::pin(async { Ok(Vec::new()) })
        }

        fn stream_chat<'a>(&'a self, _: ChatRequest<'a>) -> BoxFuture<'a, Box<dyn ChatStream>> {
            let model = Thinks { ..*self };
            Box::pin(async { Ok(Box::new(Thoughts { model, sent: 0 }) as Box<dyn ChatStream>) })
        }
    }

    impl ChatStream for Thoughts {
        fn next_event(&mut self) -> BoxFuture<'_, Option<ModelEvent>> {
            Box::pin(async {
                tokio::time::sleep(self.model.each).await;
                self.sent += 1;
                let n = self.sent;
                let event = match self.model.answer_after {
                    Some(after) if n == after + 1 => ModelEvent::Text("The answer.".into()),
                    Some(after) if n == after + 2 => ModelEvent::Finished(FinishReason::Stop),
                    Some(after) if n > after + 2 => return Ok(None),
                    _ if self.model.repeat => ModelEvent::Reasoning(
                        "Wait, let me reconsider whether the test covers this case. ".into(),
                    ),
                    _ => {
                        let mut thought = String::new();
                        let mut k = u64::from(n) * 1000;
                        while thought.len() < self.model.size {
                            k += 1;
                            thought.push_str(&format!("thought {k} weighs {}. ", k * 7919 % 10007));
                        }
                        ModelEvent::Reasoning(thought)
                    }
                };
                Ok(Some(event))
            })
        }
    }

    fn thinks(repeat: bool, answer_after: Option<u32>, size: usize) -> Thinks {
        Thinks {
            repeat,
            answer_after,
            each: Duration::from_secs(1),
            size,
        }
    }

    fn request() -> ChatRequest<'static> {
        ChatRequest {
            model: "fake",
            messages: &[],
            tools: &[],
            max_output_tokens: None,
            effort: None,
            cache_key: None,
        }
    }

    fn cut_of(error: &anyhow::Error) -> crate::runtime::agent::model_call::thinking::Cause {
        crate::runtime::agent::model_call::thinking::overthought(error)
            .unwrap_or_else(|| panic!("cut for thinking: {error:#}"))
            .cause
    }

    /// The stream never goes quiet, so only the time bound ends it: three model
    /// timeouts, at least three minutes. The clock is tokio's, paused, so no test waits.
    #[tokio::test(start_paused = true)]
    async fn endless_new_reasoning_is_cut_at_the_time_bound() {
        use crate::runtime::agent::model_call::thinking::Cause;
        let mut output = ModelOutput::default();
        let idle = Duration::from_secs(120);
        let error = generate(
            &thinks(false, None, 40),
            request(),
            &mut output,
            idle,
            |_| {},
        )
        .await
        .expect_err("a model that never answers cannot finish a call");
        assert_eq!(cut_of(&error), Cause::TooLong);
        assert!(
            format!("{error:#}").contains("kept thinking for 361 s without answering"),
            "{error:#}"
        );
        assert!(!is_transient(&error), "not a provider failure: {error:#}");
        assert!(!output.reasoning.is_empty(), "what it thought stays");
    }

    #[tokio::test(start_paused = true)]
    async fn endless_new_reasoning_is_cut_at_the_size_bound_first_when_fast() {
        use crate::runtime::agent::model_call::thinking::Cause;
        let mut output = ModelOutput::default();
        let idle = Duration::from_secs(120);
        let error = generate(
            &thinks(false, None, 2000),
            request(),
            &mut output,
            idle,
            |_| {},
        )
        .await
        .expect_err("a model that never answers cannot finish a call");
        assert_eq!(cut_of(&error), Cause::TooMuch);
        assert!(output.reasoning.len() > 120_000);
        assert!(output.reasoning.len() < 125_000);
    }

    #[tokio::test(start_paused = true)]
    async fn reasoning_that_goes_round_is_cut_long_before_the_bounds() {
        use crate::runtime::agent::model_call::thinking::Cause;
        let mut output = ModelOutput::default();
        let idle = Duration::from_secs(120);
        let model = thinks(true, None, 0);
        let error = generate_reading(&model, request(), &mut output, idle, Some(10), |_| {})
            .await
            .expect_err("a loop cannot finish a call");
        assert_eq!(cut_of(&error), Cause::Repeated);
        assert!(output.reasoning.len() < 2_000, "{}", output.reasoning.len());
    }

    /// Five minutes and 100k characters of new thought, then an answer: within the
    /// bounds, so the call finishes as it would have.
    #[tokio::test(start_paused = true)]
    async fn long_reasoning_that_ends_in_an_answer_is_left_alone() {
        let mut output = ModelOutput::default();
        let idle = Duration::from_secs(120);
        let model = thinks(false, Some(300), 330);
        generate_reading(&model, request(), &mut output, idle, Some(10), |_| {})
            .await
            .expect("an answer within the bounds");
        assert_eq!(output.text, "The answer.");
        assert!(
            output.reasoning.len() > 99_000,
            "{}",
            output.reasoning.len()
        );
    }
}
