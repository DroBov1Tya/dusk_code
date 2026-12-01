//! The rules that find keys: well-known prefixes, JSON web tokens, private key blocks,
//! `Bearer` tokens and values of names such as `API_KEY`. All work on bytes; every
//! prefix and every alphabet is ASCII, so a span starts and ends on character bounds.

use super::KeySpan;

/// Characters of a key shown after its prefix while hidden.
const SHOWN_AFTER_PREFIX: usize = 3;

/// The shortest random-looking value of a name such as `API_KEY` taken for a key.
const MIN_VALUE: usize = 16;

/// Words that make a name one whose value is a secret.
const SECRET_NAMES: [&str; 5] = ["key", "token", "secret", "password", "passwd"];

const PEM_BEGIN: &[u8] = b"-----BEGIN ";
const PEM_END: &[u8] = b"-----END ";
const PEM_DASHES: &[u8] = b"-----";

/// Letters, digits, `_` and `-`: the alphabet of most keys.
fn url(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_' || c == b'-'
}

fn alnum(c: u8) -> bool {
    c.is_ascii_alphanumeric()
}

fn alnum_underscore(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_'
}

fn alnum_dash(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'-'
}

fn upper_alnum(c: u8) -> bool {
    c.is_ascii_uppercase() || c.is_ascii_digit()
}

/// What a token after `Bearer` or a named value may hold: base64 and URL-safe characters.
fn token_char(c: u8) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b'.' | b'~' | b'+' | b'/' | b'=')
}

/// A known prefix and the shape of what follows it.
struct Prefix {
    literal: &'static [u8],
    alphabet: fn(u8) -> bool,
    /// The fewest characters after the prefix.
    min: usize,
    /// For keys of one length: exactly this many after the prefix.
    exact: bool,
    check: Check,
}

#[derive(Clone, Copy)]
enum Check {
    /// What follows must look random.
    Random,
    /// What follows must hold a digit (AWS ids are upper case only).
    Digit,
}

const fn prefix(literal: &'static [u8], alphabet: fn(u8) -> bool, min: usize) -> Prefix {
    Prefix {
        literal,
        alphabet,
        min,
        exact: false,
        check: Check::Random,
    }
}

/// Longer literals first, so `sk-proj-` keeps its whole prefix visible.
const PREFIXES: &[Prefix] = &[
    prefix(b"sk-proj-", url, 20),
    prefix(b"sk-svcacct-", url, 20),
    prefix(b"sk-admin-", url, 20),
    prefix(b"sk-ant-", url, 20),
    prefix(b"sk-or-", url, 20),
    prefix(b"sk-", url, 20),
    prefix(b"sk_live_", alnum, 16),
    prefix(b"sk_test_", alnum, 16),
    prefix(b"rk_live_", alnum, 16),
    prefix(b"rk_test_", alnum, 16),
    prefix(b"pk_live_", alnum, 16),
    prefix(b"github_pat_", alnum_underscore, 22),
    prefix(b"ghp_", alnum, 30),
    prefix(b"gho_", alnum, 30),
    prefix(b"ghu_", alnum, 30),
    prefix(b"ghs_", alnum, 30),
    prefix(b"ghr_", alnum, 30),
    prefix(b"glpat-", url, 20),
    prefix(b"xoxb-", alnum_dash, 20),
    prefix(b"xoxp-", alnum_dash, 20),
    prefix(b"xapp-", alnum_dash, 20),
    Prefix {
        literal: b"AKIA",
        alphabet: upper_alnum,
        min: 16,
        exact: true,
        check: Check::Digit,
    },
    Prefix {
        literal: b"ASIA",
        alphabet: upper_alnum,
        min: 16,
        exact: true,
        check: Check::Digit,
    },
    Prefix {
        literal: b"AIza",
        alphabet: url,
        min: 35,
        exact: true,
        check: Check::Random,
    },
    prefix(b"hf_", alnum, 30),
    prefix(b"nvapi-", url, 20),
    prefix(b"gsk_", alnum, 20),
    prefix(b"r8_", alnum, 20),
];

/// Every key in `text`, in order and apart. `growing` holds a key-like token at the end.
pub(super) fn find(text: &str, growing: bool) -> Vec<KeySpan> {
    let bytes = text.as_bytes();
    let mut spans = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let found = match starts_token(bytes, at) {
            true => token_at(bytes, at, growing),
            false => None,
        }
        .or_else(|| named_value(bytes, at, growing));
        match found {
            Some(span) => {
                at = span.end.max(at + 1);
                spans.push(span);
            }
            None => at += 1,
        }
    }
    spans
}

