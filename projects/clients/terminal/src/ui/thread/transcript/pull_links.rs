//! A link in an answer to one of the chat's own pull requests gets a chip after it: its
//! number and where it stands, `{{accent: #12 merged}}`, which the markdown draws as a
//! label. The link stays as written, so the terminal still opens it. Only the pull
//! requests the core keeps for the chat count; any other link is left alone.

use std::{borrow::Cow, cell::RefCell};

use dusk_protocol::{
    project::{PullState, ThreadPull},
    thread::Tone,
};

/// A known pull request: what its page starts with, its number, and its chip.
struct Known {
    prefix: String,
    number: u64,
    chip: String,
}

thread_local! {
    /// The shown chat's pull requests, set before each layout, and a stamp of them.
    static KNOWN: RefCell<(Vec<Known>, u64)> = const { RefCell::new((Vec::new(), 0)) };
}

/// Takes the shown chat's pull requests for the next layout.
pub fn set(pulls: &[ThreadPull]) {
    use std::hash::{Hash, Hasher};
    let known: Vec<Known> = pulls.iter().filter_map(known).collect();
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    for pull in &known {
        (&pull.prefix, pull.number, &pull.chip).hash(&mut hash);
    }
    KNOWN.with(|cell| *cell.borrow_mut() = (known, hash.finish()));
}

/// Changes when the chips would: an entry drawn with older ones is laid out again.
pub fn stamp() -> u64 {
    KNOWN.with(|cell| cell.borrow().1)
}

/// `text` with a chip after each link to a known pull request.
pub fn mark(text: &str) -> Cow<'_, str> {
    KNOWN.with(|cell| {
        let known = &cell.borrow().0;
        match known.is_empty() || !text.contains("://") {
            true => Cow::Borrowed(text),
            false => chips(text, known),
        }
    })
}

fn known(kept: &ThreadPull) -> Option<Known> {
    let url = kept.url.trim_end_matches('/');
    let digits = url.len() - url.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    let prefix = &url[..url.len() - digits];
    if !prefix.starts_with("https://") || !prefix.ends_with('/') || digits == 0 {
        return None;
    }
    let (word, tone) = match kept.pull.as_ref().map(|pull| pull.state) {
        Some(PullState::Open) => ("open", Tone::Success),
        Some(PullState::Merged) => ("merged", Tone::Accent),
        Some(PullState::Draft) => ("draft", Tone::Neutral),
        Some(PullState::Closed) => ("closed", Tone::Neutral),
        None => ("state unknown", Tone::Neutral),
    };
    Some(Known {
        prefix: prefix.to_ascii_lowercase(),
        number: kept.number,
        chip: format!(" {{{{{}: #{} {word}}}}}", tone.name(), kept.number),
    })
}

/// The chips go where the markdown draws labels: not in a fenced block or a `code` span,
/// where they would show as written and be copied with the code, and not inside the
/// `(...)` of a `[text](url)` or the `<...>` of an autolink, but after them.
fn chips<'a>(text: &'a str, known: &[Known]) -> Cow<'a, str> {
    // ASCII lowering keeps every byte where it was, so an index in one is one in the other.
    let lower = text.to_ascii_lowercase();
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    let mut in_fence = false;
    let mut line_start = 0;
    for line in text.split_inclusive('\n') {
        let base = line_start;
        line_start += line.len();
        // A fence toggles as the markdown's does: a line starting with three backticks.
        if line.trim_start().starts_with("```") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence || !line.contains("://") {
            continue;
        }
        let code = code_spans(line);
        let mut from = 0;
        while let Some(found) = lower[base + from..base + line.len()].find("https://") {
            let start = from + found;
            // The link runs to a space or a mark that closes it.
            let end = line[start..]
                .find(|c: char| c.is_whitespace() || matches!(c, ')' | ']' | '>' | '"' | '`'))
                .map_or(line.len(), |at| start + at);
            from = end.max(start + 1);
            if code.iter().any(|span| span.contains(&start)) {
                continue;
            }
            let link = &lower[base + start..base + end];
            let hit = known.iter().find(|pull| {
                link.strip_prefix(&pull.prefix).is_some_and(|rest| {
                    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
                    rest[..digits].parse::<u64>().ok() == Some(pull.number)
                        && !rest[digits..].starts_with(|c: char| c.is_alphanumeric())
                })
            });
            let Some(pull) = hit else {
                continue;
            };
            let before = &line[..start];
            let after = &line[end..];
            let at = if before.ends_with("](") && after.starts_with(')')
                || before.ends_with('<') && after.starts_with('>')
            {
                // After the destination's closing mark, so the link stays whole.
                end + 1
            } else {
                // A sentence's end is not part of the link.
                start + link.trim_end_matches(['.', ',', ';', ':', '!', '?']).len()
            };
            out.push_str(&text[copied..base + at]);
            out.push_str(&pull.chip);
            copied = base + at;
            from = from.max(at);
        }
    }
    match copied {
        0 => Cow::Borrowed(text),
        _ => {
            out.push_str(&text[copied..]);
            Cow::Owned(out)
        }
    }
}

