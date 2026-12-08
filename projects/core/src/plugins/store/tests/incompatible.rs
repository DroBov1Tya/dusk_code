//! Entries this duskcode cannot read or offer: kept apart as not compatible, with why,
//! and never a reason to refuse the rest of the list.

use dusk_protocol::plugin::{Incompatibility, Kind, Tier};

use super::super::{
    index::{self, Index},
    listing,
    record::Record,
    source::{Fetched, settle},
    tests::{SHA, signed},
};
use crate::config::Mirror;

const CREDIT: &str = r#", "author": "Duskcode", "license": "MIT", "source": "https://github.com/someone/x", "categories": ["coding"], "badge": "official""#;

fn list(format: u32, entries: &[String]) -> String {
    format!(
        r#"{{"format": {format}, "serial": 3, "expires": "2030-01-01T00:00:00Z", "plugins": [{}]}}"#,
        entries.join(", ")
    )
}

/// A good format 3 plugin entry, with `extra` fields at its end.
fn entry(name: &str, extra: &str) -> String {
    format!(
        r#"{{"name": "{name}", "version": "1.0.0", "description": "Does {name}", "downloads": [{{"os": "macos", "url": "https://example.com/h.tar.gz", "sha256": "{SHA}", "size": 10}}]{CREDIT}{extra}}}"#
    )
}

fn read(json: &str) -> Index {
    let (key, signature) = signed(json);
    let now = "2026-11-14T00:00:00Z".parse().unwrap();
    index::verify(json.as_bytes(), &signature, &key, now).unwrap()
}

/// The names offered, and each entry kept as not compatible with why.
fn split(index: &Index) -> (Vec<&str>, Vec<(&str, Incompatibility)>) {
    (
        index
            .plugins
            .iter()
            .map(|entry| entry.name.as_str())
            .collect(),
        index
            .incompatible
            .iter()
            .map(|item| (item.entry.name.as_str(), item.why))
            .collect(),
    )
}

/// Why `extra` on an entry of a list in `format` keeps it from being offered, beside a
/// good entry that still is.
fn why(format: u32, extra: &str) -> Incompatibility {
    let index = read(&list(format, &[entry("new", extra), entry("good", "")]));
    let (offered, kept) = split(&index);
    assert_eq!(offered, ["good"], "{extra}");
    assert_eq!(kept.len(), 1, "{extra}");
    kept[0].1
}

#[test]
fn what_this_duskcode_does_not_know_needs_an_update() {
    for extra in [
        r#", "kind": "theme""#,
        r#", "permissions": {"camera": true}"#,
        r#", "platforms": ["plan9"]"#,
        r#", "downloads": [{"os": "macos", "url": "https://e.com/x", "sha256": "SHA", "size": 1, "mirror": "x"}]"#,
        r#", "min_dusk": "999.0.0""#,
    ] {
        let extra = extra.replace("SHA", SHA);
        assert_eq!(why(3, &extra), Incompatibility::NeedsUpdate, "{extra}");
    }
}

#[test]
fn a_category_this_duskcode_does_not_know_is_offered_all_the_same() {
    let index = read(&list(
        3,
        &[entry(
            "new",
            r#", "categories": ["games"], "category": "robotics""#,
        )],
    ));
    let (offered, kept) = split(&index);
    assert_eq!(offered, ["new"]);
    assert!(kept.is_empty());
    assert_eq!(index.plugins[0].categories, ["games"]);
    assert_eq!(index.plugins[0].category, "robotics");
}

