//! A path an agent wrote in its text, such as `src/a.rs:42` or `[a](./src/a.rs#L4)`, found
//! on disk the way its tools would find it: in the chat's folders, in order, the first
//! that has it. Every client asks the core (`ThreadRequest::ResolvePath`), so a click,
//! the path under the pointer and any other opener land on the same file.

use std::path::{Component, Path, PathBuf};

use dusk_protocol::thread::ResolvedPath;

/// Prose that ends a sentence after a path is not part of it.
const TRAILING: &[char] = &['.', ',', ';', ':', '!', '?', '"', '\'', '`', ']', '>'];

/// A path as written: its file, and the place in it the suffix named.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Written {
    path: String,
    line: Option<u32>,
    column: Option<u32>,
}

/// Finds `written` in `bases`, the folders a relative path is looked for in, first that
/// has it winning; `home` stands for `~`. `exists` asks the disk, so the order can be
/// tested without one.
pub fn resolve(
    written: &str,
    bases: &[PathBuf],
    home: Option<&Path>,
    exists: impl Fn(&Path) -> bool,
) -> ResolvedPath {
    let Written { path, line, column } = parse(written);
    let mut resolved = ResolvedPath {
        written: path.clone(),
        path: None,
        base: None,
        line,
        column,
        looked_in: Vec::new(),
    };
    if path.is_empty() {
        return resolved;
    }
    let under_home = match path.as_str() {
        "~" => Some(""),
        _ => path.strip_prefix("~/"),
    };
    if let Some(rest) = under_home {
        resolved.path = home.map(|home| home.join(rest)).filter(|full| exists(full));
        return resolved;
    }
    let relative = Path::new(&path);
    if relative.is_absolute() {
        resolved.path = exists(relative).then(|| relative.to_owned());
        return resolved;
    }
    let mut seen: Vec<&PathBuf> = Vec::new();
    for base in bases {
        if !seen.contains(&base) {
            seen.push(base);
        }
    }
    resolved.looked_in = seen.iter().map(|base| (*base).clone()).collect();
    let found = |relative: &Path| {
        seen.iter()
            .map(|base| (*base, base.join(relative)))
            .find(|(_, full)| exists(full))
    };
    // The agent named the folder too, as `dusk_code/src/a.rs` from inside `dusk_code`:
    // the name is cut when the path as written is nowhere.
    let repeated = || {
        let mut parts = relative.components();
        let Some(Component::Normal(first)) = parts.next() else {
            return None;
        };
        let rest = parts.as_path();
        let named = seen
            .iter()
            .any(|base| base.file_name() == Some(first) && !rest.as_os_str().is_empty());
        named.then(|| found(rest)).flatten()
    };
    if let Some((base, full)) = found(relative).or_else(repeated) {
        resolved.path = Some(full);
        resolved.base = Some(base.clone());
    }
    resolved
}

/// `written` with its scheme, suffix and the prose around it cut, `%20`s decoded and
/// Windows separators made plain.
fn parse(written: &str) -> Written {
    let mut text = written.trim();
    // Wrapped as prose wraps it: `(src/a.rs)`, `<src/a.rs>`, "`src/a.rs`".
    loop {
        let mut trimmed = text
            .trim_start_matches(['`', '"', '\'', '<', '['])
            .trim_end_matches(TRAILING);
        if let Some(inner) = trimmed.strip_prefix('(').and_then(|t| t.strip_suffix(')')) {
            trimmed = inner;
        } else if let Some(inner) = trimmed.strip_suffix(')').filter(|t| !t.contains('(')) {
            trimmed = inner;
        } else if let Some(inner) = trimmed.strip_prefix('(').filter(|t| !t.contains(')')) {
            trimmed = inner;
        }
        if trimmed == text {
            break;
        }
        text = trimmed;
    }
    let mut text = match text.strip_prefix("file://") {
        // `file:///x` and `file://localhost/x` alike.
        Some(rest) => rest.find('/').map_or("", |at| &rest[at..]),
        None => text,
    };
    let (mut line, mut column) = (None, None);
    if let Some((before, fragment)) = text.split_once('#') {
        text = before;
        (line, column) = fragment_place(fragment);
    }
    text = text.split('?').next().unwrap_or_default();
    let decoded = percent_encoding::percent_decode_str(text)
        .decode_utf8()
        .map_or_else(|_| text.to_owned(), |decoded| decoded.into_owned());
    let mut path = decoded.as_str();
    // `a.rs:42:7`, `a.rs:42` or a range `a.rs:42-50`, last number first.
    let mut numbers = Vec::new();
    while numbers.len() < 2 {
        let Some((before, after)) = path.rsplit_once(':') else {
            break;
        };
        let first = after.split('-').next().unwrap_or_default();
        let Ok(number) = first.parse::<u32>() else {
            break;
        };
        if before.is_empty() || !first.bytes().all(|b| b.is_ascii_digit()) {
            break;
        }
        numbers.push(number);
        path = before;
    }
    match numbers[..] {
        [column_at, line_at] => (line, column) = (Some(line_at), Some(column_at)),
        [line_at] => line = Some(line_at),
        _ => {}
    }
    let mut path = path.replace('\\', "/");
    while let Some(rest) = path.strip_prefix("./") {
        path = rest.trim_start_matches('/').to_owned();
    }
    Written { path, line, column }
}

