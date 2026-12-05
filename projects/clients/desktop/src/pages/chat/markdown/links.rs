//! Markdown as the chat draws it: web and mail links open in the system browser and mail
//! app; pictures load only over http(s). A link to a file, as a `file://` URL or a path,
//! opens as `Workspace::open_link` says: a text file of the project in the viewer, other
//! files in their own app, a folder in Finder.
//! One scheme of our own: a path in code, such as `src/main.rs:42` or `/tmp/chart.png`,
//! becomes such a link. Text of a third party, such as a pack's, is drawn with
//! `Links::Web`: only web and mail links, never a file.

use gpui_kit::{
    component::text::{TextView, TextViewState},
    *,
};

use crate::workspace::Workspace;

const FILE_SCHEME: &str = "dusk-file:";
/// Extensions a bare file name (no folder) must have to read as a path.
const EXTENSIONS: &[&str] = &[
    "rs", "toml", "md", "json", "yml", "yaml", "py", "js", "ts", "tsx", "jsx", "go", "c", "h",
    "cpp", "hpp", "java", "kt", "swift", "sh", "sql", "html", "css", "txt", "lock", "cfg", "ini",
    "xml", "rb", "php", "lua", "gradle", "proto",
];

/// Which links a text may carry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Links {
    /// Web and mail links, and links and paths in code to files: for the user's and the
    /// model's own text.
    Paths,
    /// Web and mail links only: for text a third party wrote, such as a pack's or a
    /// plugin's, where a click must not open a path it chose.
    Web,
}

pub fn markdown(id: impl Into<ElementId>, text: String, links: Links) -> TextView {
    match links {
        Links::Paths => view(TextView::markdown(id, linkify(&text, false)), links)
            .markdown_extensions(super::pull_link::extensions(false)),
        Links::Web => view(TextView::markdown(id, unschemed(&text)), links),
    }
}

/// Chat text as `markdown` with `Links::Paths`, its keys hidden unless shown under `name`.
pub fn markdown_keyed(name: &str, text: &str, cx: &App) -> TextView {
    let source = keyed(name, text, false, false, cx);
    view(
        TextView::markdown(SharedString::from(name.to_owned()), source),
        Links::Paths,
    )
    .markdown_extensions(super::pull_link::extensions(false))
}

/// A view of a state kept apart, set up as `markdown` or, `marked`, as the model's own
/// answer, its `{{tone: label}}` drawn as labels.
pub fn kept(state: &Entity<TextViewState>, marked: bool) -> TextView {
    view(TextView::new(state), Links::Paths)
        .markdown_extensions(super::pull_link::extensions(marked))
}

/// A list's marker. The library draws it as a glyph in one cell, bullets and numbers
/// alike, and lets only that cell's text be styled: numbers take tabular figures, so
/// they stand in one column. A larger or drawn dot would need the library's own change
/// or a renderer of lists of our own; a larger font here would swell the numbers too.
fn marker() -> StyleRefinement {
    let mut style = StyleRefinement::default();
    style.text.font_features = Some(super::super::working::tabular());
    style
}

fn view(view: TextView, links: Links) -> TextView {
    view.selectable(true)
        .list_style(marker())
        .code_block_actions(super::code::actions)
        .on_link_click(move |url, _, window, cx| {
            if is_web(url) || url.starts_with("mailto:") {
                cx.open_url(url);
            } else if let Some(path) = file_link(url).filter(|_| links == Links::Paths) {
                if let Some(workspace) = window.root::<Workspace>().flatten() {
                    workspace.update(cx, |ws, cx| ws.open_link(&path, cx));
                }
            } else {
                tracing::warn!("a link of another scheme was not opened");
            }
        })
        .image_source(|uri| {
            if is_web(uri.as_ref()) {
                ImageSource::from(uri.clone())
            } else {
                // An empty source draws nothing instead of reading the disk.
                ImageSource::from(SharedUri::from(""))
            }
        })
}

fn is_web(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://")
}

/// The path a link names: one of ours from code, a `file://` URL, or a link with no
/// scheme, such as `shots/a.png`, `/tmp/a.png` or `~/a.png`, its `%20`s decoded. `None`
/// for any other scheme, which is not ours to open.
fn file_link(url: &str) -> Option<String> {
    if let Some(path) = url.strip_prefix(FILE_SCHEME) {
        return Some(path.to_owned());
    }
    let path = match url.strip_prefix("file://") {
        // `file://localhost/x` and `file:///x` alike.
        Some(rest) => &rest[rest.find('/')?..],
        None if has_scheme(url) || url.starts_with('#') => return None,
        None => url,
    };
    // A fragment or query of a URL, such as `#L42`, names no file.
    let path = path.split(['#', '?']).next().unwrap_or_default();
    let path = percent_encoding::percent_decode_str(path)
        .decode_utf8()
        .ok()?;
    (!path.is_empty()).then(|| path.into_owned())
}

/// Whether `url` starts with a scheme, such as `vscode:`, by RFC 3986's letters.
fn has_scheme(url: &str) -> bool {
    url.split_once(':').is_some_and(|(scheme, rest)| {
        // `README.md:42` is a file and its line.
        !rest.bytes().all(|b| b.is_ascii_digit())
            && scheme.starts_with(|c: char| c.is_ascii_alphabetic())
            && scheme
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"+.-".contains(&b))
    })
}

/// Turns each path in a single-backtick span into a link of ours and, when `marked`, each
/// label in the prose around them into one too. Fenced code is left alone, and our schemes
/// are cut from anything the model wrote itself, so only what we made can carry them.
pub fn linkify(text: &str, marked: bool) -> String {
    linkify_clean(&unschemed(text), marked)
}

