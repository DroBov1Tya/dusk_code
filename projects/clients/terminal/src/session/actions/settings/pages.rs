//! What the later settings pages ask of the core: the defaults of new chats and the
//! subagent tiers, the mode, the arbiter, the secrets, the web server, the store sources,
//! the logs, the providers and the profile; and reading what those pages show.

use dusk_core::client::Client;
use dusk_protocol::{
    client::{Answer, Command},
    config::{Arbiter, SecretsInfo},
    thread::short_size,
};

use crate::app::settings::{EditTarget, SettingsAsk};
use crate::app::{App, Panel, SettingCategory, SettingsView};
use crate::session::{answers::answer, thread::OpenThread, web};

fn view(app: &mut App) -> Option<&mut SettingsView> {
    match &mut app.panel {
        Some(Panel::Settings(view)) => Some(view),
        _ => None,
    }
}

/// Says why a request of the open page failed, on the page.
fn problem(app: &mut App, text: String) {
    match view(app) {
        Some(view) => view.pages.problem = Some(text),
        None => app.error(text),
    }
}

pub async fn apply(
    client: &Client,
    app: &mut App,
    open: &mut Option<OpenThread>,
    ask: SettingsAsk,
) {
    match ask {
        SettingsAsk::Mode(name) => match client.settings().mode(&name).await {
            Ok(()) => {
                app.mode = name.clone();
                app.flash = Some(format!("Mode: {}", name.to_lowercase()));
                answer(client, app, open, Command::Settings).await;
            }
            Err(error) => app.error(format!("cannot switch the mode: {error:#}")),
        },
        SettingsAsk::DefaultModel(name) => default_model(client, app, name).await,
        SettingsAsk::DefaultEffort(level) => default_effort(client, app, open, level).await,
        SettingsAsk::Tier(tier, model) => {
            match client.settings().model_tier(tier, model.as_deref()).await {
                Ok(()) => {
                    let shown = model.as_deref().unwrap_or("the chat's model");
                    app.flash = Some(format!("{} subagent model: {shown}", tier.name()));
                    // The status says so too; shown at once meanwhile.
                    if let Some(view) = view(app) {
                        let state = match tier {
                            dusk_protocol::config::ModelTier::Strong => &mut view.tiers.strong,
                            dusk_protocol::config::ModelTier::Default => &mut view.tiers.default,
                            dusk_protocol::config::ModelTier::Weak => &mut view.tiers.weak,
                        };
                        state.chosen = model;
                        state.missing = false;
                    }
                    // The row is changed now, or back to its default: its reset follows.
                    answer(client, app, open, Command::Settings).await;
                }
                Err(error) => app.error(format!("cannot set the {} tier: {error:#}", tier.name())),
            }
        }
        SettingsAsk::LoadModels => load_models(client, app).await,
        SettingsAsk::Arbiter { model, prompt } => arbiter(client, app, open, model, prompt).await,
        SettingsAsk::SetSecret { name, value } => {
            // The value is dropped here; neither it nor its length is said anywhere.
            let kept = client.settings().set_secret(&name, &value).await;
            drop(value);
            match kept {
                Ok(()) => {
                    app.flash = Some(format!("{name} kept in the keychain"));
                    if let Some(view) = view(app) {
                        view.pages.secrets = None;
                    }
                }
                Err(error) => problem(app, format!("not kept: {error:#}")),
            }
        }
        SettingsAsk::DeleteSecret(name) => match client.settings().delete_secret(&name).await {
            Ok(()) => {
                app.flash = Some(format!("{name} cleared from the keychain"));
                if let Some(view) = view(app) {
                    view.pages.secrets = None;
                }
            }
            Err(error) => problem(app, format!("not cleared: {error:#}")),
        },
        SettingsAsk::ProbeSource { url, key } => {
            let probe = client.plugins().probe_source(&url, &key).await;
            if let Some(view) = view(app) {
                match probe {
                    Ok(probe) => view.pages.probe = Some(probe),
                    Err(error) => view.pages.problem = Some(format!("{error:#}")),
                }
            }
        }
        SettingsAsk::AddSource { url, key } => {
            match client.plugins().add_source(&url, &key).await {
                Ok(()) => {
                    app.flash = Some(format!("{url} added to the store sources"));
                    if let Some(view) = view(app) {
                        view.pages.probe = None;
                        view.pages.source_url.clear();
                        view.pages.source_key.clear();
                        view.pages.sources = None;
                    }
                }
                Err(error) => problem(app, format!("not added: {error:#}")),
            }
        }
        SettingsAsk::RemoveSource(name) => match client.plugins().remove_source(&name).await {
            Ok(()) => {
                app.flash = Some(format!("{name} removed from the store sources"));
                if let Some(view) = view(app) {
                    view.pages.sources = None;
                }
            }
            Err(error) => problem(app, format!("not removed: {error:#}")),
        },
        SettingsAsk::Web(on) => set_web(app, on).await,
        SettingsAsk::ClearLogs => match client.settings().clear_logs().await {
            Ok(freed) => {
                app.flash = Some(format!("Cleared {} of logs", short_size(freed)));
                // Read again on the next tick.
                if let Some(view) = view(app) {
                    view.system = None;
                }
            }
            Err(error) => app.error(format!("cannot clear the logs: {error:#}")),
        },
        SettingsAsk::RemoveAllProviders => match client.settings().remove_all_providers().await {
            Ok(()) => {
                app.flash =
                    Some("Every provider removed; /connect adds one, chats stay".to_owned());
                answer(client, app, open, Command::Settings).await;
            }
            Err(error) => app.error(format!("cannot remove the providers: {error:#}")),
        },
        SettingsAsk::SaveProfile(profile) => {
            let saved = client.catalog().save_profile(profile).await;
            match saved {
                Ok(()) => app.flash = Some("@me files saved".to_owned()),
                Err(error) => problem(app, format!("not saved: {error:#}")),
            }
            // What the core holds now is what the page shows, saved or not.
            if let Some(view) = view(app) {
                view.pages.profile = None;
            }
        }
        SettingsAsk::DeleteSnippet(name) => {
            match client.catalog().save_snippet(&name, "").await {
                Ok(()) => app.flash = Some(format!("@{name} deleted")),
                Err(error) => problem(app, format!("not deleted: {error:#}")),
            }
            if let Some(view) = view(app) {
                view.pages.snippets = None;
            }
        }
    }
}

