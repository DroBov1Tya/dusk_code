//! What a call is doing, in the model's own words: the `description` a tool call carries
//! ("Find where sessions are created"). Every client shows the same tidied line on the
//! step's own row and on the live line while the call is written and runs
//! (`thread::Work::description`), so none of them reads tool arguments itself.

use crate::text::{clip_chars, is_plain, mask_keys};

/// The argument a call says what it does in.
pub const DESCRIPTION: &str = "description";
/// The most characters of a description shown; the model is asked for 5 to 10 words.
pub const DESCRIPTION_CHARS: usize = 120;

/// The `description` argument of a call, tidied; `None` when it has none or it is blank.
pub fn call_description(arguments: &serde_json::Value) -> Option<String> {
    tidy_description(arguments.get(DESCRIPTION)?.as_str()?)
}

/// `text` as one plain line: hidden and control characters dropped, whitespace runs one
/// space, keys masked, at most `DESCRIPTION_CHARS` characters. The text is the model's:
/// it may quote a key from a command it is about to run.
pub fn tidy_description(text: &str) -> Option<String> {
    let plain: String = text
        .chars()
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .filter(|c| is_plain(*c))
        .collect();
    let line = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.is_empty() {
        return None;
    }
    Some(clip_chars(&mask_keys(&line), DESCRIPTION_CHARS, "\u{2026}"))
}

/// The string argument `key` of a call whose JSON arguments are still streaming in
/// `arguments`, once its string is complete; `None` before that or when it is no string.
pub fn streamed_string(arguments: &str, key: &str) -> Option<String> {
    let after_key = arguments.split_once(&format!("\"{key}\""))?.1.trim_start();
    let value = after_key.strip_prefix(':')?.trim_start();
    if !value.starts_with('"') {
        return None;
    }
    let mut escaped = false;
    for (at, c) in value.char_indices().skip(1) {
        match c {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '"' => return serde_json::from_str(&value[..=at]).ok(),
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_description_is_one_short_masked_line() {
        let arguments = json!({
            "command": "ls",
            "description": "  List the\nfiles\u{202E} with ghp_abcdefghijklmnopqrstuvwxyz0123456789  ",
        });
        let shown = call_description(&arguments).unwrap();
        assert!(shown.starts_with("List the files with ghp_"), "{shown}");
        assert!(!shown.contains("abcdefghijklmnop"), "{shown}");
        assert!(!shown.contains('\u{202E}'));
        let long = "word ".repeat(60);
        let clipped = tidy_description(&long).unwrap();
        assert_eq!(clipped.chars().count(), DESCRIPTION_CHARS + 1);
        assert!(clipped.ends_with('\u{2026}'));
    }

    #[test]
    fn no_description_is_none() {
        assert_eq!(call_description(&json!({ "command": "ls" })), None);
        assert_eq!(call_description(&json!({ "description": " \n " })), None);
        assert_eq!(call_description(&json!({ "description": 3 })), None);
        assert_eq!(call_description(&json!("text")), None);
    }

    #[test]
    fn a_streamed_string_shows_once_it_is_whole() {
        assert_eq!(streamed_string("{\"descr", DESCRIPTION), None);
        assert_eq!(
            streamed_string("{\"description\": \"Run the ca", DESCRIPTION),
            None
        );
        assert_eq!(
            streamed_string(
                "{\"description\": \"Say \\\"hi\\\"\", \"path\": \"x",
                DESCRIPTION
            ),
            Some("Say \"hi\"".to_owned())
        );
        assert_eq!(streamed_string("{\"description\": 3", DESCRIPTION), None);
    }
}