/// Whether a token may start at `at`: not inside a word, a path, a base64 run or a
/// dotted name, where a prefix such as `sk-` is only part of something else.
fn starts_token(bytes: &[u8], at: usize) -> bool {
    at == 0
        || !(bytes[at - 1].is_ascii_alphanumeric()
            || matches!(bytes[at - 1], b'_' | b'-' | b'+' | b'/' | b'\\' | b'.'))
}

/// A key of any shape starting at `at`.
fn token_at(bytes: &[u8], at: usize, growing: bool) -> Option<KeySpan> {
    prefixed(bytes, at, growing)
        .or_else(|| jwt(bytes, at, growing))
        .or_else(|| pem(bytes, at))
        .or_else(|| bearer(bytes, at, growing))
}

fn run(bytes: &[u8], from: usize, alphabet: fn(u8) -> bool) -> usize {
    bytes[from..]
        .iter()
        .position(|c| !alphabet(*c))
        .map_or(bytes.len(), |n| from + n)
}

fn kept(start: usize, end: usize, visible: usize) -> KeySpan {
    KeySpan {
        start,
        end,
        keep: visible.min(end - start),
    }
}

fn prefixed(bytes: &[u8], at: usize, growing: bool) -> Option<KeySpan> {
    let rule = PREFIXES
        .iter()
        .find(|rule| bytes[at..].starts_with(rule.literal))?;
    let body = at + rule.literal.len();
    let end = run(bytes, body, rule.alphabet);
    let visible = rule.literal.len() + SHOWN_AFTER_PREFIX;
    if growing && end == bytes.len() && end > body {
        return Some(kept(at, end, visible));
    }
    let len = end - body;
    let shaped = match rule.exact {
        true => len == rule.min,
        false => len >= rule.min,
    };
    let checked = match rule.check {
        Check::Random => random(&bytes[body..end]),
        Check::Digit => bytes[body..end].iter().any(u8::is_ascii_digit),
    };
    (shaped && checked).then(|| kept(at, end, visible))
}

/// A JSON web token: three base64url parts, the first two JSON objects (`eyJ`).
fn jwt(bytes: &[u8], at: usize, growing: bool) -> Option<KeySpan> {
    const MIN_PART: usize = 10;
    if !bytes[at..].starts_with(b"eyJ") {
        return None;
    }
    let visible = 3 + SHOWN_AFTER_PREFIX;
    let header = run(bytes, at, url);
    let held = |end: usize| (growing && end == bytes.len()).then(|| kept(at, end, visible));
    if header - at < MIN_PART || bytes.get(header) != Some(&b'.') {
        return held(header);
    }
    let payload_start = header + 1;
    if !bytes[payload_start..].starts_with(b"eyJ") {
        return held(payload_start);
    }
    let payload = run(bytes, payload_start, url);
    if payload - payload_start < MIN_PART || bytes.get(payload) != Some(&b'.') {
        return held(payload);
    }
    let signature = run(bytes, payload + 1, url);
    match signature - payload > MIN_PART {
        true => Some(kept(at, signature, visible)),
        false => held(signature),
    }
}

/// A private key block, whole: from its BEGIN line to the end of its END line. A block
/// with no END line (cut off, or still coming) runs as far as its base64 lines go.
fn pem(bytes: &[u8], at: usize) -> Option<KeySpan> {
    if !bytes[at..].starts_with(PEM_BEGIN) {
        return None;
    }
    let label_start = at + PEM_BEGIN.len();
    let label_end = label_start + find_bytes(&bytes[label_start..], PEM_DASHES)?;
    let label = &bytes[label_start..label_end];
    if !label.ends_with(b"PRIVATE KEY") || label.contains(&b'\n') {
        return None;
    }
    let header_end = label_end + PEM_DASHES.len();
    let end = match find_bytes(&bytes[header_end..], PEM_END) {
        Some(offset) => {
            let end_label = header_end + offset + PEM_END.len();
            match find_bytes(&bytes[end_label..], PEM_DASHES) {
                Some(dashes) => end_label + dashes + PEM_DASHES.len(),
                None => bytes.len(),
            }
        }
        None => base64_lines_end(bytes, header_end),
    };
    Some(kept(at, end, header_end - at))
}

