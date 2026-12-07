//! Actions on one provider from /model and /connect: check it, reconnect it with a new key,
//! hide or show its models, and check the connect form before it is saved.

use anyhow::Result;
use dusk_core::client::Client;
use dusk_protocol::{
    client::{ProviderTarget, Secret},
    config::ProviderType,
    thread::plural,
};
use ratatui::DefaultTerminal;

use crate::app::{
    App, Panel,
    providers::{Check, FormCheck, ProviderAsk},
};
use crate::session::thread::OpenThread;
use crate::ui;

pub async fn apply(
    client: &Client,
    app: &mut App,
    terminal: &mut DefaultTerminal,
    ask: ProviderAsk,
) -> Result<()> {
    match ask {
        ProviderAsk::Check(name) => check(client, app, terminal, name).await?,
        ProviderAsk::CheckForm {
            kind,
            base_url,
            api_key,
        } => {
            check_form(client, app, terminal, kind, base_url, api_key).await?;
        }
        ProviderAsk::Reconnect { name, api_key } => {
            reconnect(client, app, terminal, name, api_key).await?
        }
        ProviderAsk::ModelsHidden {
            provider,
            models,
            hidden,
        } => models_hidden(client, app, provider, models, hidden).await,
    }
    Ok(())
}

/// Saves the provider of the connect form once it answers. One that does not answer stays
/// in the form with what went wrong; Enter again on the same form saves it anyway, as a
/// server that is down now may answer later.
// The fields of `Action::Connect`, passed on as they are.
#[allow(clippy::too_many_arguments)]
pub async fn connect(
    client: &Client,
    app: &mut App,
    open: &mut Option<OpenThread>,
    terminal: &mut DefaultTerminal,
    kind: ProviderType,
    name: Option<String>,
    base_url: String,
    api_key: Option<String>,
) -> Result<()> {
    let failed_before = matches!(
        &app.panel,
        Some(Panel::Connect(form)) if matches!(form.current_check(), Some(Check::Done(Err(_))))
    );
    if !failed_before {
        let found = check_form(
            client,
            app,
            terminal,
            kind.clone(),
            base_url.clone(),
            api_key.clone().map(Secret),
        )
        .await?;
        if !matches!(found, Check::Done(Ok(_))) {
            return Ok(());
        }
    }
    super::settings::connect(client, app, open, terminal, kind, name, base_url, api_key).await
}

/// Asks the server typed in the connect form for its models; nothing is saved. The answer
/// shows in the form while it holds what was checked.
async fn check_form(
    client: &Client,
    app: &mut App,
    terminal: &mut DefaultTerminal,
    kind: ProviderType,
    base_url: String,
    api_key: Option<Secret>,
) -> Result<Check> {
    set_form_check(app, Check::Running);
    terminal.draw(|frame| ui::draw(frame, app))?;
    let target = ProviderTarget::New {
        kind,
        base_url,
        api_key,
    };
    let found = match client.settings().check_provider(target).await {
        Ok(status) => Check::of(&status),
        Err(error) => Check::failed(&error),
    };
    set_form_check(app, found.clone());
    Ok(found)
}

fn set_form_check(app: &mut App, found: Check) {
    if let Some(Panel::Connect(form)) = &mut app.panel {
        form.error = None;
        form.check = Some(FormCheck {
            asked: form.fingerprint(),
            found,
        });
    }
}

/// Asks one saved provider whether it answers, and shows what it found under its row.
async fn check(
    client: &Client,
    app: &mut App,
    terminal: &mut DefaultTerminal,
    name: String,
) -> Result<()> {
    set_check(app, &name, Check::Running);
    terminal.draw(|frame| ui::draw(frame, app))?;
    let target = ProviderTarget::Saved { name: name.clone() };
    let result = client.settings().check_provider(target).await;
    if let Some(Panel::Models(list)) = &mut app.panel {
        let found = match result {
            Ok(status) => {
                let found = Check::of(&status);
                list.replace_status(status);
                found
            }
            Err(error) => Check::failed(&error),
        };
        list.view.set_check(&name, found);
    }
    Ok(())
}

fn set_check(app: &mut App, name: &str, check: Check) {
    if let Some(Panel::Models(list)) = &mut app.panel {
        list.view.set_check(name, check);
    }
}

/// Builds a saved provider's connection anew, with the key typed or the saved one, and
/// shows what it answers. The provider keeps its name, so its chats keep their model.
async fn reconnect(
    client: &Client,
    app: &mut App,
    terminal: &mut DefaultTerminal,
    name: String,
    api_key: Option<Secret>,
) -> Result<()> {
    set_check(app, &name, Check::Running);
    terminal.draw(|frame| ui::draw(frame, app))?;
    let result = client
        .settings()
        .reconnect_provider(&name, api_key.as_ref().map(|key| key.0.as_str()))
        .await;
    let Some(Panel::Models(list)) = &mut app.panel else {
        return Ok(());
    };
    match result {
        Ok(status) => {
            list.view.set_check(&name, Check::of(&status));
            list.replace_status(status);
            list.view.reconnect = None;
            app.flash = Some(format!("Provider {name} reconnected; its chats stay"));
        }
        Err(error) => {
            list.view.checks.retain(|(checked, _)| *checked != name);
            if let Some(entry) = &mut list.view.reconnect {
                entry.error = Some(format!("Could not reconnect: {error:#}"));
            }
        }
    }
    Ok(())
}

/// Hides models of a provider from the model list or shows them again, and keeps the list
/// in step once the core has saved it.
async fn models_hidden(
    client: &Client,
    app: &mut App,
    provider: String,
    models: Vec<String>,
    hidden: bool,
) {
    match client
        .settings()
        .models_hidden(&provider, models.clone(), hidden)
        .await
    {
        Ok(()) => {
            if let Some(Panel::Models(list)) = &mut app.panel {
                list.models_hidden(&provider, &models, hidden);
            }
            let what = match models.as_slice() {
                [model] => model.clone(),
                _ => plural(models.len(), "model"),
            };
            let state = if hidden { "hidden" } else { "shown" };
            app.flash = Some(format!("{what} {state}"));
        }
        Err(error) => app.error(format!("cannot change the models shown: {error:#}")),
    }
}
