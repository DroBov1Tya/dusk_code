//! `interface:` in `plugin.yml`: what loads, what is refused, what the user agrees to, and
//! what the desktop app is handed.

use std::sync::Arc;

use super::Need;
use crate::{
    config::PluginConfig,
    mcp::McpServers,
    plugins::{
        Plugins,
        catalog::{allowed, folder},
        manifest::{MANIFEST_FILE, Manifest},
    },
};

const COMPACT: &str = "interface:\n  command: [./bin/compact, --quiet]\n  title: Compact\n  \
                       needs: [terminal, file_write, mcp_config]\n";

fn load(yaml: &str) -> anyhow::Result<Manifest> {
    let root = crate::testing::temp_dir("interface-manifest");
    let folder = root.join("p");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join(MANIFEST_FILE), format!("name: p\n{yaml}")).unwrap();
    Manifest::load(&folder)
}

#[test]
fn an_interface_loads_beside_mcp_hooks_and_skills() {
    let yaml = format!(
        "clients: [gui]\nmcp:\n  x: {{command: ./x}}\nhooks:\n  - {{event: turn_end, command: [./h]}}\n{COMPACT}"
    );
    let manifest = load(&yaml).unwrap();
    let interface = manifest.interface.as_ref().unwrap();
    assert_eq!(interface.title, "Compact");
    assert_eq!(
        interface.needs,
        [Need::Terminal, Need::FileWrite, Need::McpConfig]
    );
    assert!(manifest.runs_programs());
    assert!(
        manifest
            .programs()
            .contains(&"./bin/compact --quiet".to_owned())
    );
    let bare = load("interface: {command: [./ui], title: Plain}\n").unwrap();
    assert!(bare.interface.unwrap().needs.is_empty());
}

#[test]
fn a_wrong_interface_refuses_the_manifest() {
    let iface = |body: &str| format!("interface: {{{body}}}\n");
    let long = "T".repeat(super::MAX_TITLE + 1);
    for (yaml, error) in [
        (iface("title: T"), "missing field"),
        (iface("command: [], title: T"), "no command"),
        (iface("command: [''], title: T"), "no command"),
        (iface("command: [./a]"), "missing field"),
        (iface("command: [./a], title: ''"), "title"),
        (iface("command: [./a], title: ' T'"), "title"),
        (iface(&format!("command: [./a], title: {long}")), "title"),
        (iface("command: [./a], title: \"a\\nb\""), "title"),
        (iface("command: [./a], title: \"a\\u202eb\""), "title"),
        (
            iface("command: [./a], title: T, needs: [shutdown]"),
            "needs",
        ),
        (
            iface("command: [./a], title: T, needs: [terminal, terminal]"),
            "names the need terminal twice",
        ),
        (
            iface("command: [./a], title: T, icon: x.svg"),
            "unknown field",
        ),
        (
            format!("clients: [web]\n{}", iface("command: [./a], title: T")),
            "only in the desktop app",
        ),
        (
            format!(
                "platform: {{command: [./b]}}\n{}",
                iface("command: [./a], title: T")
            ),
            "cannot also have provides, a platform or ui (yet)",
        ),
        (
            format!(
                "ui:\n  command: [./u]\n  parts: [{{id: a, title: A, place: header, opens: window}}]\n{}",
                iface("command: [./a], title: T")
            ),
            "cannot also have provides, a platform or ui (yet)",
        ),
        (
            format!(
                "provides:\n  command: [./p]\n  forge: {{versions: [1], hosts: [github.com]}}\n{}",
                iface("command: [./a], title: T")
            ),
            "cannot also have provides, a platform or ui (yet)",
        ),
    ] {
        let refused = load(&yaml).err().unwrap_or_else(|| panic!("{yaml} loads"));
        assert!(
            format!("{refused:#}").contains(error),
            "{yaml}: {refused:#}"
        );
    }
}

#[test]
fn the_window_and_each_need_are_a_line_to_agree_to() {
    let lines = super::consent(&[Need::McpConfig, Need::Terminal]);
    assert_eq!(lines.len(), 4, "{lines:?}");
    assert!(lines[0].starts_with("open its own window as a Dusk Code interface"));
    // A web view is not held to the plugin's network rules: said to every user.
    assert!(lines[1].starts_with("reach any address on the internet from its window"));
    assert!(lines[2].contains("your own shell") && lines[2].contains("fully trusted"));
    assert!(lines[3].contains("MCP servers, keys included"));
    assert_eq!(super::consent(&[]).len(), 2);
}

