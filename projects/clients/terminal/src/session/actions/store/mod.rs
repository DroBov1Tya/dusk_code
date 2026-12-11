//! The Workshop's calls to the store and the skill packs. Each says what it is doing in
//! the window before the core answers, since the store is read over the network.
//! A listing's files, for the Workshop's contents panel, are in `contents`.

pub mod contents;

use anyhow::Result;
use dusk_core::client::Client;
use dusk_protocol::{
    client::{Answer, Command, Switch},
    config::McpState,
    plugin::{Listing, Order, UpdateReport},
};
use ratatui::DefaultTerminal;

use crate::app::{App, Item, Panel, Reviewed, Step, Workshop};
use crate::ui;

pub async fn load(client: &Client, app: &mut App, terminal: &mut DefaultTerminal) -> Result<()> {
    if let Some(view) = workshop(app) {
        view.step = None;
        view.listings = None;
    }
    terminal.draw(|frame| ui::draw(frame, app))?;
    read(client, app).await;
    Ok(())
}

pub async fn install(
    client: &Client,
    app: &mut App,
    terminal: &mut DefaultTerminal,
    listing: &Listing,
    sha256: Option<&str>,
) -> Result<()> {
    let (name, version) = (&listing.name, &listing.version);
    working(app, format!("installing {name} {version}"));
    terminal.draw(|frame| ui::draw(frame, app))?;
    let step = match client.plugins().install(listing, sha256).await {
        Ok(()) => Step::Done(format!("{name} {version} installed and switched on")),
        Err(error) => Step::Failed(format!("{name} not installed: {error:#}")),
    };
    finish(client, app, step).await;
    Ok(())
}

/// Reads the files an Unverified listing would write into its open question.
pub async fn review(client: &Client, app: &mut App, source: &str, name: &str) {
    let read = match client.plugins().review(source, name).await {
        Ok(review) => Reviewed::Read(Box::new(review)),
        Err(error) => Reviewed::Failed(format!("{error:#}")),
    };
    if let Some(confirm) = workshop(app).and_then(|view| view.confirm.as_mut())
        && confirm.listing.source == source
        && confirm.listing.name == name
    {
        confirm.review = Some(read);
    }
}

pub async fn remove(
    client: &Client,
    app: &mut App,
    terminal: &mut DefaultTerminal,
    name: String,
) -> Result<()> {
    working(app, format!("removing {name}"));
    terminal.draw(|frame| ui::draw(frame, app))?;
    let step = match client.plugins().remove(&name).await {
        Ok(()) => Step::Done(format!("{name} removed")),
        Err(error) => Step::Failed(format!("{name} not removed: {error:#}")),
    };
    finish(client, app, step).await;
    Ok(())
}

/// Updates what asks for nothing more, then says what was updated and what was left.
pub async fn update_all(
    client: &Client,
    app: &mut App,
    terminal: &mut DefaultTerminal,
) -> Result<()> {
    working(app, "updating everything that asks for nothing more".into());
    terminal.draw(|frame| ui::draw(frame, app))?;
    let step = match client.plugins().update_all().await {
        Ok(report) => Step::Done(said(&report)),
        Err(error) => Step::Failed(format!("not updated: {error:#}")),
    };
    finish(client, app, step).await;
    Ok(())
}

fn said(report: &UpdateReport) -> String {
    let mut parts = Vec::new();
    match report.updated.is_empty() {
        true => parts.push("nothing was updated".to_owned()),
        false => parts.push(format!("updated {}", report.updated.join(", "))),
    }
    for (name, why) in &report.skipped {
        parts.push(format!("{name} left for you: {why}"));
    }
    parts.join("; ")
}

/// Switches a pack or one of its skills, then reads the packs again.
pub async fn switch(client: &Client, app: &mut App, switch: Switch, on: bool) {
    if let Err(error) = client.settings().switch(switch, on).await {
        app.error(format!("cannot switch it: {error:#}"));
        return;
    }
    packs(client, app).await;
}

