//! The core's requests as typed calls, so a view says what it wants and not which
//! response variant carries it. Every error is the core's own text.

use crate::link::request;
use dusk_protocol::{
    client::{Answer, Command, Request, Response},
    config::Settings,
    system::{LinkPreview, SystemReport},
    thread::ContextReport,
};

use super::*;

/// A web page's title and description, as the core read them, for a link's hover card.
pub async fn link_preview(url: String) -> Res<Option<LinkPreview>> {
    ask!(Request::LinkPreview { url }, Response::LinkPreview(preview) => preview)
}

pub async fn command(command: Command) -> Res<Answer> {
    ask!(Request::Command(command), Response::Answer(a) => *a)
}

pub async fn settings_panel() -> Res<Settings> {
    match command(Command::Settings).await? {
        Answer::Settings(panel) => Ok(*panel),
        other => Err(format!("The core answered {other:?}, not the settings.")),
    }
}

pub async fn context_report(thread_id: Option<String>) -> Res<ContextReport> {
    match command(Command::Context { thread_id }).await? {
        Answer::Context(report) => Ok(report),
        other => Err(format!("The core answered {other:?}, not a report.")),
    }
}

/// Tells the core that the control with this id was pressed (`ui::presses`).
pub async fn pressed(control: String) -> Res<()> {
    done(Request::Pressed { control }).await
}

pub async fn system_report() -> Res<SystemReport> {
    ask!(Request::SystemReport, Response::System(r) => r)
}

pub async fn install_update(tag: String) -> Res<String> {
    ask!(Request::InstallUpdate { tag }, Response::Installed(i) => {
        i.lines.into_iter().chain(i.left).collect::<Vec<_>>().join("; ")
    })
}
