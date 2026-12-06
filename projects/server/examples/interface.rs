//! Starts a plugin's interface over a core of its own, for working on the plugin without
//! the desktop app: `cargo run -p dusk_server --example interface -- <plugin> [existing
//! isolated data directory]`. The plugin must be installed and on in that core. The host
//! lines a launcher does (`open_link`, `reveal`, `edit`, `use`) are printed, not done.

#[cfg(unix)]
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    use anyhow::Context;
    use dusk_core::{
        app::{Paths, start_hub},
        client::Scope,
    };
    use dusk_protocol::client::{Hello, OwnerKind};
    use dusk_server::interface::{Happened, start};

    let mut arguments = std::env::args_os().skip(1);
    let plugin = arguments
        .next()
        .and_then(|name| name.into_string().ok())
        .context("usage: interface <plugin> [existing isolated data directory]")?;
    let paths = match arguments.next() {
        Some(root) => {
            let root = std::path::PathBuf::from(root).canonicalize()?;
            Paths::new(root.join("config"), root.join("work"))
        }
        None => Paths::from_home()?,
    };
    let hub = start_hub(paths, None).await?;
    // The owner keeps the core up, as the desktop app does behind an interface.
    let _owner = hub.attach_owner(Hello::new("interface-example"), Scope::full())?;
    let mut running = start(&hub, &plugin, OwnerKind::Serve).await?;
    println!("{} is attached", running.title);
    loop {
        tokio::select! {
            happened = running.next() => match happened {
                Happened::Host(call) => {
                    println!("host line: {:?}", call.op);
                    call.answer(Ok(()));
                }
                Happened::Ended(ended) => {
                    println!("ended: {ended:?}");
                    return Ok(());
                }
            },
            _ = tokio::signal::ctrl_c() => {
                println!("ended: {:?}", running.stop().await);
                return Ok(());
            }
        }
    }
}

#[cfg(not(unix))]
fn main() {
    eprintln!("interfaces of plugins start only on unix");
}
