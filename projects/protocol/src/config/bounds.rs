//! The bounds of the numeric settings: the core holds `config.yml` and its requests to
//! them, and clients keep their steppers and boxes inside them.

/// Subagents running at once across all threads.
pub const MIN_AGENTS_AT_WORK: usize = 1;
pub const MAX_AGENTS_AT_WORK: usize = 32;

/// The floor and the ceiling a model call's quiet can be set to, in seconds.
pub const MIN_MODEL_TIMEOUT_SECONDS: u32 = 5;
pub const MAX_MODEL_TIMEOUT_SECONDS: u32 = 3600;

/// Tries of one model call. One try is a valid choice: the user asked for no retries.
pub const MIN_ATTEMPTS: u32 = 1;
pub const MAX_ATTEMPTS: u32 = 20;

/// Seconds an unreachable provider is tried again for; one hour at most, so a turn ends.
pub const MIN_RETRY_UNREACHABLE_SECONDS: u32 = 10;
pub const MAX_RETRY_UNREACHABLE_SECONDS: u32 = 3600;

/// A minute at least, so a quick restart never asks; a week at most.
pub const MIN_RESUME_WITHIN_SECONDS: u32 = 60;
pub const MAX_RESUME_WITHIN_SECONDS: u32 = 7 * 24 * 3600;
/// An hour: a restart in the middle of work resumes it, a chat left for the day asks.
pub const DEFAULT_RESUME_WITHIN_SECONDS: u32 = 3600;

/// Characters of the user's memory and of a project's work history. Every request
/// carries them, so the top stays small; below the floor they hold almost nothing.
pub const MIN_MEMORY_CHARS: usize = 500;
pub const MAX_MEMORY_CHARS: usize = 20_000;

/// Minutes before the idle screen; 0 is never, and a day is past any idle a user would
/// wait for.
pub const MAX_IDLE_SCREEN_MINUTES: u32 = 24 * 60;

/// Two of the same error is normal; the failure ladder starts later, and stops before a
/// turn burns itself out. Cycles, test reruns and a goal's stalled rounds count the same.
pub const MIN_FAILURE_RUNG: u32 = 2;
pub const MAX_FAILURE_RUNG: u32 = 50;

/// Steps in a row with nothing new have to span a few at least, and stay well short of a
/// turn that burns itself out.
pub const MIN_NO_PROGRESS_STEPS: u32 = 3;
pub const MAX_NO_PROGRESS_STEPS: u32 = 500;

pub const MIN_LOOP_JUDGE_CALLS: u32 = 1;
pub const MAX_LOOP_JUDGE_CALLS: u32 = 10;

/// Fewer and a refrain or a list in prose would be cut.
pub const MIN_TEXT_LOOP_REPEATS: u32 = 5;
pub const MAX_TEXT_LOOP_REPEATS: u32 = 100;

/// Two steps at least, so the result the model is reading is never put away under it.
pub const MIN_STUB_KEEP_STEPS: u32 = 2;
pub const MAX_STUB_KEEP_STEPS: u32 = 50;
/// Below 50 tokens a stub is about as long as the result.
pub const MIN_STUB_MIN_TOKENS: u64 = 50;
pub const MAX_STUB_MIN_TOKENS: u64 = 4000;

/// Turns whose tool outputs stay whole when old ones are dropped, the newest included:
/// the turn in hand always keeps its own; past five there is little left to drop.
pub const MIN_DROP_KEEP_TURNS: u32 = 1;
pub const MAX_DROP_KEEP_TURNS: u32 = 5;
pub const DEFAULT_DROP_KEEP_TURNS: u32 = 1;

/// Below 2,000 tokens a kept tail holds about one step; above 64,000 it is most of a
/// window.
pub const MIN_COMPACT_TAIL_TOKENS: u64 = 2_000;
pub const MAX_COMPACT_TAIL_TOKENS: u64 = 64_000;

/// The lowest share of the input limit, in percent, `limits.auto_compact_percent` takes;
/// below it a summary would be written too often to pay for itself.
pub const MIN_AUTO_COMPACT_PERCENT: u64 = 60;
/// The highest share: above it the summary request may not fit what is left.
pub const MAX_AUTO_COMPACT_PERCENT: u64 = 80;

/// Members of a team at work at once, by the settings or for one run. The floor keeps a
/// plan able to finish one task; the core holds a team to its own, lower ceiling.
pub const MIN_TEAM_AT_ONCE: u32 = 1;
pub const MAX_TEAM_AT_ONCE: u32 = 8;
pub const DEFAULT_TEAM_AT_ONCE: u32 = 3;
/// Characters a task's text, its acceptance or its brief may take in a team's plan
/// (`limits.plan_text_chars`). The top is what the store's columns take.
pub const MIN_PLAN_TEXT_CHARS: u32 = 1_000;
pub const MAX_PLAN_TEXT_CHARS: u32 = 50_000;
pub const DEFAULT_PLAN_TEXT_CHARS: u32 = 10_000;
/// A gate is a check such as a build and its tests; the top is a command's own longest.
pub const MIN_TEAM_GATE_SECONDS: u64 = 10;
pub const MAX_TEAM_GATE_SECONDS: u64 = 600;
pub const MIN_TEAM_MAX_GATE_RUNS: u32 = 1;
pub const MAX_TEAM_MAX_GATE_RUNS: u32 = 1_000;
pub const MIN_TEAM_WRAP_SECONDS: u64 = 10;
pub const MAX_TEAM_WRAP_SECONDS: u64 = 1_800;
