//! A member and its task: `member` makes its thread and fixes what it may do, `contain`
//! keeps its commands in its own checkout, `card` writes its first message, `lease` keeps
//! its claim, `hand_in` moves its task when its turn ends, and `outside` finds what it
//! changed beyond its files.

pub(super) mod card;
pub(super) mod contain;
pub(super) mod hand_in;
pub(super) mod lease;
pub(super) mod member;
pub(super) mod outside;
