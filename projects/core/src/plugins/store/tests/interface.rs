//! A plugin that brings a desktop interface: listed as `kind: interface`, read here as a
//! plugin, left out by a duskcode that does not know the kind, and checked against its
//! manifest when installed and updated.

use dusk_protocol::plugin::{Kind, Tier};

use super::super::{
    asks_more, index, listing, place,
    record::Record,
    source::settle,
    tests::{SHA, package, signed},
};
use super::Refused;
use crate::plugins::interface::Need;

const CREDIT: &str = r#", "author": "Duskcode, fuad00", "license": "MIT", "source": "https://github.com/someone/compact", "categories": ["productivity"], "badge": "official""#;
const INTERFACE: &str = r#", "kind": "interface", "programs": ["./bin/compact"], "interface": {"title": "Compact", "needs": ["terminal", "file_write", "mcp_config"]}"#;
const MANIFEST: &str = "name: compact\nversion: 1.0.0\ninterface:\n  command: [./bin/compact]\n  \
                        title: Compact\n  needs: [mcp_config, terminal, file_write]\n";

fn list(format: u32, extra: &str) -> String {
    format!(
        r#"{{"format": {format}, "serial": 1, "expires": "2030-01-01T00:00:00Z", "plugins": [{{"name": "compact", "version": "1.0.0", "downloads": [{{"url": "https://example.com/c.tar.gz", "sha256": "{SHA}", "size": 10}}]{extra}}}]}}"#
    )
}

fn read(json: &str) -> anyhow::Result<index::Index> {
    let (key, signature) = signed(json);
    let now = "2026-11-14T00:00:00Z".parse().unwrap();
    index::verify(json.as_bytes(), &signature, &key, now)
}

#[test]
fn an_interface_entry_is_read_as_a_plugin_and_listed_with_its_lines() {
    let index = read(&list(3, &format!("{CREDIT}{INTERFACE}"))).unwrap();
    let entry = &index.plugins[0];
    assert_eq!(entry.kind, Kind::Plugin);
    let interface = entry.interface.as_ref().unwrap();
    assert_eq!(interface.title, "Compact");
    assert_eq!(
        interface.sorted_needs(),
        [Need::Terminal, Need::FileWrite, Need::McpConfig]
    );
    let consent = entry.consent(Tier::Official);
    assert!(consent[0].contains("./bin/compact"), "{consent:?}");
    assert!(consent[1].starts_with("open its own window"), "{consent:?}");
    assert!(consent[2].starts_with("reach any address"), "{consent:?}");
    // Its programs, the window, what the window reaches, and the three needs.
    assert_eq!(consent.len(), 6, "{consent:?}");

    let (fetched, _) = settle(
        Some(Ok(("https://o.example.com/index.json".into(), index))),
        Vec::new(),
    );
    let paths = crate::testing::temp_paths("store-interface-listing");
    let shown = listing::listing(
        &paths,
        &Record::default(),
        &listing::Here::default(),
        &fetched[0],
        &fetched[0].index.plugins[0],
    );
    assert_eq!(shown.kind, Kind::Plugin);
    assert_eq!(shown.interface.as_deref(), Some("Compact"));
    assert_eq!(shown.author, "Duskcode, fuad00");
    assert_eq!(shown.tier, Tier::Official, "the first author is an owner");
    assert_eq!(shown.permissions, consent);
}

#[test]
fn an_interface_entry_says_exactly_what_it_is() {
    let plain = r#", "programs": ["./bin/compact"]"#;
    for (extra, why) in [
        (
            format!("{CREDIT}{plain}, \"kind\": \"interface\""),
            "the kind without the interface",
        ),
        (
            format!(
                "{CREDIT}{plain}, \"kind\": \"plugin\", \"interface\": {{\"title\": \"Compact\"}}"
            ),
            "the interface on a plain plugin",
        ),
        (
            format!(
                "{CREDIT}{}",
                INTERFACE.replace("\"file_write\"", "\"terminal\"")
            ),
            "a need twice",
        ),
        (
            format!(
                "{CREDIT}{}",
                INTERFACE.replace("\"file_write\"", "\"shutdown\"")
            ),
            "an unknown need",
        ),
        (
            format!("{CREDIT}{}", INTERFACE.replace("\"Compact\"", "\"\"")),
            "an empty title",
        ),
        (
            format!(
                "{CREDIT}{}",
                INTERFACE.replace("\"Compact\"", "\"Com\\npact\"")
            ),
            "a title of two lines",
        ),
        (
            format!(
                "{CREDIT}{}",
                INTERFACE.replace("\"needs\"", "\"icon\": \"x.svg\", \"needs\"")
            ),
            "an unknown field",
        ),
    ] {
        assert!(read(&list(3, &extra)).refused(), "{why}");
    }
    // Only format 3 lists an interface.
    assert!(read(&list(2, INTERFACE)).refused());
}

