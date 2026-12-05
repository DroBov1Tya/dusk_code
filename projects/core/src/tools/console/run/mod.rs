//! `run_command`: a command started in the working directory, its process group and
//! output, the command line read as `sh` splits it, and what the command changed.

pub(crate) mod command_line;
mod file_changes;
pub mod process;
mod run_command;

pub use file_changes::{skipped_folders, unwatched};
pub use run_command::{RunCommand, run_check_under, run_for_user};
