//! The smallest interface program, used by the tests and by the walkthrough in
//! `docs/plugins.md` ("Write an interface plugin"). A real one opens a window; this one
//! only talks: it says hello, lists the chats, asks for what it is refused, sends its host
//! lines, writes every line it got to `$DUSKCODE_PLUGIN_DATA/transcript.jsonl` and exits.
//!
//! It is plain JSON lines on stdin and stdout, so any language can do the same.
//!
//! hello-interface [--protocol N] [--card ID] [--stay]

use std::{
    collections::BTreeSet,
    fs::File,
    io::{BufRead, Write, stdin, stdout},
    path::PathBuf,
};

use serde_json::{Value, json};

/// The `PROTOCOL_VERSION` this program was written against.
const PROTOCOL: u64 = 45;

fn main() {
    let mut arguments = std::env::args().skip(1);
    let (mut protocol, mut card, mut stay) = (PROTOCOL, None, false);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--protocol" => {
                protocol = arguments
                    .next()
                    .and_then(|n| n.parse().ok())
                    .unwrap_or(PROTOCOL);
            }
            "--card" => card = arguments.next(),
            "--stay" => stay = true,
            _ => {}
        }
    }
    // The only folder it may write in, besides the temporary ones.
    let data = PathBuf::from(std::env::var_os("DUSKCODE_PLUGIN_DATA").unwrap_or_default());
    let mut transcript = File::create(data.join("transcript.jsonl")).ok();
    let mut lines = stdin().lock().lines();
    let mut next = || -> Option<Value> {
        let line = lines.next()?.ok()?;
        if let Some(file) = &mut transcript {
            let _ = writeln!(file, "{line}");
        }
        serde_json::from_str(&line).ok()
    };

    // 1. The hello, then one greeting back: Welcome or Refused.
    say(&json!({ "protocol": protocol, "client": "hello-interface" }));
    let greeting = next().unwrap_or_default();
    if greeting.get("Welcome").is_none() {
        eprintln!("not welcome: {greeting}");
        std::process::exit(2);
    }

    // 2. Requests, each with an id of its own; the answers come in any order, between
    //    the status and the events every client gets.
    say(&json!({ "id": 1, "request": { "Thread": "List" } }));
    // Outside the interface scope: answered with an error, and the stream goes on.
    say(&json!({ "id": 2, "request": "Shutdown" }));
    let mut requests = BTreeSet::from([1, 2]);

    // 3. Host lines, for what the sandbox keeps from the program; their ids are apart.
    let mut calls = BTreeSet::new();
    let mut host = |id: u64, mut call: Value| {
        call["id"] = json!(id);
        say(&json!({ "host": call }));
        calls.insert(id);
    };
    host(
        1,
        json!({ "op": "open_link", "url": "https://example.com/" }),
    );
    host(2, json!({ "op": "paint" }));
    if let Some(card) = card {
        host(3, json!({ "op": "card", "card": card, "part": "image" }));
    }

    // A window's event loop would go here; this program leaves once all is answered.
    while stay || !requests.is_empty() || !calls.is_empty() {
        // The end of stdin: the app is gone or stopped this program.
        let Some(line) = next() else { break };
        if let Some(id) = line.pointer("/Response/id").and_then(Value::as_u64) {
            requests.remove(&id);
        }
        if let Some(id) = line.pointer("/host_reply/id").and_then(Value::as_u64) {
            calls.remove(&id);
        }
    }
}

fn say(line: &Value) {
    let mut out = stdout().lock();
    let _ = writeln!(out, "{line}");
    let _ = out.flush();
}
