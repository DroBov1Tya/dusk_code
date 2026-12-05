//! What a thread's commands did to the files of its project: `files` the files they
//! touched, `changes` the change ledger of what they changed in them.

mod changes;
mod files;

pub use changes::ChangeQuery;