/// Where the base64 lines after a PEM header stop: at the first line holding anything
/// else, an empty line, or the end of the text.
fn base64_lines_end(bytes: &[u8], from: usize) -> usize {
    let base64 = |c: &u8| c.is_ascii_alphanumeric() || matches!(c, b'+' | b'/' | b'=');
    let mut end = from;
    let mut line_start = from;
    loop {
        if bytes.get(line_start) == Some(&b'\r') {
            line_start += 1;
        }
        if bytes.get(line_start) == Some(&b'\n') {
            line_start += 1;
        }
        let line_end = bytes[line_start..]
            .iter()
            .position(|c| *c == b'\n' || *c == b'\r')
            .map_or(bytes.len(), |n| line_start + n);
        let line = &bytes[line_start..line_end];
        if line.is_empty() || !line.iter().all(base64) {
            return end;
        }
        end = line_end;
        if line_end == bytes.len() {
            return end;
        }
        line_start = line_end;
    }
}

fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

/// The token after `Bearer `, as in an `Authorization` header.
fn bearer(bytes: &[u8], at: usize, growing: bool) -> Option<KeySpan> {
    const WORD: &[u8] = b"bearer";
    let word = bytes.get(at..at + WORD.len())?;
    if !word.eq_ignore_ascii_case(WORD) {
        return None;
    }
    let mut start = at + WORD.len();
    if !matches!(bytes.get(start), Some(b' ' | b'\t')) {
        return None;
    }
    while matches!(bytes.get(start), Some(b' ' | b'\t')) {
        start += 1;
    }
    if start == bytes.len() {
        return None;
    }
    if let Some(span) = prefixed(bytes, start, growing).or_else(|| jwt(bytes, start, growing)) {
        return Some(span);
    }
    let end = run(bytes, start, token_char);
    let found = (growing && end == bytes.len() && end > start)
        || (end - start >= MIN_VALUE && random(&bytes[start..end]));
    found.then(|| kept(start, end, SHOWN_AFTER_PREFIX))
}

/// The value of a name such as `API_KEY=…`, `"api_key": "…"` or `token: …`, found at the
/// `=` or `:` between them, when the name says secret and the value looks random.
fn named_value(bytes: &[u8], at: usize, growing: bool) -> Option<KeySpan> {
    let sign = bytes[at];
    if sign != b'=' && sign != b':' {
        return None;
    }
    let mut name_end = at;
    while name_end > 0 && matches!(bytes[name_end - 1], b' ' | b'\t') {
        name_end -= 1;
    }
    if name_end > 0 && matches!(bytes[name_end - 1], b'"' | b'\'') {
        name_end -= 1;
    }
    let name_start = bytes[..name_end]
        .iter()
        .rposition(|c| !(c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b'.')))
        .map_or(0, |n| n + 1);
    let name = std::str::from_utf8(&bytes[name_start..name_end])
        .ok()?
        .to_ascii_lowercase();
    if !SECRET_NAMES.iter().any(|word| name.contains(word)) {
        return None;
    }
    let mut start = at + 1;
    if sign == b'=' && bytes.get(start) == Some(&b'=') {
        return None;
    }
    while matches!(bytes.get(start), Some(b' ' | b'\t')) {
        start += 1;
    }
    if matches!(bytes.get(start), Some(b'"' | b'\'')) {
        start += 1;
    }
    if start >= bytes.len() {
        return None;
    }
    if let Some(span) = token_at(bytes, start, growing) {
        return Some(span);
    }
    if matches!(bytes[start], b'/' | b'.' | b'~') {
        return None;
    }
    let end = run(bytes, start, token_char);
    let found = (growing && end == bytes.len() && end > start)
        || (end - start >= MIN_VALUE && random(&bytes[start..end]));
    found.then(|| kept(start, end, SHOWN_AFTER_PREFIX))
}

/// Whether a token looks generated rather than written: a long run without separators
/// that mixes letters and digits, and either both cases, or several digits among several
/// letters. Slugs such as `sk-implementation-plan-v2` and names with a year fail it.
fn random(body: &[u8]) -> bool {
    let count = |test: fn(&u8) -> bool| body.iter().filter(|c| test(c)).count();
    let digits = count(u8::is_ascii_digit);
    let upper = count(u8::is_ascii_uppercase);
    let lower = count(u8::is_ascii_lowercase);
    let mixed_run = body.split(|c| !c.is_ascii_alphanumeric()).any(|run| {
        run.len() >= 8
            && run.iter().any(u8::is_ascii_digit)
            && run.iter().any(u8::is_ascii_alphabetic)
    });
    mixed_run && ((upper > 0 && lower > 0) || (digits >= 4 && upper + lower >= 4))
}
