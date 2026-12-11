//! The plugins shelf: the installed plugins as cards, with what each brings and whether it
//! waits for settings; and the Workshop, which every shelf with a Discover shows.

mod confirm;
pub mod workshop;

pub use confirm::{Confirm, render as confirm};
pub use workshop::{Scope, Workshop};

use crate::ui::Reported;
use dusk_protocol::plugin::Client;
use gpui_kit::{
    component::{ActiveTheme, switch::Switch},
    *,
};

use super::{card, grid, matches};
use crate::workspace::Workspace;

pub fn installed(ws: &Workspace, query: &str, cx: &mut Context<Workspace>) -> Div {
    let warning = cx.theme().warning;
    let plugins: Vec<_> = ws
        .status
        .plugins
        .iter()
        .filter(|plugin| plugin.supports(Client::Gui))
        .filter(|plugin| matches(query, &[&plugin.name, &plugin.description]))
        .cloned()
        .collect();
    if plugins.is_empty() {
        return div().child(if query.is_empty() {
            workshop::nothing_installed(Scope::Plugins, cx)
        } else {
            crate::ui::empty(
                gpui_kit::component::IconName::Network,
                "No installed plugin matches that word.",
                Some(super::clear_search("plugins-empty-clear", cx)),
                cx,
            )
        });
    }
    let mut cards = grid(cx);
    for plugin in plugins {
        let name = plugin.name.clone();
        let open = plugin.name.clone();
        let state = (!plugin.missing_settings.is_empty()).then(|| {
            (
                format!("Needs {}", plugin.missing_settings.join(", ")),
                warning,
            )
        });
        cards = cards.child(
            card::render(
                card::Card {
                    id: SharedString::from(format!("plugin-card-{name}")),
                    name: plugin.name.clone(),
                    kind: format!("Plugin {} · {}", plugin.version, plugin.parts.join(", ")),
                    description: plugin.description.clone(),
                    state,
                    icon: None,
                },
                Switch::new(SharedString::from(format!("plugin-{name}")))
                    .checked(plugin.enabled)
                    .on_click(cx.listener(move |ws, on: &bool, _, cx| {
                        crate::ui::reported::report("customize.switch_plugin", cx);
                        ws.plugin_enabled(&name, *on, cx)
                    })),
                cx,
            )
            .on_press(
                "customize.open_plugin",
                cx.listener(move |ws, _, window, cx| ws.open_plugin(&open, window, cx)),
            ),
        );
    }
    cards
}

impl Workspace {
    /// Sends the user's choice of `plugin` for `host` of the forge contract.
    pub fn use_for_host(&mut self, plugin: &str, host: &str, cx: &mut Context<Self>) {
        let (plugin, host) = (plugin.to_owned(), host.to_owned());
        self.core.call(
            cx,
            move |client| async move {
                client
                    .settings()
                    .contract_plugin("forge", &host, &plugin)
                    .await
            },
            |ws, result, cx| {
                if let Err(error) = result {
                    ws.fail(error, cx);
                }
            },
        );
    }

    pub(crate) fn plugin_enabled(&mut self, name: &str, on: bool, cx: &mut Context<Self>) {
        let name = name.to_owned();
        self.core.call(
            cx,
            move |client| async move { client.settings().plugin_enabled(&name, on).await },
            |ws, result, cx| {
                if let Err(error) = result {
                    ws.fail(error, cx);
                }
            },
        );
    }
}