/// The model new chats start with; the open chat keeps its own, as on the desktop.
async fn default_model(client: &Client, app: &mut App, name: String) {
    let command = Command::Model {
        name: Some(name),
        thread_id: None,
    };
    match client.command(command).await {
        Ok(Answer::ModelSwitched { name, unlisted }) => {
            app.flash = Some(match unlisted {
                true => format!("Model for new chats: {name} (not in the provider's list)"),
                false => format!("Model for new chats: {name}"),
            });
            if let Some(view) = view(app) {
                view.selected_model = Some(name);
            }
        }
        Ok(_) => {}
        Err(error) => problem(app, format!("cannot choose the model: {error:#}")),
    }
}

/// The effort new chats start with; the open chat keeps its own.
async fn default_effort(
    client: &Client,
    app: &mut App,
    open: &mut Option<OpenThread>,
    level: String,
) {
    let command = Command::Effort {
        level: Some(level),
        thread_id: None,
    };
    match client.command(command).await {
        Ok(Answer::Effort { current, .. }) => {
            let name = current.map_or("default", |effort| effort.name());
            app.flash = Some(format!("Effort for new chats: {name}"));
            if let Some(view) = view(app) {
                view.effort = current;
            }
            // The changed rows are read again, so `d` resets the effort it just set.
            answer(client, app, open, Command::Settings).await;
        }
        Ok(_) => {}
        Err(error) => problem(app, format!("cannot set the effort: {error:#}")),
    }
}

