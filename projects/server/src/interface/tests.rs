//! The wire of an interface over plain pipes, where no sandbox is needed: who is let in,
//! and what becomes of a line that is a request, a host line or neither. The program
//! itself, confined, is run by `tests/interface.rs`.

use std::sync::Arc;

use dusk_core::{
    app::{Paths, start_hub},
    client::{Hub, Need},
};
use dusk_protocol::client::{OwnerKind, PROTOCOL_VERSION};
use serde_json::{Value, json};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader, DuplexStream, ReadHalf, WriteHalf, duplex},
    sync::{mpsc, watch},
};

use super::{
    HostCall, HostOp, hello,
    host::Host,
    pipe::{Pipe, Writer},
};
use crate::{
    local::handshake::MAX_HELLO,
    stream::{MAX_FRAME, pump},
};

type TestPipe = Pipe<ReadHalf<DuplexStream>, WriteHalf<DuplexStream>>;

/// The program's side of the pipes.
struct Far {
    read: BufReader<ReadHalf<DuplexStream>>,
    write: WriteHalf<DuplexStream>,
}

impl Far {
    async fn say(&mut self, line: Value) {
        self.write
            .write_all(format!("{line}\n").as_bytes())
            .await
            .unwrap();
    }

    async fn hear(&mut self) -> Value {
        let mut line = String::new();
        self.read.read_line(&mut line).await.unwrap();
        serde_json::from_str(&line).unwrap_or_else(|_| panic!("not a line: {line:?}"))
    }

    /// The next line that has `key`, past the status and the events between.
    async fn hear_a(&mut self, key: &str) -> Value {
        loop {
            let line = self.hear().await;
            if let Some(found) = line.get(key) {
                return found.clone();
            }
        }
    }
}

async fn pipes(name: &str) -> (Arc<Hub>, TestPipe, Far, mpsc::UnboundedReceiver<HostCall>) {
    let root = std::env::temp_dir().join(format!("dusk-ifu-{}-{name}", std::process::id()));
    let paths = Paths::new(root.join("config"), root.join("work"));
    let hub = start_hub(paths, Some(root.join("state.db"))).await.unwrap();
    let (near, far) = duplex(1 << 20);
    let (read, write) = tokio::io::split(near);
    let (forward, calls) = mpsc::unbounded_channel();
    let writer = Writer::new(write);
    let host = Host::new(Arc::clone(&hub), writer.clone(), forward);
    let pipe = Pipe::new(read, writer, MAX_HELLO, host);
    let (read, write) = tokio::io::split(far);
    let far = Far {
        read: BufReader::new(read),
        write,
    };
    (hub, pipe, far, calls)
}

#[tokio::test]
async fn a_hello_is_refused_for_its_version_its_name_or_its_shape() {
    for (said, code, error) in [
        (
            json!({"protocol": 1, "client": "x"}),
            Some("Version"),
            "this client 1; update the client",
        ),
        (
            json!({"protocol": PROTOCOL_VERSION + 1, "client": "x"}),
            Some("Version"),
            "update duskcode",
        ),
        (
            json!({"protocol": PROTOCOL_VERSION, "client": "a/b"}),
            Some("BadName"),
            "client name",
        ),
        (json!({"id": 1, "request": "Shutdown"}), None, "not a hello"),
    ] {
        let (hub, mut pipe, mut far, _calls) = pipes("refused").await;
        far.say(said.clone()).await;
        let refused = hello::admit(&hub, &mut pipe, &[], OwnerKind::Gui)
            .await
            .err()
            .unwrap_or_else(|| panic!("{said} is let in"));
        assert!(format!("{refused:#}").contains(error), "{refused:#}");
        if let Some(code) = code {
            let told = far.hear().await;
            assert_eq!(told["Refused"]["code"], code, "{told}");
            assert_eq!(told["Refused"]["core"]["protocol"], PROTOCOL_VERSION);
        }
    }
}

