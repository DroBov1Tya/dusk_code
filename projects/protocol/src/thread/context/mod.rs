//! What a thread's requests hold: the parts the next request carries, and the thread's
//! token counts and when it compacts.

mod report;
mod tokens;

pub use report::{ContextItemDetail, ContextReport, ContextSection, ContextSource};
pub use tokens::{
    AUTO_COMPACT_OFF_HINT, AUTO_COMPACT_PERCENT, MAX_AUTO_COMPACT_PERCENT,
    MIN_AUTO_COMPACT_PERCENT, ThreadTokens, TokenCounts, plural, short_count, short_size,
};