/// `linkify` with the keys hidden as `keys::encode` draws them, for the chat's own text.
pub fn keyed(name: &str, text: &str, marked: bool, growing: bool, cx: &App) -> String {
    let text = super::keys::encode(name, &unschemed(text), growing, cx);
    linkify_clean(&text, marked)
}

fn linkify_clean(text: &str, marked: bool) -> String {
    let prose = |out: &mut String, text: &str| {
        if marked {
            super::marks::encode(out, text);
        } else {
            out.push_str(text);
        }
    };
    let mut out = String::with_capacity(text.len());
    let mut fenced = false;
    for line in text.split_inclusive('\n') {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        }
        if fenced || line.contains("``") {
            out.push_str(line);
            continue;
        }
        let mut rest = line;
        while let Some(start) = rest.find('`') {
            let after = &rest[start + 1..];
            let Some(end) = after.find('`') else { break };
            let span = &after[..end];
            prose(&mut out, &rest[..start]);
            if is_path(span) {
                out.push_str(&format!("[`{span}`]({FILE_SCHEME}{span})"));
            } else {
                out.push_str(&format!("`{span}`"));
            }
            rest = &after[end + 1..];
        }
        prose(&mut out, rest);
    }
    out
}

/// `text` with our schemes cut, so only what we made can carry them.
fn unschemed(text: &str) -> String {
    text.replace(FILE_SCHEME, "dusk-file-")
        .replace(super::marks::SCHEME, "dusk-mark-")
        .replace(super::keys::SCHEME, "dusk-key-")
}

/// A path of a file, relative, absolute or under `~/`, with an optional `:line`, in the
/// characters of file names.
fn is_path(span: &str) -> bool {
    let name = match span.rsplit_once(':') {
        Some((name, line)) if !line.is_empty() && line.bytes().all(|b| b.is_ascii_digit()) => name,
        _ => span,
    };
    let name = name
        .strip_prefix('~')
        .filter(|rest| rest.starts_with('/'))
        .unwrap_or(name);
    let plain = name
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b"_./-+@".contains(&b));
    if name.is_empty()
        || !plain
        || name.starts_with('.') && !name.starts_with("./")
        || name.ends_with('/')
        || name.contains("..")
        || name.contains("//")
    {
        return false;
    }
    let Some((_, ext)) = name.rsplit_once('.') else {
        return false;
    };
    let named = name.contains('/');
    ext.starts_with(|c: char| c.is_ascii_alphabetic()) && (named || EXTENSIONS.contains(&ext))
}

#[cfg(test)]
mod tests {
    use super::*;

    // `use super::*` brings in the toolkit's own `test` macro; this is the standard one.
    #[::core::prelude::v1::test]
    fn a_third_partys_text_carries_no_link_of_ours() {
        let text = "run `src/main.rs` or [x](dusk-file:/etc/passwd) and [y](dusk-mark:ok)";
        let out = unschemed(text);
        assert!(!out.contains("dusk-file:") && !out.contains(super::super::marks::SCHEME));
        assert!(out.contains("`src/main.rs`"), "paths stay plain code");
    }

    #[::core::prelude::v1::test]
    fn only_a_path_of_a_file_in_code_becomes_a_link() {
        let text = "see `src/main.rs:42`, `README.md`, `/tmp/a.png`, `~/b.pdf` and \
                    `self.field`, not `/etc/`, `~x/c.rs`, `../x.rs`, `1.2.3` or \
                    [x](dusk-file:/etc/passwd)\n```\n`a/b.rs`\n```\n";
        let out = linkify(text, false);
        assert!(out.contains("[`src/main.rs:42`](dusk-file:src/main.rs:42)"));
        assert!(out.contains("[`README.md`](dusk-file:README.md)"));
        assert!(out.contains("[`/tmp/a.png`](dusk-file:/tmp/a.png)"));
        assert!(out.contains("[`~/b.pdf`](dusk-file:~/b.pdf)"));
        assert!(out.contains("`self.field`") && !out.contains("](dusk-file:self.field)"));
        assert!(!out.contains("](dusk-file:/etc") && !out.contains("](dusk-file:~x"));
        assert!(!out.contains("](dusk-file:../"));
        assert!(!out.contains("](dusk-file:1.2.3"));
        // Model-written links of ours lose the scheme; fenced code stays as written.
        assert!(out.contains("(dusk-file-/etc/passwd)"));
        assert!(out.contains("```\n`a/b.rs`\n```"));
    }

    #[::core::prelude::v1::test]
    fn a_file_link_names_its_path() {
        assert_eq!(
            file_link("dusk-file:src/a.rs:4").as_deref(),
            Some("src/a.rs:4")
        );
        assert_eq!(
            file_link("file:///tmp/a%20b.png").as_deref(),
            Some("/tmp/a b.png")
        );
        assert_eq!(
            file_link("file://localhost/tmp/a.png").as_deref(),
            Some("/tmp/a.png")
        );
        assert_eq!(file_link("shots/a.png#top").as_deref(), Some("shots/a.png"));
        assert_eq!(file_link("~/a.pdf").as_deref(), Some("~/a.pdf"));
        assert_eq!(file_link("README.md:42").as_deref(), Some("README.md:42"));
        assert_eq!(file_link("vscode://file/x"), None);
        assert_eq!(file_link("javascript:alert(1)"), None);
        assert_eq!(file_link("#section"), None);
    }
}
