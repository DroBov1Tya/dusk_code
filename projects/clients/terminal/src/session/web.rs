//! The web server this process serves browsers from, over the hub it owns, as the
//! desktop's Settings start and stop theirs. `--web` puts its server here too, so the
//! settings show it and can stop it; the process stops whatever runs here as it exits.

use anyhow::{Result, anyhow};
use dusk_core::client::Hub;
use dusk_server::{Config, WebServer};
use std::{
    net::{IpAddr, Ipv4Addr},
    sync::{Arc, Mutex, OnceLock},
};

/// The hub of this process, given once at start.
static HUB: OnceLock<Arc<Hub>> = OnceLock::new();

/// The server running now, if any.
static SERVER: Mutex<Option<WebServer>> = Mutex::new(None);

/// Gives the hub of this process, which a server started later serves.
pub fn own(hub: Arc<Hub>) {
    let _ = HUB.set(hub);
}

/// Keeps a server started elsewhere, such as by `--web`.
pub fn keep(server: WebServer) {
    if let Ok(mut slot) = SERVER.lock() {
        *slot = Some(server);
    }
}

/// The address to open once, with the token of this run, while a server runs.
pub fn url() -> Option<String> {
    SERVER.lock().ok()?.as_ref().map(WebServer::sign_in_url)
}

/// Starts the server on this machine only, or for other devices too; one runs at most.
pub async fn start(others: bool, port: u16) -> Result<String> {
    if let Some(url) = url() {
        return Ok(url);
    }
    let hub = HUB
        .get()
        .cloned()
        .ok_or_else(|| anyhow!("this process cannot serve the chats"))?;
    let address = match others {
        true => IpAddr::V4(Ipv4Addr::UNSPECIFIED),
        false => IpAddr::V4(Ipv4Addr::LOCALHOST),
    };
    let config = Config {
        bind: (address, port).into(),
        ..Config::default()
    };
    let server = dusk_server::start(hub, config).await?;
    let url = server.sign_in_url();
    keep(server);
    Ok(url)
}

/// Stops the server, if one runs; browsers lose it at once.
pub async fn stop() {
    let server = SERVER.lock().ok().and_then(|mut slot| slot.take());
    if let Some(server) = server {
        server.stop().await;
    }
}
