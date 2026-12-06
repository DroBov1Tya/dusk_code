//! Opens the window a plugin's button opens (`action: {window: [...]}`) over a core of its
//! own, for working on the plugin without the desktop app: `cargo run -p dusk_server
//! --example window -- <plugin> <button> <existing isolated data directory> [project
//! folder]`. The plugin must be installed in that core; it is switched on there, which in
//! the app is its user's agreement, and a project folder not saved yet is saved, named
//! after the folder. The host lines the app would do (`open_link`, `reveal`, `edit`) are
//! printed, not done.

#[cfg(unix)]
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    use anyhow::Context;
    use dusk_core::{
        app::{Paths, start_hub},
        client::Scope,
    };
    use dusk_protocol::{
        client::{Hello, OwnerKind, ProjectRequest, Request, Response, SettingsRequest},
        plugin::PressContext,
    };
    use dusk_server::interface::{Happened, start_window};

    const USAGE: &str = "usage: window <plugin> <button> <existing isolated data directory> \
                         [project folder]";
    let mut arguments = std::env::args_os().skip(1).map(|word| word.into_string());
    let mut word = || arguments.next().transpose().ok().flatten();
    let plugin = word().context(USAGE)?;
    let button = word().context(USAGE)?;
    // Never the user's own config: the window acts as them.
    let root = std::path::PathBuf::from(word().context(USAGE)?).canonicalize()?;
    let project = word()
        .map(|folder| std::path::PathBuf::from(folder).canonicalize())
        .transpose()?;
    let hub = start_hub(Paths::new(root.join("config"), root.join("work")), None).await?;
    // The owner keeps the core up, as the desktop app does behind a window.
    let owner = hub.attach_owner(Hello::new("window-example"), Scope::full())?;
    let on = Request::Settings(SettingsRequest::PluginEnabled {
        name: plugin.clone(),
        enabled: true,
    });
    if let Response::Error(error) = owner.request(on).await {
        anyhow::bail!("cannot switch {plugin} on: {error}");
    }
    if let Some(dir) = &project {
        let saved = match owner.request(Request::Project(ProjectRequest::List)).await {
            Response::Projects(projects) => projects.iter().any(|saved| saved.dir == *dir),
            other => anyhow::bail!("cannot list the projects: {other:?}"),
        };
        let name = dir
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let save = ProjectRequest::Save {
            id: None,
            name,
            description: String::new(),
            dir: dir.clone(),
        };
        if !saved && let Response::Error(error) = owner.request(Request::Project(save)).await {
            anyhow::bail!("cannot save the project: {error}");
        }
    }
    let context = PressContext {
        project: project.map(|dir| dir.to_string_lossy().into_owned()),
        ..PressContext::default()
    };
    let mut running = start_window(&hub, &plugin, &button, context, OwnerKind::Gui).await?;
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
    eprintln!("windows of plugins start only on unix");
}
