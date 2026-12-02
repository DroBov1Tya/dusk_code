//! A line typed as `!command` runs in the chat's folder instead of going to the agent.
//! Only one line counts: a multi-line text or a long paste that starts with `!` is a
//! message, so pasted text never runs as a script by accident. `\!` at the start sends
//! the message with a plain `!`.

use super::paste;

/// Whether the box holds a shell line: drawn as one, and Enter runs it.
pub fn is_shell(text: &str) -> bool {
    text.starts_with('!')
        && !text.trim_end().contains('\n')
        && !text.chars().any(|c| paste::chip_index(c).is_some())
}

/// The command of a shell line, without the mark and the blanks around it; empty for a
/// lone `!`. `None` for a message.
pub fn command(text: &str) -> Option<&str> {
    is_shell(text).then(|| text[1..].trim())
}

/// A message typed as `\!...` goes as `!...`.
pub fn unescape(text: String) -> String {
    match text.strip_prefix("\\!") {
        Some(rest) => format!("!{rest}"),
        None => text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only one typed line runs: text that only starts with `!` but goes on over lines,
    /// or holds a long paste, is a message.
    #[test]
    fn only_a_single_line_after_the_mark_is_a_command() {
        assert_eq!(command("!ls -la"), Some("ls -la"));
        assert_eq!(command("!  git status  \n"), Some("git status"));
        assert_eq!(command("!"), Some(""));
        assert_eq!(command("ls"), None);
        assert_eq!(command(" !ls"), None);
        assert_eq!(command("!ls\nrm -rf target"), None);
        let chip = paste::chip(0).expect("a chip");
        assert_eq!(command(&format!("!{chip}")), None);
        assert_eq!(command("\\!important"), None);
    }

    #[test]
    fn a_backslash_sends_the_mark_as_typed() {
        assert_eq!(unescape("\\!important".into()), "!important");
        assert_eq!(unescape("plain \\! text".into()), "plain \\! text");
    }
}