/// The byte ranges of a line's `code` spans, paired as the markdown pairs them: a
/// backtick opens, the next closes, and one left alone opens nothing.
fn code_spans(line: &str) -> Vec<std::ops::Range<usize>> {
    let ticks: Vec<usize> = line.match_indices('`').map(|(at, _)| at).collect();
    ticks
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| pair[0]..pair[1] + 1)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pull(number: u64, state: Option<PullState>) -> ThreadPull {
        ThreadPull {
            repository: "o/r".into(),
            number,
            pull: state.map(|state| dusk_protocol::project::PullStatus {
                number,
                title: String::new(),
                state,
                branch: String::new(),
                author: String::new(),
                created: None,
                updated: None,
                added: 0,
                removed: 0,
                files: None,
                url: String::new(),
                checks_url: String::new(),
                checks: Default::default(),
            }),
            url: format!("https://github.com/o/r/pull/{number}"),
        }
    }

    /// Only the chat's own pull requests get a chip, after the link and before the end
    /// of a sentence; other numbers and repositories are left as written.
    #[test]
    fn links_to_the_chats_pulls_get_a_chip() {
        set(&[pull(12, Some(PullState::Merged)), pull(3, None)]);
        let text = "Opened https://github.com/o/r/pull/12. Also https://GitHub.com/o/r/pull/3/files \
            but not https://github.com/o/r/pull/123 or https://github.com/x/r/pull/12.";
        assert_eq!(
            mark(text),
            "Opened https://github.com/o/r/pull/12 {{accent: #12 merged}}. Also \
             https://GitHub.com/o/r/pull/3/files {{neutral: #3 state unknown}} \
             but not https://github.com/o/r/pull/123 or https://github.com/x/r/pull/12."
        );
        // The markdown draws the chip as a label of its own.
        let drawn = crate::ui::text::markdown::render(&mark(text), 200);
        assert!(
            drawn[0]
                .spans
                .iter()
                .any(|span| span.content.contains("#12 merged") && span.style.bg.is_some()),
            "{drawn:?}"
        );
        let plain = "no links here";
        assert!(matches!(mark(plain), Cow::Borrowed(_)));
        let before = stamp();
        set(&[pull(12, Some(PullState::Open))]);
        assert_ne!(stamp(), before);
        set(&[]);
        assert_eq!(mark(text), text);
    }

    /// Code stays as written, so a copy of it has no chip; a markdown link or an
    /// autolink keeps its destination whole and gets the chip after it.
    #[test]
    fn code_and_link_destinations_keep_their_text() {
        set(&[pull(12, Some(PullState::Merged))]);
        let url = "https://github.com/o/r/pull/12";
        let fenced = format!("Run:\n```\ngh pr view {url}\n```\nthen {url}");
        assert_eq!(
            mark(&fenced),
            format!("Run:\n```\ngh pr view {url}\n```\nthen {url} {{{{accent: #12 merged}}}}")
        );
        let inline = format!("Run `gh pr view {url}` now");
        assert_eq!(mark(&inline), inline);
        assert_eq!(
            mark(&format!("See [the change]({url}).")),
            format!("See [the change]({url}) {{{{accent: #12 merged}}}}.")
        );
        assert_eq!(
            mark(&format!("See <{url}>")),
            format!("See <{url}> {{{{accent: #12 merged}}}}")
        );
        // A lone backtick opens no code.
        assert_eq!(
            mark(&format!("a ` and {url}")),
            format!("a ` and {url} {{{{accent: #12 merged}}}}")
        );
        set(&[]);
    }
}
