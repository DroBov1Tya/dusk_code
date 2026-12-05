//! Serves the web client over a core of its own, for working on the client:
//! `cargo run -p dusk_server --example serve -- [port] [existing isolated data directory]`.

use dusk_core::app::{Paths, start_hub};
use dusk_server::{Config, start};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let port: u16 = std::env::args()
        .nth(1)
        .and_then(|p| p.parse().ok())
        .unwrap_or(0);
    let paths = match std::env::args_os().nth(2) {
        Some(root) => {
            let root = std::path::PathBuf::from(root).canonicalize()?;
            Paths::new(root.join("config"), root.join("work"))
        }
        None => Paths::from_home()?,
    };
    let hub = start_hub(paths, None).await?;
    let config = Config {
        bind: ([127, 0, 0, 1], port).into(),
        ..Config::default()
    };
    let server = start(hub, config).await?;
    println!("open {}", server.sign_in_url());
    tokio::signal::ctrl_c().await?;
    server.stop().await;
    Ok(())
}
