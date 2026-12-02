//! The vault on macOS, read and written by `/usr/bin/security`.
//!
//! The login keychain lets a program read an item without asking only when the program is
//! in the item's partition list. For code Apple did not sign that entry is the hash of one
//! build, whatever certificate signed it, so every update of duskcode was a new program and
//! the user was asked again. `security` is Apple's own and never changes for the keychain:
//! an item it made, it reads without a question for any version of any duskcode program.
//! What this gives up is small: a program of the same user could already get the keys by
//! starting duskcode itself.
//!
//! The tool takes commands on its input, so a secret is never in an argument list, but one
//! line holds 4096 bytes and what does not fit is run as the next command. The vault is
//! therefore kept as base64 text in parts that fit, under a head item that names the parts
//! and their digest. A change writes the other of two slots and then moves the head, so a
//! stop half way leaves the old vault whole.

use std::{
    io::Write,
    process::{Command, Stdio},
};

use anyhow::{Context, Result, anyhow, bail, ensure};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use dusk_protocol::text::sha256_hex;

const TOOL: &str = "/usr/bin/security";
/// The item that names the parts: `<slot>.<count>.<sha256 of the vault's text>`.
pub(super) const HEAD: &str = "store";
pub(super) const SLOTS: [char; 2] = ['a', 'b'];
/// Characters of base64 in one part; with the rest of its command, well inside a line.
const PART: usize = 2400;
const MAX_LINE: usize = 3500;
const MAX_PARTS: usize = 400;
/// `security` exits with the low byte of the error: errSecItemNotFound, -25300.
const NOT_FOUND: i32 = 44;

#[derive(Debug, PartialEq)]
pub(super) struct Head {
    pub slot: char,
    pub count: usize,
    digest: String,
}

impl Head {
    fn parse(text: &str) -> Option<Self> {
        let mut fields = text.split('.');
        let slot = fields.next()?;
        let count: usize = fields.next()?.parse().ok()?;
        let digest = fields.next()?;
        let slot = SLOTS.into_iter().find(|known| known.to_string() == slot)?;
        let shaped = fields.next().is_none()
            && (1..=MAX_PARTS).contains(&count)
            && digest.len() == 64
            && digest.bytes().all(|byte| byte.is_ascii_hexdigit());
        shaped.then(|| Self {
            slot,
            count,
            digest: digest.to_owned(),
        })
    }

    fn text(&self) -> String {
        format!("{}.{}.{}", self.slot, self.count, self.digest)
    }
}

pub(super) fn part_name(slot: char, index: usize) -> String {
    format!("{HEAD}.{slot}.{index}")
}

/// The vault's text as base64 parts.
fn split(text: &str) -> Result<Vec<String>> {
    let encoded = URL_SAFE_NO_PAD.encode(text);
    let parts: Vec<String> = encoded
        .as_bytes()
        .chunks(PART)
        .map(|chunk| String::from_utf8_lossy(chunk).into_owned())
        .collect();
    ensure!(
        (1..=MAX_PARTS).contains(&parts.len()),
        "the secrets are too large for the keychain"
    );
    Ok(parts)
}

/// The vault's text from its parts; an error when they are not what the head names.
fn join(head: &Head, parts: &[&str]) -> Result<String> {
    let damaged = || anyhow!("the keychain items of duskcode are damaged");
    ensure!(parts.len() == head.count, damaged());
    let bytes = URL_SAFE_NO_PAD
        .decode(parts.concat())
        .map_err(|_| damaged())?;
    let text = String::from_utf8(bytes).map_err(|_| damaged())?;
    ensure!(sha256_hex(text.as_bytes()) == head.digest, damaged());
    Ok(text)
}

/// One command line for `security -i`. The words are checked, not quoted: a word that
/// needed quoting, or a line too long, would be run as something else.
fn line(command: &str, service: &str, item: &str, value: Option<&str>) -> Result<String> {
    let plain = |word: &str| {
        !word.is_empty()
            && !word.starts_with('-')
            && word
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte))
    };
    ensure!(
        plain(service) && plain(item),
        "a keychain name the security tool cannot be given"
    );
    let mut text = format!("{command} -s {service} -a {item}");
    if let Some(value) = value {
        ensure!(
            plain(value.trim_start_matches('-')) || value.bytes().all(|byte| byte == b'-'),
            "a keychain value the security tool cannot be given"
        );
        // After `-w` the next word is the value even when it starts with a dash.
        text.push_str(" -w ");
        text.push_str(value);
    } else {
        text.push_str(" -w");
    }
    text.push('\n');
    ensure!(
        text.len() <= MAX_LINE,
        "a keychain line too long for the security tool"
    );
    Ok(text)
}

/// Runs the commands in one `security -i` and returns what it printed. Its error output is
/// dropped unread: it may quote a line, and a line may hold a part of the vault.
fn session(lines: &[String]) -> Result<String> {
    let mut child = Command::new(TOOL)
        .arg("-i")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .context("cannot start the security tool")?;
    let mut input = child
        .stdin
        .take()
        .context("the security tool has no input")?;
    // Writing everything before reading cannot block: lines that are answered are short
    // and all of them fit the pipe, and lines that carry a part are not answered.
    let written = lines
        .iter()
        .try_for_each(|line| input.write_all(line.as_bytes()));
    drop(input);
    let output = child
        .wait_with_output()
        .context("the security tool stopped")?;
    written.context("cannot write to the security tool")?;
    ensure!(
        output.status.success(),
        "the security tool refused the keychain ({})",
        output.status
    );
    String::from_utf8(output.stdout).map_err(|_| anyhow!("the security tool answered in no text"))
}

