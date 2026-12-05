//! The question an agent asks the user, and the answer read back from the message that
//! carries it.

mod answered;
mod ask;

pub use answered::{Answered, Asked};
pub use ask::{
    DECLINED, MAX_OPTION_CHARS, MAX_OPTIONS, MAX_QUESTION_CHARS, MIN_OPTIONS, Question,
    QuestionQueue, SKIPPED,
};
