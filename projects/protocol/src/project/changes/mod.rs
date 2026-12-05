//! What changed in a project: diffs file by file, the unified diffs the ledger keeps read
//! back into hunks, and the ledger of what a thread's commands changed.

mod diff;
mod ledger;
mod unified;

pub use diff::{DiffKind, DiffLine, DiffStat, FileDiff, Hunk};
pub use ledger::{EditKind, FileChange, MAX_FILE_CHANGES};
pub use unified::{rewritten, rewritten_parts, unified_counts, unified_hunks};
