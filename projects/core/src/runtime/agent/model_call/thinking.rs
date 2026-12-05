//! A model call that thinks without end. The idle timeout cannot see it, because the
//! stream never goes quiet: reasoning keeps coming and no answer does. A call is cut
//! when its reasoning repeats one block over and over (the text loop reader, run over
//! the reasoning), or when it has thought longer, or more, than a bound with no text
//! and no tool call yet. Once the model answers, its reasoning is left alone.

use std::fmt;
use std::time::Duration;

use crate::config::Effort;
use crate::providers::ModelEvent;
use crate::runtime::agent::repeats::Chant;

/// Times the model timeout a call may think before it answers: a model that keeps the
/// stream busy longer than three silences would have taken is not thinking any more.
const STALL_TIMEOUTS: u32 = 3;
/// The least time a call may think, whatever the model timeout: strong reasoning models
/// think for minutes on a hard step.
const MIN_STALL: Duration = Duration::from_secs(180);
/// Reasoning characters a call may write before it answers, about 30k tokens: above
/// what a strong reasoning model spends on one step at high effort.
const STALL_CHARS: usize = 120_000;
/// Characters a reported reasoning token stands for, as context sizes are estimated.
const CHARS_PER_TOKEN: u64 = 4;

/// How long and how much one call may think before it answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bound {
    pub time: Duration,
    pub chars: usize,
}

impl Bound {
    /// From the model timeout `idle`, scaled up for the efforts that ask a model to
    /// think longer than usual.
    pub fn new(idle: Duration, effort: Option<Effort>) -> Self {
        let scale = match effort {
            Some(Effort::Xhigh) => 2,
            Some(Effort::Max | Effort::Ultra) => 4,
            _ => 1,
        };
        let time = idle.saturating_mul(STALL_TIMEOUTS).max(MIN_STALL);
        Self {
            time: time.saturating_mul(scale),
            chars: STALL_CHARS.saturating_mul(scale as usize),
        }
    }
}

/// Why a call was cut while it thought.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cause {
    Repeated,
    TooLong,
    TooMuch,
}

/// A call cut for thinking without answering. It is not the provider's failure: the
/// request was served, the model did not come to an answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Overthought {
    pub cause: Cause,
    pub elapsed: Duration,
    /// Reasoning characters streamed, or what the provider reported, if more.
    pub chars: usize,
}

impl fmt::Display for Overthought {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let seconds = self.elapsed.as_secs();
        let chars = self.chars;
        match self.cause {
            Cause::Repeated => write!(
                formatter,
                "the model repeated itself while thinking ({chars} characters in {seconds} s)"
            ),
            Cause::TooLong => write!(
                formatter,
                "the model kept thinking for {seconds} s without answering ({chars} characters)"
            ),
            Cause::TooMuch => write!(
                formatter,
                "the model kept thinking for {chars} characters without answering ({seconds} s)"
            ),
        }
    }
}

impl std::error::Error for Overthought {}

pub fn overthought(error: &anyhow::Error) -> Option<&Overthought> {
    error.downcast_ref::<Overthought>()
}

/// The next lower effort a call is tried again at, so it thinks less; `Minimal` and
/// `Off` stay, a model that refuses `Off` would refuse the retry.
pub fn lower(effort: Effort) -> Effort {
    match effort {
        Effort::Ultra => Effort::Max,
        Effort::Max => Effort::Xhigh,
        Effort::Xhigh => Effort::High,
        Effort::High => Effort::Medium,
        Effort::Medium => Effort::Low,
        Effort::Low | Effort::Minimal => Effort::Minimal,
        Effort::Off => Effort::Off,
    }
}

/// Reads one call's events as they stream.
pub struct Thinking {
    bound: Bound,
    /// The text loop reader over the reasoning; `None` when text loops are not read.
    chant: Option<Chant>,
    chars: usize,
    reported: u64,
    answered: bool,
}

impl Thinking {
    /// With `repeats`, reasoning that brings one piece back that many times is cut.
    pub fn new(bound: Bound, repeats: Option<u32>) -> Self {
        Self {
            bound,
            chant: repeats.map(Chant::new),
            chars: 0,
            reported: 0,
            answered: false,
        }
    }