/// The head item, or `None` when the vault was never written by the tool.
pub(super) fn head(service: &str) -> Result<Option<Head>> {
    let command = line("find-generic-password", service, HEAD, None)?;
    let output = Command::new(TOOL)
        .args(command.split_whitespace())
        .stdin(Stdio::null())
        .output()
        .context("cannot start the security tool")?;
    if output.status.code() == Some(NOT_FOUND) {
        return Ok(None);
    }
    // Reading the head prints the head only, so this error output holds no secret.
    ensure!(
        output.status.success(),
        "cannot read the keychain: {}",
        String::from_utf8_lossy(&output.stderr)
            .lines()
            .next()
            .unwrap_or("the security tool failed")
    );
    let text = String::from_utf8_lossy(&output.stdout);
    match Head::parse(text.trim_end_matches('\n')) {
        Some(head) => Ok(Some(head)),
        None => bail!("the keychain items of duskcode are damaged"),
    }
}

fn read_parts(service: &str, slot: char, count: usize) -> Result<Vec<String>> {
    let lines = (0..count)
        .map(|index| {
            line(
                "find-generic-password",
                service,
                &part_name(slot, index),
                None,
            )
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(session(&lines)?.lines().map(str::to_owned).collect())
}

/// The vault's text, or `None` when the tool never wrote one.
pub(super) fn read(service: &str) -> Result<Option<String>> {
    let Some(head) = head(service)? else {
        return Ok(None);
    };
    let parts = read_parts(service, head.slot, head.count)?;
    let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
    join(&head, &parts).map(Some)
}

/// Writes the vault into the slot the head does not name, checks it there, and only then
/// moves the head. Returns the new head, so the caller can drop the parts it left behind.
pub(super) fn write(service: &str, text: &str) -> Result<Head> {
    // A head that cannot be read stops the change: its slot must not be written over.
    let slot = match head(service)? {
        Some(old) if old.slot == SLOTS[0] => SLOTS[1],
        _ => SLOTS[0],
    };
    let parts = split(text)?;
    let new = Head {
        slot,
        count: parts.len(),
        digest: sha256_hex(text.as_bytes()),
    };
    let lines = parts
        .iter()
        .enumerate()
        .map(|(index, part)| {
            line(
                "add-generic-password -U",
                service,
                &part_name(slot, index),
                Some(part),
            )
        })
        .collect::<Result<Vec<_>>>()?;
    session(&lines)?;
    let stored = read_parts(service, slot, new.count)?;
    ensure!(
        stored == parts,
        "the keychain did not keep what was written"
    );
    session(&[line(
        "add-generic-password -U",
        service,
        HEAD,
        Some(&new.text()),
    )?])?;
    Ok(new)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_vault_of_any_size_comes_back_from_its_parts() {
        for text in ["{}".to_owned(), "é\u{7f}\"\\ -x".repeat(4000)] {
            let parts = split(&text).unwrap();
            assert!(parts.iter().all(|part| part.len() <= PART));
            let head = Head {
                slot: 'a',
                count: parts.len(),
                digest: sha256_hex(text.as_bytes()),
            };
            let borrowed: Vec<&str> = parts.iter().map(String::as_str).collect();
            assert_eq!(join(&head, &borrowed).unwrap(), text);
            assert_eq!(Head::parse(&head.text()), Some(head));
            // Every part makes a line the tool reads as one command.
            for part in &parts {
                line(
                    "add-generic-password -U",
                    "duskcode",
                    "store.a.0",
                    Some(part),
                )
                .unwrap();
            }
        }
    }

    #[test]
    fn parts_that_are_not_what_the_head_names_are_refused() {
        let parts = split("one").unwrap();
        let borrowed: Vec<&str> = parts.iter().map(String::as_str).collect();
        let head = Head {
            slot: 'a',
            count: 1,
            digest: sha256_hex(b"two"),
        };
        assert!(join(&head, &borrowed).is_err());
        let head = Head {
            slot: 'a',
            count: 2,
            digest: sha256_hex(b"one"),
        };
        assert!(join(&head, &borrowed).is_err());
        for text in ["", "c.1.00", "a.0.", "a.x.ff", "a.1.zz", "a.1.ff.extra"] {
            assert_eq!(Head::parse(text), None, "{text}");
        }
    }

    #[test]
    fn a_word_that_would_be_another_command_is_refused() {
        assert!(line("find-generic-password", "dusk code", "store", None).is_err());
        assert!(line("find-generic-password", "duskcode", "a\nb", None).is_err());
        assert!(line("find-generic-password", "-duskcode", "store", None).is_err());
        assert!(line("add-generic-password -U", "duskcode", "store", Some("a b")).is_err());
        assert!(line("add-generic-password -U", "duskcode", "store", Some("a\"b")).is_err());
        let long = "x".repeat(MAX_LINE);
        assert!(line("add-generic-password -U", "duskcode", "store", Some(&long)).is_err());
    }
}
