//! One running interface, from its hello to its end: its host lines are answered, and
//! how it left is told to whoever started it.

use std::{sync::Arc, time::Duration};

use dusk_core::client::{Client, Hub};
use dusk_protocol::{client::OwnerKind, plugin::PressContext};
use dusk_server::interface::{Ended, Happened, HostOp, Running};

use super::{Choice, handoff};

/// How long a program has to exit by itself after `use` was answered, before it is
/// stopped: as long as it has after its stdin ends.
const LEAVE: Duration = Duration::from_secs(3);

/// How an interface left.
#[derive(Debug, PartialEq, Eq)]
pub enum Left {
    /// Its user closed its window or quit, or the app stopped it.
    Closed,
    /// It asked for another interface, which is there to be started.
    Use(Choice),
    /// It did not start, or ended badly; one line saying why.
    Failed(String),
}

/// Starts `plugin`'s interface and carries it until it ends.
pub async fn run(hub: Arc<Hub>, owner: Arc<Client>, plugin: String) -> Left {
    let mut running = match dusk_server::interface::start(&hub, &plugin, OwnerKind::Gui).await {
        Ok(running) => running,
        Err(error) => return Left::Failed(format!("{error:#}")),
    };
    loop {
        match running.next().await {
            Happened::Host(call) => {
                let HostOp::Use { interface } = &call.op else {
                    let done = handoff::answer(&call.op, &owner).await;
                    call.answer(done);
                    continue;
                };
                match another(&hub, interface) {
                    Ok(choice) => {
                        call.answer(Ok(()));
                        leave(running).await;
                        return Left::Use(choice);
                    }
                    Err(error) => call.answer(Err(error)),
                }
            }
            Happened::Ended(Ended::Exited | Ended::Stopped) => return Left::Closed,
            Happened::Ended(Ended::Failed(reason)) => return Left::Failed(reason),
        }
    }
}

/// Starts the window the button `button` of `plugin` opens and carries it until it ends.
/// It runs beside the app's window, so it never leaves with `Left::Use`.
pub async fn run_window(
    hub: Arc<Hub>,
    owner: Arc<Client>,
    plugin: String,
    button: String,
    context: PressContext,
) -> Left {
    let started =
        dusk_server::interface::start_window(&hub, &plugin, &button, context, OwnerKind::Gui);
    let mut running = match started.await {
        Ok(running) => running,
        Err(error) => return Left::Failed(format!("{error:#}")),
    };
    loop {
        match running.next().await {
            Happened::Host(call) => {
                let done = match &call.op {
                    HostOp::Use { .. } => {
                        Err("a plugin's window cannot switch the interface".to_owned())
                    }
                    op => handoff::answer(op, &owner).await,
                };
                call.answer(done);
            }
            Happened::Ended(Ended::Exited | Ended::Stopped) => return Left::Closed,
            Happened::Ended(Ended::Failed(reason)) => return Left::Failed(reason),
        }
    }
}

/// The interface a program asks for, when it is one that can be started now; the saved
/// choice never moves to something that is not there.
fn another(hub: &Hub, interface: &str) -> Result<Choice, String> {
    let choice = Choice::parse(interface).ok_or("no interface has that name")?;
    if let Choice::Plugin(name) = &choice {
        hub.plugin_interface(name)
            .map_err(|error| format!("{error:#}"))?;
    }
    Ok(choice)
}

/// Lets a program that was told yes read the answer and exit, then sees it gone.
async fn leave(mut running: Running) {
    let gone = async {
        // A host line sent meanwhile is dropped, so answered "unsupported".
        while !matches!(running.next().await, Happened::Ended(_)) {}
    };
    if tokio::time::timeout(LEAVE, gone).await.is_err() {
        running.stop().await;
    }
}
