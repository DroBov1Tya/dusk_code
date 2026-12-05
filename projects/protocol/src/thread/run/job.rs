//! A background command of a thread.

use serde::{Deserialize, Serialize};

/// A job as a client lists it.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobInfo {
    pub job_id: String,
    /// What the job does, in a few words: the name the model gave it, or the start of
    /// its command for a job started without one.
    #[serde(default)]
    pub name: String,
    pub command: String,
    /// In words: running, completed, failed, cancelled, timed_out, interrupted, or running
    /// in, or unknown because of, another runtime.
    pub status: String,
    pub running: bool,
    /// This runtime owns its process, so it can be stopped from here.
    pub stoppable: bool,
    pub started_at: i64,
    pub finished_at: Option<i64>,
}

/// Most characters a job's name may have.
pub const MAX_JOB_NAME_CHARS: usize = 60;
/// Most words a job's name may have.
pub const MAX_JOB_NAME_WORDS: usize = 8;

/// A job's name as given, checked: one short line of a few words.
pub fn check_job_name(name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("name is empty: say in 2-6 words what the job does".into());
    }
    if name.chars().any(char::is_control) || name.contains('"') {
        return Err("name must be one line without quotes".into());
    }
    if name.chars().count() > MAX_JOB_NAME_CHARS
        || name.split_whitespace().count() > MAX_JOB_NAME_WORDS
    {
        return Err(format!(
            "name is too long: at most {MAX_JOB_NAME_WORDS} words and {MAX_JOB_NAME_CHARS} characters"
        ));
    }
    Ok(name.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// A name for a job started without one: the first words of its command's first line.
pub fn job_name_from_command(command: &str) -> String {
    let line = command
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("");
    let mut name = String::new();
    for word in line.split_whitespace().take(MAX_JOB_NAME_WORDS) {
        let word: String = word
            .chars()
            .map(|c| if c.is_control() || c == '"' { ' ' } else { c })
            .collect();
        let word = word.trim();
        if word.is_empty() {
            continue;
        }
        if !name.is_empty() {
            name.push(' ');
        }
        name.push_str(word);
        if name.chars().count() > MAX_JOB_NAME_CHARS {
            let kept: String = name.chars().take(MAX_JOB_NAME_CHARS - 3).collect();
            name = format!("{}...", kept.trim_end());
            break;
        }
    }
    if name.is_empty() {
        "Background command".to_owned()
    } else {
        name
    }
}

const HEADER: &str = "[background job ";
const FINISHED: &str = " finished: ";

/// The message a finished job leaves in its thread: a header for the model, then what
/// the command printed. Written and read back here, so the two cannot drift apart.
pub fn job_message(job_id: &str, name: &str, status: &str, output: &str) -> String {
    format!("{HEADER}{job_id} \"{name}\"{FINISHED}{status}]\n{output}")
}

/// A job's message as a chat shows it. Only for a message the core marks as a job's
/// (`MessageRole::Job`): the text alone never makes one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobResult {
    /// What the job does; empty for a message written before jobs had names.
    pub name: String,
    /// How it ended, as in `JobInfo`; empty when the message has no header.
    pub status: String,
    pub output: String,
}

impl JobResult {
    pub fn read(content: &str) -> Self {
        let (first, rest) = content.split_once('\n').unwrap_or((content, ""));
        let status = first
            .strip_prefix(HEADER)
            .and_then(|line| line.strip_suffix(']'))
            .and_then(|line| line.rsplit_once(FINISHED));
        match status {
            Some((head, status)) => Self {
                name: head
                    .split_once(' ')
                    .map(|(_, name)| name.trim_matches('"').to_owned())
                    .unwrap_or_default(),
                status: status.to_owned(),
                output: rest.to_owned(),
            },
            None => Self {
                name: String::new(),
                status: String::new(),
                output: content.to_owned(),
            },
        }
    }

    /// It ended any other way than well.
    pub fn failed(&self) -> bool {
        !self.status.is_empty() && self.status != "completed"
    }

    /// The one line that stands for it while its output is folded.
    pub fn title(&self) -> String {
        let status = self.status.replace('_', " ");
        match (self.name.as_str(), status.as_str()) {
            (_, "") => "Background job finished".to_owned(),
            ("", status) => format!("Background job finished: {status}"),
            (name, status) => format!("{name}: {status}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_job_message_reads_back_as_its_name_status_and_output() {
        let message = job_message("01a1", "Run the tests", "timed_out", "exit code: 1\nout]");
        let result = JobResult::read(&message);
        assert_eq!(result.name, "Run the tests");
        assert_eq!(result.status, "timed_out");
        assert_eq!(result.output, "exit code: 1\nout]");
        assert!(result.failed());
        assert_eq!(result.title(), "Run the tests: timed out");
        assert!(!JobResult::read(&job_message("01a1", "x", "completed", "")).failed());
    }

    #[test]
    fn a_message_from_before_names_reads_without_one() {
        let result = JobResult::read("[background job 01a1 finished: failed]\nexit code: 2");
        assert_eq!(result.name, "");
        assert_eq!(result.status, "failed");
        assert_eq!(result.title(), "Background job finished: failed");
    }

    #[test]
    fn a_job_name_is_one_short_line() {
        assert_eq!(
            check_job_name("  Run   the test suite ").as_deref(),
            Ok("Run the test suite")
        );
        for bad in [
            "",
            "   ",
            "two\nlines",
            "say \"hi\"",
            "one two three four five six seven eight nine",
            &"x".repeat(MAX_JOB_NAME_CHARS + 1),
        ] {
            assert!(check_job_name(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn a_name_from_a_command_is_its_first_words_trimmed() {
        assert_eq!(
            job_name_from_command("\n  cargo test --workspace\necho done"),
            "cargo test --workspace"
        );
        assert_eq!(
            job_name_from_command("a b c d e f g h i j"),
            "a b c d e f g h"
        );
        let long = job_name_from_command(&format!("run {}", "y".repeat(200)));
        assert!(long.starts_with("run yy") && long.ends_with("..."));
        assert_eq!(long.chars().count(), MAX_JOB_NAME_CHARS);
        assert_eq!(job_name_from_command("echo \"hi\"\t"), "echo hi");
        assert_eq!(job_name_from_command("   \n "), "Background command");
        for command in ["", "ls", &"q ".repeat(500), "\u{7}\u{7}"] {
            assert!(check_job_name(&job_name_from_command(command)).is_ok());
        }
    }

    #[test]
    fn text_without_the_header_is_all_output() {
        for content in [
            "",
            "[background job",
            "[background job x finished: ok",
            "плохо]\n",
        ] {
            let result = JobResult::read(content);
            assert_eq!(result.status, "");
            assert_eq!(result.output, content);
            assert!(!result.failed());
        }
    }
}
