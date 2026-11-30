//! What the start shows once: what an update brought, the first start of a new version;
//! and on a clean install, the welcome: a model to connect, how much the agent may do
//! without asking, and done. Both are remembered in the terminal's preferences, so they
//! never come back. People who already have a provider never see the welcome.

use std::sync::atomic::{AtomicBool, Ordering};

use dusk_core::client::Client;
use dusk_protocol::client::{Answer, Command};

use super::prefs::Prefs;
use crate::app::{
    App, Panel,
    sheet::{Page, Sheet, Welcome},
};

/// The welcome was closed in this run. The preferences remember it for the next start;
/// this holds it even when they cannot be written, so it does not open again.
static CLOSED: AtomicBool = AtomicBool::new(false);

/// The welcome was closed, with Esc or done.
pub fn closed() {
    CLOSED.store(true, Ordering::Relaxed);
}

/// Whether the welcome is under way: it comes back once a form opened from it closes.
#[derive(Default)]
pub struct Greeting {
    welcoming: bool,
    /// Whether the system confines commands, for the Access page.
    sandbox: bool,
}

impl Greeting {
    /// What's new after an update, else the welcome on a clean install.
    pub async fn start(client: &Client, app: &mut App) -> Self {
        let prefs = Prefs::load();
        let version = dusk_core::app::VERSION;
        if prefs.seen_version != version {
            // A first start ever has nothing to compare with and only notes the version.
            if !prefs.seen_version.is_empty() {
                let from = Some(prefs.seen_version.clone());
                app.panel = Some(Panel::Sheet(Box::new(Sheet::WhatsNew { from, row: 0 })));
            }
            Prefs::change(|prefs| prefs.seen_version = version.to_owned());
        }
        if prefs.welcome_done || app.panel.is_some() {
            return Self::default();
        }
        match client.command(Command::Provider { name: None }).await {
            Ok(Answer::Providers { providers, .. }) if providers.is_empty() => {}
            Ok(_) => return Self::default(),
            Err(error) => {
                tracing::warn!("cannot list the providers: {error:#}");
                return Self::default();
            }
        }
        let sandbox = match client.command(Command::Settings).await {
            Ok(Answer::Settings(settings)) => settings.sandbox,
            _ => true,
        };
        let welcome = Welcome::new(Page::Model, sandbox, app.status.approvals, None);
        app.panel = Some(Panel::Sheet(Box::new(Sheet::Welcome(welcome))));
        Self {
            welcoming: true,
            sandbox,
        }
    }

    /// Opens the welcome again where it was left for the connect form: on the Access page
    /// once a model is chosen.
    pub fn resume(&mut self, app: &mut App) {
        if !self.welcoming {
            return;
        }
        if CLOSED.load(Ordering::Relaxed) || Prefs::load().welcome_done {
            self.welcoming = false;
            return;
        }
        if let Some(Panel::Sheet(sheet)) = &mut app.panel
            && let Sheet::Welcome(welcome) = sheet.as_mut()
        {
            welcome.model = app.status.model.clone();
            welcome.chosen = app.status.approvals;
            return;
        }
        if app.panel.is_some() {
            return;
        }
        let model = app.status.model.clone();
        let page = if model.is_some() {
            Page::Access
        } else {
            Page::Model
        };
        let welcome = Welcome::new(page, self.sandbox, app.status.approvals, model);
        app.panel = Some(Panel::Sheet(Box::new(Sheet::Welcome(welcome))));
    }
}