#[test]
fn what_this_duskcode_no_longer_supports_is_outdated() {
    // A permission no longer granted, as the manifest refuses it.
    assert_eq!(
        why(3, r#", "permissions": {"keychain": true}"#),
        Incompatibility::Outdated
    );
    // A list in a format older than any read.
    let index = read(&list(0, &[entry("old", "")]));
    assert_eq!(
        split(&index),
        (vec![], vec![("old", Incompatibility::Outdated)])
    );
}

#[test]
fn what_cannot_be_told_says_both() {
    for extra in [
        r#", "homepage": "http://example.com""#,
        r#", "min_dusk": "soon""#,
        r#", "kind": 3"#,
    ] {
        assert_eq!(why(3, extra), Incompatibility::Unknown, "{extra}");
    }
    let bad_sha = entry("new", "").replace(SHA, "abc");
    let index = read(&list(3, &[bad_sha, entry("good", "")]));
    assert_eq!(
        split(&index),
        (vec!["good"], vec![("new", Incompatibility::Unknown)])
    );
}

#[test]
fn a_field_it_does_not_know_is_ignored() {
    let json = list(3, &[entry("hello", r#", "installs": 12, "rating": 5"#)])
        .replace(r#""format": 3"#, r#""format": 3, "generator": "repo.py""#);
    let index = read(&json);
    assert_eq!(split(&index), (vec!["hello"], vec![]));
    assert_eq!(index.plugins[0].installs, Some(12));
    // A `min_dusk` this version meets is no bar.
    assert_eq!(
        split(&read(&list(
            3,
            &[entry("hello", r#", "min_dusk": "0.1.0""#)]
        )))
        .0,
        ["hello"]
    );
}

#[test]
fn a_newer_format_is_read_as_far_as_it_goes() {
    let plain = format!(
        r#"{{"name": "plain", "version": "1.0.0", "downloads": [{{"os": "macos", "url": "https://e.com/p.tar.gz", "sha256": "{SHA}", "size": 10}}]}}"#
    );
    let index = read(&list(4, &[entry("good", ""), plain]));
    assert_eq!(
        split(&index),
        (vec!["good"], vec![("plain", Incompatibility::NeedsUpdate)])
    );
    assert_eq!(index.plugins[0].format, 3);
}

#[test]
fn an_incompatible_entry_shows_what_it_can_and_installs_nothing() {
    let cover =
        format!(r#", "cover": {{"path": "covers/new.png", "sha256": "{SHA}", "size": 10}}"#);
    let index = read(&list(
        3,
        &[
            entry("new", &format!(r#", "kind": "theme"{cover}"#)),
            // Named twice: the entry offered wins, the other is not shown.
            entry("good", r#", "kind": "theme""#),
            entry("good", ""),
        ],
    ));
    assert_eq!(
        split(&index),
        (vec!["good"], vec![("new", Incompatibility::NeedsUpdate)])
    );
    let shown = &index.incompatible[0].entry;
    assert_eq!(shown.version, "1.0.0");
    assert_eq!(shown.description, "Does new");
    assert_eq!(shown.kind, Kind::Plugin);
    assert_eq!(shown.author.as_deref(), Some("Duskcode"));
    assert!(shown.cover.is_some());
    assert!(shown.downloads.is_empty() && shown.programs.is_empty());

    let (fetched, _) = settle(
        Some(Ok(("https://o.example.com/index.json".into(), index))),
        Vec::new(),
    );
    let paths = crate::testing::temp_paths("store-incompatible-listing");
    let listing = listing::incompatible(
        &paths,
        &Record::default(),
        &fetched[0],
        &fetched[0].index.incompatible[0],
    );
    assert_eq!(listing.incompatible, Some(Incompatibility::NeedsUpdate));
    assert_eq!(
        listing.unfit.as_deref(),
        Some(Incompatibility::NeedsUpdate.text())
    );
    assert_eq!(listing.update, None);
    assert_eq!(listing.tier, Tier::Official);
    assert!(listing.permissions.is_empty());
}

#[test]
fn a_source_without_a_key_shows_none_of_them() {
    let json = list(3, &[entry("new", r#", "kind": "theme""#)]);
    let index = index::parse(json.as_bytes(), "2026-11-14T00:00:00Z".parse().unwrap()).unwrap();
    let mirror = Mirror {
        name: "loose".into(),
        url: "https://loose.example.com/index.json".into(),
        key: String::new(),
    };
    let (fetched, _) = settle(None, vec![(mirror, Ok(index))]);
    let fetched: &Fetched = &fetched[0];
    assert!(fetched.index.incompatible.is_empty());
    assert_eq!(
        fetched.index.left_out.as_deref(),
        Some("1 item ignored: not compatible with this version of Dusk Code")
    );
}