#[tokio::test]
async fn requests_keep_to_the_scope_and_host_lines_are_answered_beside_them() {
    let (hub, mut pipe, mut far, mut calls) = pipes("wire").await;
    // An older client in the range is let in: the range is what the core reads.
    far.say(json!({"protocol": PROTOCOL_VERSION - 1, "client": "old one"}))
        .await;
    let admitted = hello::admit(&hub, &mut pipe, &[Need::FileWrite], OwnerKind::Gui)
        .await
        .unwrap();
    pipe.set_max_line(MAX_FRAME);
    let welcome = far.hear().await;
    assert_eq!(welcome["Welcome"]["scope"], "interface", "{welcome}");
    let (_stop, mut stopped) = watch::channel(false);
    let pumping = tokio::spawn(async move {
        let hello::Admitted { client, events, .. } = admitted;
        let pumped = pump(&mut pipe, client, events, &mut stopped, &|| true).await;
        (pumped.is_ok(), pipe.closed().map(str::to_owned))
    });
    assert!(far.hear().await.get("Status").is_some());

    far.say(json!({"id": 1, "request": {"Thread": "List"}}))
        .await;
    let listed = far.hear_a("Response").await;
    assert!(listed["response"].get("Threads").is_some(), "{listed}");
    // Never an interface's, whatever it needs.
    far.say(json!({"id": 2, "request": "Shutdown"})).await;
    let refused = far.hear_a("Response").await;
    assert!(refused["response"].get("Error").is_some(), "{refused}");

    // Read here, by the rules of the browser's routes: nothing outside them.
    for (id, call) in [
        (1, json!({"op": "picture", "path": "/etc/hosts"})),
        (2, json!({"op": "pdf", "path": "/etc/hosts"})),
        (
            3,
            json!({"op": "card", "card": "../../etc", "part": "image"}),
        ),
    ] {
        let mut call = call;
        call["id"] = json!(id);
        far.say(json!({"host": call})).await;
        let reply = far.hear_a("host_reply").await;
        assert_eq!(reply, json!({"id": id, "error": "not found"}));
    }
    for (call, error) in [
        (json!({"op": "paint"}), "unsupported"),
        (json!({"op": "picture"}), "needs the text field path"),
        (
            json!({"op": "open_link", "url": "file:///etc/hosts"}),
            "only http and https",
        ),
        (
            json!({"op": "open_link", "url": "https://a.example/ b"}),
            "only http and https",
        ),
    ] {
        let mut call = call;
        call["id"] = json!(9);
        far.say(json!({"host": call})).await;
        let reply = far.hear_a("host_reply").await;
        assert!(reply["error"].as_str().unwrap().contains(error), "{reply}");
    }

    // Handed to the launcher: its answer is the program's, and no answer is "unsupported".
    far.say(json!({"host": {"id": 4, "op": "use", "interface": "native"}}))
        .await;
    let call = calls.recv().await.unwrap();
    assert_eq!(
        call.op,
        HostOp::Use {
            interface: "native".to_owned()
        }
    );
    call.answer(Ok(()));
    assert_eq!(far.hear_a("host_reply").await, json!({"id": 4, "ok": true}));
    far.say(json!({"host": {"id": 5, "op": "reveal", "path": "/p/a.rs"}}))
        .await;
    calls
        .recv()
        .await
        .unwrap()
        .answer(Err("not in a project".to_owned()));
    assert_eq!(
        far.hear_a("host_reply").await,
        json!({"id": 5, "error": "not in a project"})
    );
    far.say(json!({"host": {"id": 6, "op": "edit", "path": "/p/a.rs", "editor": "zed"}}))
        .await;
    drop(calls.recv().await.unwrap());
    assert_eq!(
        far.hear_a("host_reply").await,
        json!({"id": 6, "error": "unsupported"})
    );

    // Neither a request nor a host line: told so, and the stream ends.
    far.say(json!({"host": {"op": "paint"}})).await;
    assert_eq!(
        far.hear_a("Closed").await,
        json!({"reason": "not a request"})
    );
    let (clean, closed) = pumping.await.unwrap();
    assert!(clean);
    assert_eq!(closed.as_deref(), Some("not a request"));
}
