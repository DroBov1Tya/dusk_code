//! What a web link's page says of itself, for the card a client shows under the pointer:
//! its title and description, read as text from the start of the page. Nothing of the
//! page runs and no picture of it is fetched.
//!
//! The reader asked for nothing, so the fetch is kept small: only public addresses (the
//! name resolved, checked and pinned for each hop, as for a store list), no cookies or
//! credentials, at most four redirects, a few seconds in all and the first 256 KiB of an
//! HTML page. Answers are kept for an hour, so a link hovered again asks nothing.

use std::{
    collections::HashMap,
    sync::LazyLock,
    time::{Duration, Instant},
};

use dusk_protocol::system::LinkPreview;
use parking_lot::Mutex;
use regex::Regex;
use reqwest::{Client, Url, header};

/// The whole fetch, redirects and reading included.
const TIMEOUT: Duration = Duration::from_secs(4);
/// The metadata is in the head, near the start of a page.
const LIMIT: usize = 256 * 1024;
const MAX_REDIRECTS: usize = 4;
/// The longest title or description kept, in characters.
const MAX_TEXT: usize = 300;
const KEPT_FOR: Duration = Duration::from_secs(60 * 60);
const MAX_KEPT: usize = 512;

/// An answer and when it was read, misses too.
type Kept = (Instant, Option<LinkPreview>);

/// Answers by address, for `KEPT_FOR`.
static KEPT: LazyLock<Mutex<HashMap<String, Kept>>> = LazyLock::new(Mutex::default);

/// The preview of `address`, from what was kept or read now; none for an address that is
/// not a plain public http(s) one, a page that is not HTML or says nothing of itself.
pub async fn link_preview(address: &str) -> Option<LinkPreview> {
    let address = address.trim();
    if let Some((at, kept)) = KEPT.lock().get(address)
        && at.elapsed() < KEPT_FOR
    {
        return kept.clone();
    }
    let read = tokio::time::timeout(TIMEOUT, fetch(address))
        .await
        .ok()
        .flatten();
    let mut kept = KEPT.lock();
    if kept.len() >= MAX_KEPT {
        kept.retain(|_, (at, _)| at.elapsed() < KEPT_FOR);
        if kept.len() >= MAX_KEPT {
            kept.clear();
        }
    }
    kept.insert(address.to_owned(), (Instant::now(), read.clone()));
    read
}

async fn fetch(address: &str) -> Option<LinkPreview> {
    let mut url = Url::parse(address).ok()?;
    url.set_fragment(None);
    for _ in 0..=MAX_REDIRECTS {
        if !matches!(url.scheme(), "http" | "https")
            || !url.username().is_empty()
            || url.password().is_some()
        {
            return None;
        }
        let host = url.host_str()?.trim_matches(['[', ']']).to_owned();
        let port = url.port_or_known_default()?;
        // Checked and pinned, so neither the page nor a second lookup can lead the core
        // to this machine or a private network.
        let addresses = super::public::resolve(&host, port).await.ok()?;
        let mut response = Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .resolve_to_addrs(&host, &addresses)
            .user_agent(concat!(
                "duskcode/",
                env!("CARGO_PKG_VERSION"),
                " (link preview)"
            ))
            .build()
            .ok()?
            .get(url.clone())
            .header(header::ACCEPT, "text/html")
            .send()
            .await
            .ok()?;
        if response.status().is_redirection() {
            let next = response.headers().get(header::LOCATION)?.to_str().ok()?;
            url = url.join(next).ok()?;
            url.set_fragment(None);
            continue;
        }
        let html = response
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|kind| kind.to_str().ok())
            .is_some_and(|kind| kind.to_ascii_lowercase().starts_with("text/html"));
        if !response.status().is_success() || !html {
            return None;
        }
        let mut start = Vec::new();
        while start.len() < LIMIT {
            let Some(chunk) = response.chunk().await.ok()? else {
                break;
            };
            let room = LIMIT - start.len();
            start.extend_from_slice(&chunk[..chunk.len().min(room)]);
        }
        return metadata(&String::from_utf8_lossy(&start));
    }
    None
}