/// Fills the open picker with the models the providers list.
async fn load_models(client: &Client, app: &mut App) {
    let command = Command::Model {
        name: None,
        thread_id: None,
    };
    let answered = client.command(command).await;
    let Some(view) = view(app) else {
        return;
    };
    match answered {
        Ok(Answer::Providers { current, providers }) => {
            view.fill_models(current.as_deref(), &providers)
        }
        Ok(_) => view.fill_models(None, &[]),
        Err(error) => {
            view.picker = None;
            view.pages.problem = Some(format!("cannot list the models: {error:#}"));
        }
    }
}

async fn arbiter(
    client: &Client,
    app: &mut App,
    open: &mut Option<OpenThread>,
    model: Option<String>,
    prompt: Option<String>,
) {
    let arbiter = Arbiter {
        model,
        prompt: prompt.clone(),
    };
    if let Err(error) = client.settings().arbiter(arbiter).await {
        match view(app).and_then(|view| view.editor.as_mut()) {
            Some(editor) if editor.target == EditTarget::ArbiterPrompt => {
                editor.error = Some(format!("not saved: {error:#}"));
            }
            _ => app.error(format!("cannot save the arbiter: {error:#}")),
        }
        return;
    }
    if let Some(view) = view(app) {
        let shown = prompt.unwrap_or_else(|| view.arbiter_default.clone());
        if let Some(editor) = view
            .editor
            .as_mut()
            .filter(|editor| editor.target == EditTarget::ArbiterPrompt)
        {
            editor.reload(shown);
        }
    }
    app.flash = Some("Arbiter saved".to_owned());
    answer(client, app, open, Command::Settings).await;
}

/// Starts or stops the web server this process owns, as the desktop's switch does.
async fn set_web(app: &mut App, on: bool) {
    let Some(view) = view(app) else {
        return;
    };
    let (others, port) = (view.pages.web.others, view.pages.web.port);
    if !on {
        web::stop().await;
        view.pages.web.url = None;
        app.flash = Some("Web access stopped".to_owned());
        return;
    }
    match web::start(others, port).await {
        Ok(url) => {
            view.pages.web.url = Some(url);
            view.pages.problem = None;
            app.flash = Some("Serving the chats; open the address once".to_owned());
        }
        Err(error) => view.pages.problem = Some(format!("cannot serve the chats: {error:#}")),
    }
}

/// Reads what the open page shows and is not read yet: the secrets, the sources, the
/// profile and snippets; and how the web server and the tiers stand now.
pub async fn load_wanted(client: &Client, app: &mut App) {
    let Some(view) = view(app) else {
        return;
    };
    view.tiers = client.status.borrow().model_tiers.clone();
    match view.category {
        Some(SettingCategory::WebAccess) => view.pages.web.url = web::url(),
        Some(SettingCategory::Secrets) if view.pages.secrets.is_none() => {
            let info = client.catalog().secrets().await;
            view.pages.secrets = Some(info.unwrap_or_else(|error| SecretsInfo {
                keychain: true,
                in_config: false,
                problem: Some(format!("{error:#}")),
                entries: Vec::new(),
            }));
        }
        Some(SettingCategory::StoreSources) if view.pages.sources.is_none() => {
            match client.plugins().sources().await {
                Ok(rows) => view.pages.sources = Some(rows),
                Err(error) => {
                    view.pages.sources = Some(Vec::new());
                    view.pages.problem = Some(format!("cannot read the sources: {error:#}"));
                }
            }
        }
        Some(SettingCategory::AboutMe)
            if view.pages.profile.is_none() || view.pages.snippets.is_none() =>
        {
            let catalog = client.catalog();
            match catalog.profile().await {
                Ok(profile) => view.pages.profile = Some(profile),
                Err(error) => {
                    view.pages.profile = Some(Default::default());
                    view.pages.problem = Some(format!("cannot read the profile: {error:#}"));
                }
            }
            match catalog.snippets().await {
                Ok(snippets) => view.pages.snippets = Some(snippets),
                Err(error) => {
                    view.pages.snippets = Some(Vec::new());
                    view.pages.problem = Some(format!("cannot read the snippets: {error:#}"));
                }
            }
        }
        _ => {}
    }
}