/// What a duskcode before `kind: interface` does with such an entry: it leaves out an
/// entry of a kind it does not know, whatever fields it has, and reads the rest.
#[test]
fn an_entry_of_an_unknown_kind_is_left_out_with_its_fields() {
    let other = r#"{"name": "other", "version": "1.0.0", "downloads": [{"url": "https://example.com/o.tar.gz", "sha256": "SHA", "size": 10}], "author": "someone", "license": "MIT", "source": "https://github.com/someone/o", "categories": ["coding"], "badge": "verified"}"#
        .replace("SHA", SHA);
    let unknown = INTERFACE.replace("\"interface\", \"programs\"", "\"theme\", \"programs\"");
    let theme = format!(
        r#"{{"name": "compact", "version": "1.0.0", "downloads": [{{"url": "https://example.com/c.tar.gz", "sha256": "{SHA}", "size": 10}}]{CREDIT}{unknown}}}"#
    );
    let json = format!(
        r#"{{"format": 3, "serial": 1, "expires": "2030-01-01T00:00:00Z", "plugins": [{theme}, {other}]}}"#
    );
    let index = read(&json).unwrap();
    let names: Vec<&str> = index
        .plugins
        .iter()
        .map(|entry| entry.name.as_str())
        .collect();
    assert_eq!(names, ["other"]);
}

#[test]
fn the_package_must_bring_the_interface_the_list_shows() {
    let index = read(&list(3, &format!("{CREDIT}{INTERFACE}"))).unwrap();
    let entry = &index.plugins[0];
    let root = crate::testing::temp_dir("store-interface-place");
    std::fs::create_dir_all(&root).unwrap();
    let plugin =
        |manifest: &str| package(&[("plugin.yml", tar::EntryType::Regular, manifest.as_bytes())]);
    for (why, manifest) in [
        (
            "another title",
            MANIFEST.replace("title: Compact", "title: Other"),
        ),
        ("a need less", MANIFEST.replace("mcp_config, ", "")),
        (
            "no interface",
            "name: compact\nversion: 1.0.0\nplatform:\n  command: [./bin/compact]\n".to_owned(),
        ),
    ] {
        assert!(
            place(&root, entry, &plugin(&manifest), false).is_err(),
            "{why}"
        );
        assert!(!root.join("compact").exists(), "{why}");
    }
    place(&root, entry, &plugin(MANIFEST), false).unwrap();

    // An update that asks for a need, or a window, the copy here does not have is left
    // for the user.
    let folder = root.join("compact");
    assert!(!asks_more(&folder, entry).unwrap());
    std::fs::write(
        folder.join("plugin.yml"),
        MANIFEST.replace("mcp_config, ", ""),
    )
    .unwrap();
    assert!(asks_more(&folder, entry).unwrap());
    std::fs::write(
        folder.join("plugin.yml"),
        "name: compact\nversion: 1.0.0\nplatform:\n  command: [./bin/compact]\n",
    )
    .unwrap();
    assert!(asks_more(&folder, entry).unwrap());
}

/// A plugin that wraps commands is listed under a kind of its own, which a duskcode
/// before it leaves out, and is read as a plugin that asks for `wrap_commands`.
#[test]
fn a_command_wrapper_is_read_only_under_its_kind() {
    let wraps = r#", "kind": "command-wrapper", "programs": ["./bin/sandbox"], "permissions": {"wrap_commands": true}"#;
    let index = read(&list(3, &format!("{CREDIT}{wraps}"))).unwrap();
    let entry = &index.plugins[0];
    assert_eq!(entry.kind, Kind::Plugin);
    let consent = entry.consent(Tier::Official);
    assert!(
        consent
            .iter()
            .any(|line| line.contains("outside its sandbox")),
        "{consent:?}"
    );
    let plain = wraps.replace("command-wrapper", "plugin");
    assert!(read(&list(3, &format!("{CREDIT}{plain}"))).refused());
    let without = wraps.replace("true", "false");
    assert!(read(&list(3, &format!("{CREDIT}{without}"))).refused());
}
