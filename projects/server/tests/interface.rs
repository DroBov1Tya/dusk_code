//! A plugin's desktop interface as the desktop app starts it: the example plugin of
//! `docs/plugins.md` (`tests/fixtures/hello-interface`) run confined, from its hello to
//! its exit. What the program saw is read from the transcript it keeps in its data folder.
#![cfg(unix)]

use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use base64::{Engine, engine::general_purpose::STANDARD};
use dusk_core::{
    app::{Paths, start_hub},
    client::{Client, Hub, Scope},
};
use dusk_protocol::client::{
    Hello, OLDEST_PROTOCOL, OwnerKind, PROTOCOL_VERSION, Request, Response, SettingsRequest,
};
use dusk_server::interface::{Ended, Happened, HostOp, Running, start};
use serde_json::Value;

const PLUGIN: &str = "hello-interface";
const CARD: &str = "0a1b2c3d-0000-4000-8000-000000000001";
const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 1, 2, 3];

struct Core {
    root: PathBuf,
    hub: Arc<Hub>,
    _owner: Client,
}

impl Drop for Core {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

impl Core {
    /// What the program wrote down of the lines it got.
    fn transcript(&self) -> Vec<Value> {
        let file = self
            .root
            .join("config/plugin-data")
            .join(PLUGIN)
            .join("transcript.jsonl");
        fs::read_to_string(file)
            .unwrap_or_default()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }
}

/// A core with the example plugin installed, its command given `arguments`, and on.
/// None where this system cannot confine a plugin's programs: they do not start there.
async fn core(name: &str, arguments: &str) -> Option<Core> {
    let root = std::env::temp_dir().join(format!("dusk-iface-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let folder = root.join("config/rules/plugins").join(PLUGIN);
    fs::create_dir_all(folder.join("bin")).unwrap();
    fs::set_permissions(root.join("config"), fs::Permissions::from_mode(0o700)).unwrap();
    let manifest = include_str!("fixtures/hello-interface/plugin.yml").replace(
        "[./bin/hello-interface]",
        &format!("[./bin/hello-interface{arguments}]"),
    );
    assert!(arguments.is_empty() || manifest.contains(arguments));
    fs::write(folder.join("plugin.yml"), manifest).unwrap();
    let program = folder.join("bin/hello-interface");
    fs::copy(Path::new(env!("CARGO_BIN_EXE_hello-interface")), &program).unwrap();
    let paths = Paths::new(root.join("config"), root.join("work"));
    let hub = start_hub(paths, Some(root.join("state.db"))).await.unwrap();
    let owner = hub.attach_owner(Hello::new("test"), Scope::full()).unwrap();
    let core = Core {
        root,
        hub,
        _owner: owner,
    };
    // Off until its user agrees to it.
    let off = core.hub.plugin_interface(PLUGIN).unwrap_err();
    assert!(format!("{off:#}").contains("is off"), "{off:#}");
    let on = Request::Settings(SettingsRequest::PluginEnabled {
        name: PLUGIN.to_owned(),
        enabled: true,
    });
    let answer = core._owner.request(on).await;
    assert!(!matches!(answer, Response::Error(_)), "{answer:?}");
    match core.hub.plugin_interface(PLUGIN) {
        Ok(_) => Some(core),
        Err(error) if format!("{error:#}").contains("cannot confine") => None,
        Err(error) => panic!("{error:#}"),
    }
}

/// Runs the interface to its end, answering the host lines handed on as the desktop would.
async fn run(mut running: Running) -> (Vec<HostOp>, Ended) {
    let mut asked = Vec::new();
    let ran = async {
        loop {
            match running.next().await {
                Happened::Host(call) => {
                    asked.push(call.op.clone());
                    call.answer(Ok(()));
                }
                Happened::Ended(ended) => return ended,
            }
        }
    };
    let ended = tokio::time::timeout(Duration::from_secs(30), ran)
        .await
        .expect("the interface ends");
    (asked, ended)
}

#[tokio::test(flavor = "multi_thread")]
async fn an_interface_program_is_attached_with_its_scope_and_host_lines() {
    let Some(core) = core(
        "hello",
        &format!(", --protocol, '{PROTOCOL_VERSION}', --card, {CARD}"),
    )
    .await
    else {
        return;
    };
    let card = core.hub.status().artifacts_dir.join(CARD);
    fs::create_dir_all(&card).unwrap();
    fs::write(card.join("image"), PNG).unwrap();

    let running = start(&core.hub, PLUGIN, OwnerKind::Gui).await.unwrap();
    assert_eq!(running.title, "Hello");
    let (asked, ended) = run(running).await;
    // It left by itself with status 0, as when its user closes the window.
    assert_eq!(ended, Ended::Exited);
    // Opening a link is the launcher's to do.
    assert_eq!(
        asked,
        [HostOp::OpenLink {
            url: "https://example.com/".to_owned()
        }]
    );

    let seen = core.transcript();
    let welcome = &seen[0]["Welcome"];
    assert_eq!(welcome["scope"], "interface", "{seen:?}");
    assert_eq!(welcome["core"]["protocol"], PROTOCOL_VERSION);
    assert_eq!(welcome["core"]["oldest"], OLDEST_PROTOCOL);
    // The status comes first, as for every client that may read it.
    assert!(seen[1].get("Status").is_some(), "{:?}", seen[1]);
    let response = |id: u64| {
        seen.iter()
            .find(|line| line.pointer("/Response/id").and_then(Value::as_u64) == Some(id))
            .unwrap_or_else(|| panic!("no response {id}: {seen:?}"))
            .pointer("/Response/response")
            .unwrap()
    };
    // It lists the chats, and may not stop the core.
    assert!(response(1).get("Threads").is_some(), "{}", response(1));
    assert!(response(2).get("Error").is_some(), "{}", response(2));
    let reply = |id: u64| {
        seen.iter()
            .find(|line| line.pointer("/host_reply/id").and_then(Value::as_u64) == Some(id))
            .unwrap_or_else(|| panic!("no host reply {id}: {seen:?}"))
            .get("host_reply")
            .unwrap()
    };
    assert_eq!(reply(1)["ok"], true);
    assert_eq!(reply(2)["error"], "unsupported");
    assert_eq!(reply(3)["ok"], STANDARD.encode(PNG));
    // The core is still up: nothing the interface asked stopped it.
    assert!(core.hub.plugin_interface(PLUGIN).is_ok());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_hello_of_a_protocol_out_of_range_is_refused_with_the_versions() {
    for theirs in [OLDEST_PROTOCOL - 1, PROTOCOL_VERSION + 1] {
        let name = format!("version-{theirs}");
        let Some(core) = core(&name, &format!(", --protocol, '{theirs}'")).await else {
            return;
        };
        let refused = start(&core.hub, PLUGIN, OwnerKind::Gui)
            .await
            .err()
            .expect("refused");
        let versions = format!(
            "the core speaks {OLDEST_PROTOCOL} to {PROTOCOL_VERSION}, this client {theirs}"
        );
        assert!(format!("{refused:#}").contains(&versions), "{refused:#}");
        // The program was told the same before its pipes closed.
        let seen = core.transcript();
        let told = &seen[0]["Refused"];
        assert_eq!(told["code"], "Version", "{seen:?}");
        assert!(told["reason"].as_str().unwrap().contains(&versions));
        assert_eq!(told["core"]["protocol"], PROTOCOL_VERSION);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_running_interface_is_stopped_by_its_launcher() {
    let Some(core) = core("stay", ", --stay").await else {
        return;
    };
    let running = start(&core.hub, PLUGIN, OwnerKind::Gui).await.unwrap();
    let stopped = tokio::time::timeout(Duration::from_secs(30), running.stop()).await;
    assert_eq!(stopped.unwrap(), Ended::Stopped);
}