/// The title and description in a page's start: `<title>`, else `og:title`, and
/// `description`, else `og:description`.
fn metadata(html: &str) -> Option<LinkPreview> {
    static TITLE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?is)<title\b[^>]*>([^<]*)</title\s*>").expect("title pattern")
    });
    static META: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?is)<meta\s+([^>]*)>").expect("meta pattern"));
    static ATTRIBUTE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?i)\b([\w:-]+)\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s"'=<>]+))"#)
            .expect("attribute pattern")
    });
    let mut metas: HashMap<String, String> = HashMap::new();
    for tag in META.captures_iter(html) {
        let (mut name, mut content) = (None, None);
        for attribute in ATTRIBUTE.captures_iter(&tag[1]) {
            let value = attribute
                .get(2)
                .or_else(|| attribute.get(3))
                .or_else(|| attribute.get(4))
                .map_or("", |found| found.as_str());
            match attribute[1].to_ascii_lowercase().as_str() {
                "name" | "property" => name = Some(value.to_ascii_lowercase()),
                "content" => content = Some(value),
                _ => {}
            }
        }
        if let (Some(name), Some(content)) = (name, content) {
            metas.entry(name).or_insert_with(|| clean(content));
        }
    }
    let meta = |names: &[&str]| {
        names
            .iter()
            .find_map(|name| metas.get(*name).filter(|text| !text.is_empty()).cloned())
            .unwrap_or_default()
    };
    let title = TITLE
        .captures(html)
        .map(|found| clean(&found[1]))
        .filter(|title| !title.is_empty())
        .unwrap_or_else(|| meta(&["og:title"]));
    let description = meta(&["description", "og:description"]);
    (!title.is_empty() || !description.is_empty()).then_some(LinkPreview { title, description })
}

/// `text` with its entities read and its spaces folded, cut to `MAX_TEXT` characters.
fn clean(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let entity = rest[1..]
            .find(';')
            .filter(|end| *end <= 8)
            .and_then(|end| Some((decode(&rest[1..=end])?, end + 2)));
        match entity {
            Some((character, length)) => {
                out.push(character);
                rest = &rest[length..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(MAX_TEXT)
        .collect()
}

/// The character an entity such as `amp` or `#39` names, without its `&` and `;`.
fn decode(entity: &str) -> Option<char> {
    let number = |digits: &str, radix| u32::from_str_radix(digits, radix).ok();
    match entity {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        "nbsp" => Some(' '),
        _ => entity
            .strip_prefix("#x")
            .or_else(|| entity.strip_prefix("#X"))
            .and_then(|hex| number(hex, 16))
            .or_else(|| {
                entity
                    .strip_prefix('#')
                    .and_then(|digits| number(digits, 10))
            })
            .and_then(char::from_u32)
            .filter(|character| !character.is_control()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_title_and_description_with_attributes_in_either_order() {
        let html = r#"<TITLE> Dusk &amp;
        Workshop </TITLE><meta content="Browse the plugins &#8212; signed" property="og:description">"#;
        let preview = metadata(html).unwrap();
        assert_eq!(preview.title, "Dusk & Workshop");
        assert_eq!(preview.description, "Browse the plugins \u{2014} signed");
    }

    #[test]
    fn a_page_without_a_title_uses_its_open_graph_one_and_a_bare_page_has_none() {
        let html =
            r#"<meta property="og:title" content="Card"><meta name="Description" content="Text">"#;
        let preview = metadata(html).unwrap();
        assert_eq!(
            (preview.title.as_str(), preview.description.as_str()),
            ("Card", "Text")
        );
        assert!(metadata("<html><body>hi</body></html>").is_none());
        assert_eq!(clean("a &bogus; &#0; b"), "a &bogus; &#0; b");
    }

    #[tokio::test]
    async fn a_preview_never_contacts_this_machine() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}/preview", listener.local_addr().unwrap());
        assert!(link_preview(&address).await.is_none());
        assert!(link_preview("file:///etc/passwd").await.is_none());
        assert!(
            tokio::time::timeout(Duration::from_millis(50), listener.accept())
                .await
                .is_err()
        );
    }
}
