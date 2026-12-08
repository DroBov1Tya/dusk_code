//! Markdown as the chat draws it: a click on a web or mail link opens the system browser
//! or mail app; pictures load only over http(s). A click on a link to a file, as a
//! `file://` URL or a path, shows it in Finder, and Cmd+click opens it as
//! `Workspace::open_link` says.
//! One scheme of our own: a path in code, such as `src/main.rs:42` or `/tmp/chart.png`,
//! becomes such a link. Text of a third party, such as a pack's, is drawn with
//! `Links::Web`: only web and mail links, never a file.
//! A link with words of its own says where it goes under the pointer (`LinkPreview`).

use crate::ui::{OwnsPress, Reported};
use std::time::Duration;

use gpui_kit::{
    component::{
        ActiveTheme, IconName, Sizable,
        button::{Button, ButtonVariants},
        hover_card::HoverCard,
        text::{
            InlineElement, InlineRenderContext, MarkdownNode, MarkdownParseContext, MarkdownPlugin,
            TextView, TextViewState, markdown_ast,
        },
        tooltip::Tooltip,
    },
    prelude::FluentBuilder,
    *,
};

use crate::{
    ui::{
        Type,
        widgets::{self, Focusable},
    },
    workspace::Workspace,
};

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
        // The view calls this on a button's release with nothing selected, so a drag that
        // selects text opens nothing.
        .on_link_click(move |url, event, window, cx| {
            if !primary(event) {
                return;
            }
            match route(url, links) {
                Route::Web => cx.open_url(url),
                Route::File(path) => match Workspace::of(window, cx) {
                    // Cmd opens it as before: a text file of the project in the viewer.
                    Some(workspace) => workspace.update(cx, |ws, cx| {
                        ws.open_link(&path, event.modifiers().platform, cx)
                    }),
                    None => tracing::warn!("a file link was clicked outside the workspace"),
                },
                Route::None => tracing::warn!("a link of another scheme was not opened"),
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

/// A link with words of its own, `[label](target)`, drawn as one piece so the pointer
/// over it can show where it goes: a file's or folder's full path in a tooltip, and a web
/// page's site, title and description in a card (`appearance.link_previews`), which the
/// core reads as text. A bare address that names a pull request is its chip instead.
pub(super) struct LinkPreview;

/// The cards' text by address, as the core answered; none while it reads or when the page
/// says nothing of itself. The core keeps answers too; this keeps the window from asking
/// again for every hover.
#[derive(Default)]
struct Previews(std::collections::HashMap<String, Option<dusk_protocol::system::LinkPreview>>);

impl Global for Previews {}

/// The most addresses kept; past it the window forgets them all and asks again.
const MAX_PREVIEWS: usize = 256;

impl MarkdownPlugin for LinkPreview {
    fn name(&self) -> &str {
        "dusk-link-preview"
    }

    fn parse(
        &self,
        node: &markdown_ast::Node,
        _: &MarkdownParseContext<'_>,
    ) -> Option<MarkdownNode> {
        let markdown_ast::Node::Link(link) = node else {
            return None;
        };
        let [markdown_ast::Node::Text(label)] = link.children.as_slice() else {
            return None;
        };
        let target = match route(&link.url, Links::Paths) {
            Route::File(path) => Target::File(path),
            Route::Web if is_web(&link.url) => Target::Web(link.url.clone()),
            _ => return None,
        };
        // Two links to one place in a text are two elements.
        let at = link
            .position
            .as_ref()
            .map_or(0, |position| position.start.offset);
        Some(MarkdownNode::new(self.name(), (target, at)).text(label.value.clone()))
    }

    fn render_inline(
        &self,
        node: &MarkdownNode,
        _: &InlineRenderContext,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<InlineElement> {
        let (target, at) = node.data::<(Target, usize)>()?;
        let label = node.as_text().to_owned();
        let id = SharedString::from(format!("link-{at}-{}", target.address()));
        if let Target::Web(url) = target
            && label == *url
            && let Some(chip) = super::pull_link::for_url(url, window, cx)
        {
            let url = url.clone();
            return Some(InlineElement::new(
                div()
                    .id(id)
                    .focusable_row(cx)
                    .owns_press()
                    .role(Role::Link)
                    .on_press("chat.pull_link", move |event, _, cx| {
                        if primary(event) {
                            cx.open_url(&url);
                        }
                    })
                    .child(chip),
            ));
        }
        let opened = target.clone();
        let link = cx.theme().link;
        let trigger = div()
            .id(id.clone())
            .focusable_row(cx)
            .role(Role::Link)
            .relative()
            .rounded_sm()
            .text_color(link)
            .underline()
            .cursor_pointer()
            // Lit softly under the pointer, faded in and out rather than switched.
            .child(
                crate::ui::hover::wash(link.opacity(0.14))
                    .paced(crate::ui::motion::LINK_HOVER)
                    .over_edge()
                    .rounded_sm(),
            )
            .child(label)
            .on_press("chat.link", move |event, window, cx| {
                if !primary(event) {
                    return;
                }
                match &opened {
                    Target::Web(url) => cx.open_url(url),
                    Target::File(path) => match Workspace::of(window, cx) {
                        Some(workspace) => workspace.update(cx, |ws, cx| {
                            ws.open_link(path, event.modifiers().platform, cx)
                        }),
                        None => tracing::warn!("a file link was clicked outside the workspace"),
                    },
                }
            });
        let url = match target {
            Target::File(path) => {
                let (asked, path) = (path.clone(), path.clone());
                let trigger = trigger
                    .on_hover(move |hovered, window, cx| {
                        if *hovered && let Some(workspace) = Workspace::of(window, cx) {
                            workspace.update(cx, |ws, cx| ws.ask_link(&asked, cx));
                        }
                    })
                    .tooltip(move |window, cx| {
                        let full = Workspace::of(window, cx)
                            .map_or_else(|| path.clone(), |ws| ws.read(cx).link_path(&path, cx));
                        Tooltip::new(full).build(window, cx)
                    });
                return Some(InlineElement::new(trigger));
            }
            Target::Web(url) => url.clone(),
        };
        let shown = Workspace::of(window, cx).is_some_and(|ws| ws.read(cx).status.link_previews);
        if !shown {
            return Some(InlineElement::new(trigger));
        }
        let asked = url.clone();
        Some(InlineElement::new(
            HoverCard::new(id)
                .anchor(Anchor::TopLeft)
                .open_delay(Duration::from_millis(400))
                .trigger(trigger)
                .on_open_change(move |open, window, cx| {
                    if *open {
                        ask(&asked, window, cx);
                    }
                })
                .content(move |_, _, cx| card(&url, cx)),
        ))
    }
}

/// Where a link goes.
#[derive(Clone)]
enum Target {
    /// A path, as written: the workspace resolves it.
    File(String),
    Web(String),
}

impl Target {
    fn address(&self) -> &str {
        match self {
            Self::File(path) => path,
            Self::Web(url) => url,
        }
    }
}

/// Asks the core for `url`'s preview once; the card is drawn again when it comes.
fn ask(url: &str, window: &mut Window, cx: &mut App) {
    let previews = &mut cx.default_global::<Previews>().0;
    if previews.contains_key(url) {
        return;
    }
    if previews.len() >= MAX_PREVIEWS {
        previews.clear();
    }
    previews.insert(url.to_owned(), None);
    let Some(workspace) = Workspace::of(window, cx) else {
        return;
    };
    let url = url.to_owned();
    workspace.update(cx, |ws, cx| {
        let asked = url.clone();
        ws.core.call(
            cx,
            move |client| async move { client.link_preview(&asked).await },
            move |_, preview, cx| {
                cx.default_global::<Previews>()
                    .0
                    .insert(url, preview.ok().flatten());
                cx.refresh_windows();
            },
        );
    });
}

/// The card under the pointer: the site and a way to open it, then what the page says of
/// itself, as text.
fn card(url: &str, cx: &App) -> Div {
    let theme = cx.theme();
    let host = site_of(url);
    let preview = cx
        .try_global::<Previews>()
        .and_then(|previews| previews.0.get(url))
        .and_then(Option::as_ref);
    let opened = url.to_owned();
    let site = div()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .px_3()
        .py_2()
        .child(widgets::icon(IconName::Globe, theme.muted_foreground))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .small()
                .text_color(theme.muted_foreground)
                .child(host.to_owned()),
        )
        .child(
            Button::new("link-preview-open")
                .ghost()
                .small()
                .label("Open")
                .icon(IconName::ExternalLink)
                .on_press("chat.link_preview_open", move |_, _, cx| {
                    cx.open_url(&opened)
                }),
        );
    div()
        .w(px(340.))
        .flex()
        .flex_col()
        // The card is drawn inside the link and would take its underline and color.
        .text_decoration_0()
        .text_color(theme.foreground)
        .child(site)
        .children(preview.map(|preview| {
            div()
                .flex()
                .flex_col()
                .gap_1()
                .px_3()
                .pt_2()
                .pb_3()
                .border_t_1()
                .border_color(theme.border)
                .when(!preview.title.is_empty(), |text| {
                    text.child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .line_clamp(2)
                            .text_ellipsis()
                            .child(preview.title.clone()),
                    )
                })
                .when(!preview.description.is_empty(), |text| {
                    text.child(
                        div()
                            .small()
                            .text_color(theme.muted_foreground)
                            .line_clamp(2)
                            .text_ellipsis()
                            .child(preview.description.clone()),
                    )
                })
        }))
}

/// The host of an http(s) address, as the card names the site.
fn site_of(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    authority.rsplit('@').next().unwrap_or(authority)
}

/// What a click on a link does.
#[derive(Debug, PartialEq, Eq)]
enum Route {
    /// Opens in the default browser or mail app.
    Web,
    /// Shows the file in Finder, or with Cmd opens it.
    File(String),
    /// A scheme not ours to open, or a path in a third party's text.
    None,
}

fn route(url: &str, links: Links) -> Route {
    if is_web(url) || url.starts_with("mailto:") {
        Route::Web
    } else if let Some(path) = file_link(url).filter(|_| links == Links::Paths) {
        Route::File(path)
    } else {
        Route::None
    }
}

/// A left click, or Return on a focused link: the view hands right and middle clicks
/// too, and a right click must not open what it points at.
fn primary(event: &ClickEvent) -> bool {
    match event {
        ClickEvent::Mouse(click) => click.up.button == MouseButton::Left,
        ClickEvent::Keyboard(_) => true,
        ClickEvent::Touch(touch) => !touch.long_press,
    }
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
    fn a_click_opens_the_web_and_shows_a_file() {
        assert_eq!(route("https://example.com/a", Links::Paths), Route::Web);
        assert_eq!(route("http://example.com", Links::Web), Route::Web);
        assert_eq!(route("mailto:a@b.c", Links::Paths), Route::Web);
        assert_eq!(
            route("dusk-file:src/a.rs:4", Links::Paths),
            Route::File("src/a.rs:4".into())
        );
        assert_eq!(
            route("file:///tmp/dir", Links::Paths),
            Route::File("/tmp/dir".into())
        );
        // A third party's text opens no path, and no other scheme opens at all.
        assert_eq!(route("file:///etc/passwd", Links::Web), Route::None);
        assert_eq!(route("vscode://file/x", Links::Paths), Route::None);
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