/// An update that brings an interface, or one with a need more, stays off until the user
/// switches it on again.
#[test]
fn an_update_with_more_needs_stays_off() {
    let manifest = |needs: &str| {
        load(&format!(
            "interface: {{command: [./a], title: T, needs: [{needs}]}}\n"
        ))
        .unwrap()
    };
    let agreed = |needs: Option<Vec<Need>>| PluginConfig {
        enabled: true,
        allowed_needs: needs,
        ..PluginConfig::default()
    };
    let one = manifest("file_write");
    let two = manifest("file_write, terminal");
    assert!(allowed(&agreed(Some(vec![Need::FileWrite])), &one));
    assert!(!allowed(&agreed(Some(vec![Need::FileWrite])), &two));
    assert!(allowed(
        &agreed(Some(vec![Need::Terminal, Need::FileWrite])),
        &two
    ));
    assert!(allowed(
        &agreed(Some(vec![Need::Terminal, Need::FileWrite])),
        &one
    ));
    // Never agreed to a window of its own: off, even with no needs.
    assert!(!allowed(&agreed(None), &manifest("")));
    assert!(allowed(&agreed(Some(Vec::new())), &manifest("")));
    // A plugin without an interface does not care.
    assert!(allowed(&agreed(None), &load("").unwrap()));
}

/// The plugins row says it brings an interface and its title, and the desktop app is
/// handed its spec only while it is on.
#[test]
fn the_desktop_app_gets_an_interface_only_while_it_is_on() {
    let paths = crate::testing::temp_paths("interface-spec");
    let plugin = folder(&paths).join("compact");
    std::fs::create_dir_all(plugin.join("bin")).unwrap();
    std::fs::write(
        plugin.join(MANIFEST_FILE),
        format!("name: compact\nversion: 1.0.0\n{COMPACT}"),
    )
    .unwrap();
    std::fs::write(plugin.join("bin/compact"), "#!/bin/sh\n").unwrap();
    let plugins = |name: &str, settings: &str| {
        let config = Arc::new(crate::testing::temp_live_config_with(name, settings));
        let mcp = McpServers::start(&config.current(), paths.mcp_tokens_dir());
        let plugins = Plugins::new(paths.clone(), config, mcp, Arc::default(), Arc::default());
        plugins.scan();
        plugins
    };

    let off = plugins("interface-off", "");
    let row = off
        .list()
        .into_iter()
        .find(|row| row.name == "compact")
        .unwrap();
    assert_eq!(row.interface.as_deref(), Some("Compact"));
    assert!(row.parts.contains(&"interface".to_owned()));
    assert!(
        row.permissions[0].starts_with("open its own window"),
        "{row:?}"
    );
    assert_eq!(row.permissions.len(), 5, "{row:?}");
    let refused = off.interface("compact").unwrap_err();
    assert!(format!("{refused:#}").contains("is off"), "{refused:#}");
    assert!(off.interface("other").is_err());

    // On with fewer needs than it asks for: off, and the row says why.
    let fewer = plugins(
        "interface-fewer",
        "plugins:\n  compact:\n    enabled: true\n    allowed_needs: [terminal]\n",
    );
    let refused = fewer.interface("compact").unwrap_err();
    assert!(
        format!("{refused:#}").contains("asks for more than you allowed"),
        "{refused:#}"
    );

    let on = plugins(
        "interface-on",
        "plugins:\n  compact:\n    enabled: true\n    allowed_needs: [mcp_config, file_write, terminal]\n",
    );
    if !crate::platform::sandbox_available() {
        return;
    }
    let spec = on.interface("compact").unwrap();
    assert_eq!(spec.plugin, "compact");
    assert_eq!(spec.title, "Compact");
    assert_eq!(
        spec.command,
        [
            plugin.join("bin/compact").display().to_string(),
            "--quiet".to_owned()
        ]
    );
    assert_eq!(
        spec.needs,
        [Need::Terminal, Need::FileWrite, Need::McpConfig]
    );
}
