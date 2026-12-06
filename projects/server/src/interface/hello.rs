//! The handshake of an interface program: one hello line, one greeting back. There is no
//! proof: the core started the program itself and holds both ends of its pipes. The
//! version range, the name rule and the refusal's words are the socket's.

use std::sync::Arc;

use anyhow::{Context, Result, bail};
use dusk_core::{
    app::VERSION,
    client::{Client, Hub, Need, Scope},
};
use dusk_protocol::client::{
    CoreInfo, Event, Greeting, Hello, OLDEST_PROTOCOL, OwnerKind, PROTOCOL_VERSION, Refusal,
};
use serde::Deserialize;
use tokio::{
    io::{AsyncRead, AsyncWrite},
    sync::mpsc,
};

use super::pipe::Pipe;
use crate::{
    local::handshake::{HANDSHAKE, speaks, versions},
    stream::Frames,
};

/// The scope's name in the welcome.
const SCOPE: &str = "interface";

/// The hello of an interface: no claim and no nonce. Fields this core does not know are
/// passed over, so a later one can be added.
#[derive(Deserialize)]
struct InterfaceHello {
    protocol: u32,
    client: String,
}

/// An interface let in, to be carried by the pump.
pub(super) struct Admitted {
    pub id: u64,
    pub client: Arc<Client>,
    pub events: mpsc::UnboundedReceiver<Event>,
}

/// Reads the hello and answers it. An error is the one line the launcher shows; a hello
/// that can be read but not accepted is told why in a `Refused` first.
pub(super) async fn admit<R, W>(
    hub: &Arc<Hub>,
    pipe: &mut Pipe<R, W>,
    needs: &[Need],
    owner: OwnerKind,
) -> Result<Admitted>
where
    R: AsyncRead + Unpin + Send,
    W: AsyncWrite + Unpin + Send + 'static,
{
    let first = tokio::time::timeout(HANDSHAKE, pipe.line())
        .await
        .context("it said no hello in time")??
        .context("it left before its hello")?;
    let Ok(hello) = serde_json::from_str::<InterfaceHello>(&first) else {
        bail!("its first line is not a hello");
    };
    let info = CoreInfo {
        protocol: PROTOCOL_VERSION,
        oldest: OLDEST_PROTOCOL,
        version: VERSION.to_owned(),
        owner,
        busy: *hub.busy().borrow(),
    };
    if !speaks(hello.protocol) {
        let reason = versions(hello.protocol);
        return refuse(pipe, Refusal::Version, reason, info).await;
    }
    // Frames of every protocol in the range are read by this core, so the client is
    // attached as one of its own version; its name is checked by the hello's own rule.
    let attached = Hello::new(&hello.client);
    if let Err(code) = attached.accepted() {
        return refuse(pipe, code, code.to_string(), info).await;
    }
    let Ok(mut client) = hub.attach_labelled(attached, Scope::interface(needs), SCOPE) else {
        let code = Refusal::Stopping;
        return refuse(pipe, code, code.to_string(), info).await;
    };
    let id = client.id().unwrap_or_default();
    let welcome = Greeting::Welcome {
        core: info,
        client_id: id,
        scope: SCOPE.to_owned(),
    };
    say(pipe, &welcome).await?;
    let events = std::mem::replace(&mut client.events, mpsc::unbounded_channel().1);
    Ok(Admitted {
        id,
        client: Arc::new(client),
        events,
    })
}

async fn refuse<R, W>(
    pipe: &mut Pipe<R, W>,
    code: Refusal,
    reason: String,
    core: CoreInfo,
) -> Result<Admitted>
where
    R: AsyncRead + Unpin + Send,
    W: AsyncWrite + Unpin + Send + 'static,
{
    let refused = Greeting::Refused {
        code,
        reason: reason.clone(),
        core,
    };
    // Told when it still reads; refused either way.
    let _ = say(pipe, &refused).await;
    bail!("{reason}")
}

async fn say<R, W>(pipe: &mut Pipe<R, W>, greeting: &Greeting) -> Result<()>
where
    R: AsyncRead + Unpin + Send,
    W: AsyncWrite + Unpin + Send + 'static,
{
    let text = serde_json::to_string(greeting).context("cannot write a greeting")?;
    tokio::time::timeout(HANDSHAKE, pipe.send(text))
        .await
        .context("it does not read")?
}