    /// Notes `event`, which came `elapsed` after the call began; the reason to cut the
    /// call, the first time there is one.
    pub fn observe(&mut self, event: &ModelEvent, elapsed: Duration) -> Option<Overthought> {
        if self.answered {
            return None;
        }
        let mut repeated = false;
        match event {
            ModelEvent::Reasoning(text) => {
                self.chars = self.chars.saturating_add(text.chars().count());
                repeated = self.chant.as_mut().is_some_and(|chant| chant.push(text));
            }
            ModelEvent::Text(text) if !text.trim().is_empty() => self.answered = true,
            ModelEvent::ToolCall { .. } => self.answered = true,
            ModelEvent::Usage(usage) => self.reported = usage.reasoning_tokens,
            _ => {}
        }
        if self.answered {
            return None;
        }
        let reported = usize::try_from(self.reported.saturating_mul(CHARS_PER_TOKEN));
        let chars = self.chars.max(reported.unwrap_or(usize::MAX));
        let cause = if repeated {
            Cause::Repeated
        } else if chars > self.bound.chars {
            Cause::TooMuch
        } else if self.chars > 0 && elapsed > self.bound.time {
            Cause::TooLong
        } else {
            return None;
        };
        // Told once: the call ends here.
        self.answered = true;
        Some(Overthought {
            cause,
            elapsed,
            chars,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECOND: Duration = Duration::from_secs(1);

    fn reasoning(text: &str) -> ModelEvent {
        ModelEvent::Reasoning(text.into())
    }

    #[test]
    fn the_bound_follows_the_model_timeout_and_the_effort() {
        let idle = Duration::from_secs(120);
        assert_eq!(Bound::new(idle, None).time, Duration::from_secs(360));
        assert_eq!(Bound::new(SECOND * 30, None).time, MIN_STALL);
        let max = Bound::new(idle, Some(Effort::Max));
        assert_eq!(max.time, Duration::from_secs(1440));
        assert_eq!(max.chars, STALL_CHARS * 4);
        assert_eq!(lower(Effort::High), Effort::Medium);
        assert_eq!(lower(Effort::Minimal), Effort::Minimal);
        assert_eq!(lower(Effort::Off), Effort::Off);
    }

    #[test]
    fn reasoning_past_the_size_or_the_time_is_cut_once() {
        let bound = Bound {
            time: SECOND * 10,
            chars: 100,
        };
        let mut thinking = Thinking::new(bound, None);
        assert_eq!(thinking.observe(&reasoning(&"a".repeat(100)), SECOND), None);
        let cut = thinking.observe(&reasoning("b"), SECOND).expect("too much");
        assert_eq!(cut.cause, Cause::TooMuch);
        assert_eq!(cut.chars, 101);
        assert_eq!(thinking.observe(&reasoning("c"), SECOND), None, "told once");

        let mut thinking = Thinking::new(bound, None);
        assert_eq!(thinking.observe(&reasoning("a"), SECOND * 10), None);
        let cut = thinking
            .observe(&reasoning("b"), SECOND * 11)
            .expect("too long");
        assert_eq!(cut.cause, Cause::TooLong);
        assert!(cut.to_string().contains("kept thinking for 11 s"), "{cut}");
    }

    #[test]
    fn the_reported_reasoning_tokens_count_too() {
        let bound = Bound {
            time: SECOND * 10,
            chars: 100,
        };
        let mut thinking = Thinking::new(bound, None);
        let usage = crate::providers::Usage {
            reasoning_tokens: 26,
            ..Default::default()
        };
        let cut = thinking.observe(&ModelEvent::Usage(usage), SECOND);
        assert_eq!(cut.map(|cut| cut.cause), Some(Cause::TooMuch));
    }

    #[test]
    fn an_answer_ends_the_watch() {
        let bound = Bound {
            time: SECOND,
            chars: 10,
        };
        let mut thinking = Thinking::new(bound, Some(10));
        assert_eq!(thinking.observe(&reasoning("short"), Duration::ZERO), None);
        assert_eq!(
            thinking.observe(&ModelEvent::Text("Done.".into()), SECOND),
            None
        );
        let long = reasoning(&"more thought ".repeat(100));
        assert_eq!(thinking.observe(&long, SECOND * 60), None);
    }

    #[test]
    fn reasoning_that_goes_round_is_cut_before_the_bounds() {
        let bound = Bound {
            time: SECOND * 1000,
            chars: 1_000_000,
        };
        let mut thinking = Thinking::new(bound, Some(10));
        let sentence = "Wait, let me reconsider whether the test covers this case. ";
        let cut = (0..40)
            .find_map(|_| thinking.observe(&reasoning(sentence), SECOND))
            .expect("a loop");
        assert_eq!(cut.cause, Cause::Repeated);
        assert!(cut.to_string().contains("repeated itself while thinking"));
    }
}