/// The line and column of a fragment as code hosts write it: `L42`, `L42C7`, `L42-L50`.
fn fragment_place(fragment: &str) -> (Option<u32>, Option<u32>) {
    let Some(rest) = fragment.strip_prefix('L') else {
        return (None, None);
    };
    let start = rest.split('-').next().unwrap_or_default();
    let (line, column) = start.split_once('C').unwrap_or((start, ""));
    match line.parse() {
        Ok(line) => (Some(line), column.parse().ok()),
        Err(_) => (None, None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOT: &str = "/work/dusk_code";
    const TREE: &str = "/work/trees/fix";
    const EXTRA: &str = "/work/other";
    const SCRATCH: &str = "/chats/08_12_2026";
    const HOME: &str = "/home/me";

    /// The files on the made-up disk.
    const DISK: &[&str] = &[
        "/work/dusk_code/src/lib.rs",
        "/work/dusk_code/README.md",
        "/work/dusk_code/only_root.rs",
        "/work/trees/fix/src/lib.rs",
        "/work/trees/fix/crates/sub/a.rs",
        "/work/other/notes.md",
        "/chats/08_12_2026/report.md",
        "/home/me/a.pdf",
        "/tmp/a b.png",
        "/abs/x.rs",
    ];

    fn on_disk(path: &Path) -> bool {
        DISK.iter().any(|file| Path::new(file) == path)
    }

    /// The chat's folders, the path as written, where it is found, its line and column.
    type Case<'a> = (
        &'a [PathBuf],
        &'a str,
        Option<&'a str>,
        Option<u32>,
        Option<u32>,
    );

    fn bases(of: &[&str]) -> Vec<PathBuf> {
        of.iter().map(PathBuf::from).collect()
    }

    #[test]
    fn a_written_path_is_found_where_the_chat_works() {
        let in_project = bases(&[ROOT, SCRATCH]);
        let in_worktree = bases(&[TREE, ROOT, EXTRA, SCRATCH]);
        let scratch_only = bases(&[SCRATCH]);
        let (p, w, s) = (&in_project[..], &in_worktree[..], &scratch_only[..]);
        let lib = Some("/work/dusk_code/src/lib.rs");
        #[rustfmt::skip]
        let table: &[Case] = &[
            // A chat with a project: its folder.
            (p, "src/lib.rs", lib, None, None),
            // A chat in a worktree: the worktree first, then the project, then the rest.
            (w, "src/lib.rs", Some("/work/trees/fix/src/lib.rs"), None, None),
            (w, "only_root.rs", Some("/work/dusk_code/only_root.rs"), None, None),
            (w, "notes.md", Some("/work/other/notes.md"), None, None),
            (w, "report.md", Some("/chats/08_12_2026/report.md"), None, None),
            // The project's own name written in front.
            (p, "dusk_code/src/lib.rs", lib, None, None),
            (w, "dusk_code/crates/sub/a.rs", Some("/work/trees/fix/crates/sub/a.rs"), None, None),
            // Home, absolute and file URLs as they are.
            (p, "~/a.pdf", Some("/home/me/a.pdf"), None, None),
            (p, "/abs/x.rs:3", Some("/abs/x.rs"), Some(3), None),
            (p, "file:///tmp/a%20b.png", Some("/tmp/a b.png"), None, None),
            (p, "file://localhost/abs/x.rs", Some("/abs/x.rs"), None, None),
            // Lines and columns.
            (p, "src/lib.rs:3", lib, Some(3), None),
            (p, "src/lib.rs:3:9", lib, Some(3), Some(9)),
            (p, "src/lib.rs#L10", lib, Some(10), None),
            (p, "src/lib.rs#L10-L20", lib, Some(10), None),
            (p, "src/lib.rs#L4C2", lib, Some(4), Some(2)),
            (p, "src/lib.rs:10-20", lib, Some(10), None),
            // Separators, `./` and the prose around a path.
            (p, ".\\src\\lib.rs", lib, None, None),
            (p, "./src/lib.rs", lib, None, None),
            (p, "src/lib.rs.", lib, None, None),
            (p, "README.md,", Some("/work/dusk_code/README.md"), None, None),
            (p, "(src/lib.rs:3)", lib, Some(3), None),
            (p, "`src/lib.rs`", lib, None, None),
            // A chat with no project: its own folder.
            (s, "report.md", Some("/chats/08_12_2026/report.md"), None, None),
            // Nowhere.
            (p, "src/missing.rs", None, None, None),
            (p, "/abs/missing.rs", None, None, None),
            (p, "", None, None, None),
        ];
        for (bases, written, found, line, column) in table {
            let resolved = resolve(written, bases, Some(Path::new(HOME)), on_disk);
            assert_eq!(resolved.path.as_deref(), found.map(Path::new), "{written}");
            assert_eq!(
                (resolved.line, resolved.column),
                (*line, *column),
                "{written}"
            );
        }
    }

    #[test]
    fn a_path_found_nowhere_says_where_it_was_looked_for() {
        let resolved = resolve(
            "src/missing.rs:4.",
            &bases(&[ROOT, ROOT, SCRATCH]),
            None,
            on_disk,
        );
        assert_eq!(resolved.path, None);
        assert_eq!(resolved.written, "src/missing.rs");
        assert_eq!(resolved.looked_in, bases(&[ROOT, SCRATCH]));
        assert_eq!(
            resolved.not_found(),
            "File not found: src/missing.rs (looked in /work/dusk_code, /chats/08_12_2026)"
        );
        let found = resolve("src/lib.rs", &bases(&[TREE, ROOT]), None, on_disk);
        assert_eq!(found.base.as_deref(), Some(Path::new(TREE)));
    }
}