/// Switches an installed plugin, connector, skill or agent, then reads the switches again.
pub async fn switch_item(client: &Client, app: &mut App, item: Item, on: bool) {
    let settings = client.settings();
    let (name, done) = match &item {
        Item::Plugin(name) => (name, settings.plugin_enabled(name, on).await),
        Item::Connector(name) => (name, settings.switch(Switch::Mcp(name.clone()), on).await),
        Item::Skill(name) => (name, settings.switch(Switch::Skill(name.clone()), on).await),
        Item::Agent(name) => (name, settings.switch(Switch::Agent(name.clone()), on).await),
    };
    let step = match done {
        Ok(()) => Step::Done(format!("{name} switched {}", if on { "on" } else { "off" })),
        Err(error) => Step::Failed(format!("cannot switch {name}: {error:#}")),
    };
    let found = states(client).await;
    if let Some(view) = workshop(app) {
        view.on = found;
        view.step = Some(step);
    }
}

/// Whether each installed plugin, connector, skill and agent is on. Plugins come from the
/// status; the rest from the settings, read once.
async fn states(client: &Client) -> Vec<(Item, bool)> {
    let mut found: Vec<(Item, bool)> = client
        .status
        .borrow()
        .plugins
        .iter()
        .map(|plugin| (Item::Plugin(plugin.name.clone()), plugin.enabled))
        .collect();
    if let Ok(Answer::Settings(settings)) = client.command(Command::Settings).await {
        found.extend(settings.mcp.iter().map(|server| {
            (
                Item::Connector(server.name.clone()),
                server.state != McpState::Off,
            )
        }));
        found.extend(
            settings
                .skills
                .iter()
                .map(|skill| (Item::Skill(skill.name.clone()), skill.enabled)),
        );
        let mut agents = vec![&settings.agents.root];
        while let Some(agent) = agents.pop() {
            agents.extend(agent.children.iter());
            found.push((Item::Agent(agent.name.clone()), agent.enabled));
        }
    }
    found
}

async fn packs(client: &Client, app: &mut App) {
    let result = client.catalog().skill_packs().await;
    match result {
        Ok(packs) => {
            if let Some(view) = workshop(app) {
                view.packs = Some(packs);
            }
        }
        Err(error) => app.error(format!("cannot read the skill packs: {error:#}")),
    }
}

fn workshop(app: &mut App) -> Option<&mut Workshop> {
    match &mut app.panel {
        Some(Panel::Workshop(view)) => Some(view),
        _ => None,
    }
}

fn working(app: &mut App, what: String) {
    if let Some(view) = workshop(app) {
        view.confirm = None;
        view.step = Some(Step::Working(what));
    }
}

/// Reads the list again so its states are current, then says how the step went; a failed
/// step outranks a failed read.
async fn finish(client: &Client, app: &mut App, step: Step) {
    read(client, app).await;
    if let Some(view) = workshop(app)
        && (matches!(step, Step::Failed(_)) || view.step.is_none())
    {
        view.step = Some(step);
    }
}

async fn read(client: &Client, app: &mut App) {
    if workshop(app).is_none() {
        return;
    }
    // Every kind in the core's order, once: the tab, category, search, switches and sort
    // narrow and order it in the panel.
    let result = client.plugins().store(Order::Trust, None, Vec::new()).await;
    packs(client, app).await;
    let found = states(client).await;
    if let Some(view) = workshop(app) {
        view.on = found;
    }
    let Some(view) = workshop(app) else {
        return;
    };
    match result {
        Ok(list) => {
            view.listings = Some(list.listings);
            view.failed = list.failed;
            let rows = view.shown().len();
            view.selected = view.selected.min(rows.saturating_sub(1));
            view.step = None;
        }
        Err(error) => view.step = Some(Step::Failed(format!("cannot read the store: {error:#}"))),
    }
}
