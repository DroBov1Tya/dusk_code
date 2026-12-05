//! The tools that change a file directly, as every client names and follows them.

/// Replaces one exact piece of a file.
pub const EDIT_FILE: &str = "edit_file";
/// Writes a whole file.
pub const WRITE_FILE: &str = "write_file";

/// Whether `tool` changes a file directly, so a client shows what it writes.
pub fn is_edit_tool(tool: &str) -> bool {
    matches!(tool, EDIT_FILE | WRITE_FILE)
}

/// The `path` argument of an edit call whose JSON arguments are still streaming in
/// `arguments`, once its string is complete; `None` before that. A client shows it as
/// the file being written while the rest of the call arrives.
pub fn streamed_path(arguments: &str) -> Option<String> {
    streamed_string(arguments, "path")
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
    use super::*;

    #[test]
    fn the_path_shows_once_its_string_is_whole() {
        assert_eq!(streamed_path("{\"pa"), None);
        assert_eq!(streamed_path("{\"path\": \"src/ma"), None);
        assert_eq!(
            streamed_path("{\"path\": \"src/a \\\"b\\\".rs\", \"old\": \"x"),
            Some("src/a \"b\".rs".to_owned())
        );
        assert_eq!(streamed_path("{\"path\": 3"), None);
    }
}
