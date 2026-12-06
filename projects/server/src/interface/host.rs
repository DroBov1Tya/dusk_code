//! Host lines: what an interface program asks of the app because its sandbox keeps it
//! from doing it itself. `{"host": {"id": 7, "op": "picture", "path": "..."}}` is answered
//! with `{"host_reply": {"id": 7, "ok": ...}}` or `{"host_reply": {"id": 7, "error": "..."}}`.
//!
//! Cards, pictures and PDFs are read here by the code of the browser's routes, with the
//! same roots and caps. Opening a link, showing or editing a file and changing the
//! interface are the launcher's to do: they are handed to it as `HostCall`s.

use std::sync::Arc;

use base64::{Engine, engine::general_purpose::STANDARD};
use dusk_core::client::Hub;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use tokio::{
    io::AsyncWrite,
    sync::{Semaphore, mpsc, oneshot},
};

use super::pipe::Writer;
use crate::{
    files::{cards, outputs},
    stream::SEND_TIMEOUT,
};

/// The longest host line: an op and a path or a link.
const MAX_HOST_LINE: usize = 64 * 1024;

/// Host lines of one program answered at once.
const IN_FLIGHT: usize = 8;

/// The longest link handed on to be opened.
const MAX_LINK: usize = 4096;

const UNSUPPORTED: &str = "unsupported";
const NOT_FOUND: &str = "not found";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Line {
    host: Asked,
}

#[derive(Deserialize)]
struct Asked {
    /// The program's own number for the call, apart from its request ids.
    id: u64,
    op: String,
    #[serde(flatten)]
    fields: Map<String, Value>,
}

/// What only the launcher can do for an interface. It checks each again by its own
/// rules (`docs/plugins.md`, "Interfaces") before doing it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostOp {
    /// Open `url`, which is `http` or `https`, in the user's browser.
    OpenLink { url: String },
    /// Show the file at `path` in the file manager.
    Reveal { path: String },
    /// Open the text file at `path` in `editor`.
    Edit { path: String, editor: String },
    /// Use another interface from now on: `native` or a plugin's name.
    Use { interface: String },
}

/// One host line for the launcher. Dropped without an answer, the program is told
/// "unsupported".
#[derive(Debug)]
pub struct HostCall {
    pub op: HostOp,
    reply: oneshot::Sender<Result<(), String>>,
}

impl HostCall {
    /// Answers the program: done, or one line saying why not.
    pub fn answer(self, result: Result<(), String>) {
        let _ = self.reply.send(result);
    }
}

pub(super) struct Host<W> {
    hub: Arc<Hub>,
    writer: Writer<W>,
    forward: mpsc::UnboundedSender<HostCall>,
    permits: Arc<Semaphore>,
}

impl<W: AsyncWrite + Unpin + Send + 'static> Host<W> {
    pub(super) fn new(
        hub: Arc<Hub>,
        writer: Writer<W>,
        forward: mpsc::UnboundedSender<HostCall>,
    ) -> Self {
        Self {
            hub,
            writer,
            forward,
            permits: Arc::new(Semaphore::new(IN_FLIGHT)),
        }
    }

    /// Whether `text` is a host line; one is answered on a task of its own, so a slow
    /// read holds up neither the stream nor other host lines.
    pub(super) fn take(&self, text: &str) -> bool {
        if text.len() > MAX_HOST_LINE {
            return false;
        }
        let Ok(Line { host: asked }) = serde_json::from_str::<Line>(text) else {
            return false;
        };
        let id = asked.id;
        let (writer, hub, forward) = (
            self.writer.clone(),
            Arc::clone(&self.hub),
            self.forward.clone(),
        );
        let permit = Arc::clone(&self.permits).try_acquire_owned();
        tokio::spawn(async move {
            let answer = match permit {
                Ok(_permit) => answer(&hub, &forward, asked).await,
                Err(_) => Err("too many host calls at once".to_owned()),
            };
            let reply = match answer {
                Ok(ok) => json!({ "host_reply": { "id": id, "ok": ok } }),
                Err(error) => json!({ "host_reply": { "id": id, "error": error } }),
            };
            // A program that does not read is let go by the pump, not here.
            let _ = tokio::time::timeout(SEND_TIMEOUT, writer.line(reply.to_string())).await;
        });
        true
    }
}

async fn answer(
    hub: &Arc<Hub>,
    forward: &mpsc::UnboundedSender<HostCall>,
    asked: Asked,
) -> Result<Value, String> {
    let field = |name: &str| -> Result<String, String> {
        match asked.fields.get(name) {
            Some(Value::String(text)) => Ok(text.clone()),
            _ => Err(format!("the host line needs the text field {name}")),
        }
    };
    let op = match asked.op.as_str() {
        "card" => {
            let (card, part) = (field("card")?, field("part")?);
            let folder = hub.status().artifacts_dir;
            // A file read blocks; keep it off the server's threads.
            let read = tokio::task::spawn_blocking(move || cards::read(&folder, &card, &part));
            let (bytes, _) = read.await.ok().flatten().ok_or(NOT_FOUND)?;
            return Ok(Value::String(STANDARD.encode(bytes)));
        }
        "picture" => {
            let read = outputs::read_picture(hub, &field("path")?).await;
            let (bytes, _) = read.ok_or(NOT_FOUND)?;
            return Ok(Value::String(STANDARD.encode(bytes)));
        }
        "pdf" => {
            let bytes = outputs::read_pdf(hub, &field("path")?).await;
            return Ok(Value::String(STANDARD.encode(bytes.ok_or(NOT_FOUND)?)));
        }
        "open_link" => HostOp::OpenLink {
            url: link(field("url")?)?,
        },
        "reveal" => HostOp::Reveal {
            path: field("path")?,
        },
        "edit" => HostOp::Edit {
            path: field("path")?,
            editor: field("editor")?,
        },
        "use" => HostOp::Use {
            interface: field("interface")?,
        },
        _ => return Err(UNSUPPORTED.to_owned()),
    };
    let (reply, answered) = oneshot::channel();
    // No launcher listening, or one that drops the call: this app cannot do it.
    forward
        .send(HostCall { op, reply })
        .map_err(|_| UNSUPPORTED.to_owned())?;
    answered
        .await
        .map_err(|_| UNSUPPORTED.to_owned())?
        .map(|()| Value::Bool(true))
}

/// A link that may be handed to the user's browser: `http` or `https`, one plain line.
fn link(url: String) -> Result<String, String> {
    let web = url.starts_with("http://") || url.starts_with("https://");
    let plain = url.len() <= MAX_LINK && !url.chars().any(|c| c.is_control() || c.is_whitespace());
    match web && plain {
        true => Ok(url),
        false => Err("only http and https links are opened".to_owned()),
    }
}
