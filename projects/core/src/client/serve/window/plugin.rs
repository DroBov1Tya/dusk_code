//! Requests about the parts and buttons plugins add to the window. A part belongs to the clients
//! that opened it: its views and frames go to them alone, as a terminal's bytes do.

use super::super::Server;
use anyhow::{Context, Result, ensure};
use dusk_protocol::{
    client::{Event, PluginRequest, Response},
    plugin::StoreRequest,
};
use std::sync::Arc;
use tokio::sync::{mpsc, oneshot};

impl Server {
    /// Answers at once: starting an interface spawns its process and returns, and its
    /// view comes later as an event.
    pub(in crate::client::serve) async fn plugin(
        &self,
        request: PluginRequest,
    ) -> Result<Response> {
        let host = self.runtime.plugin_ui();
        match request {
            PluginRequest::Redetect { plugin, part } => {
                ensure!(
                    crate::plugins::ui::PhoneDependency::for_panel(&plugin, &part).is_some(),
                    "this is not a phone dependency panel"
                );
                let previous = host.generation(&plugin);
                self.runtime.scan_plugins().await?;
                host.redetect(self.caller, self.plugin_queue()?, &plugin, &part, previous)?;
            }
            PluginRequest::Open { plugin, part } => {
                host.open(self.caller, self.plugin_queue()?, &plugin, &part)?;
            }
            PluginRequest::Close { plugin, part } => host.close(self.caller, &plugin, &part),
            PluginRequest::Event {
                plugin,
                part,
                widget,
                event,
            } => host.event(self.caller, &plugin, &part, &widget, event)?,
            PluginRequest::Press { .. } => {
                anyhow::bail!("this request is answered by the loop")
            }
        }
        Ok(Response::Done)
    }

    fn plugin_queue(&self) -> Result<mpsc::UnboundedSender<Event>> {
        self.subscribers
            .lock()
            .iter()
            .find(|subscriber| subscriber.client == self.caller)
            .map(|subscriber| subscriber.queue.clone())
            .context("the client is gone")
    }
}

impl Server {
    /// Answers beside the loop: a button's program may run for minutes, and the client
    /// shows the button as running until the answer comes.
    pub(in crate::client::serve) fn press(
        &self,
        plugin: String,
        button: String,
        context: dusk_protocol::plugin::PressContext,
        view: super::super::ErrorView,
        reply: oneshot::Sender<Response>,
    ) {
        let buttons = self.runtime.plugin_buttons();
        tokio::spawn(async move {
            let response = match buttons.press(&plugin, &button, context).await {
                Ok(pressed) => Response::Pressed(pressed),
                Err(error) => Response::Error(view.text(&error)),
            };
            let _ = reply.send(response);
        });
    }
}

impl Server {
    /// Answers beside the loop, since it reads a page on the network; nothing is read while
    /// the user has previews off.
    pub(in crate::client::serve) fn link_preview(
        &self,
        url: String,
        reply: oneshot::Sender<Response>,
    ) {
        let on = self.runtime.config().current().appearance().link_previews;
        tokio::spawn(async move {
            let preview = match on {
                true => crate::net::preview::link_preview(&url).await,
                false => None,
            };
            let _ = reply.send(Response::LinkPreview(preview));
        });
    }

    /// Answers beside the loop: the store is on the network, and an install may take a
    /// while; the plugins list in the status shows the result.
    pub(in crate::client::serve) fn store(
        &self,
        request: StoreRequest,
        view: super::super::ErrorView,
        reply: oneshot::Sender<Response>,
    ) {
        let runtime = Arc::clone(&self.runtime);
        tokio::spawn(async move {
            let response = match runtime.store(request).await {
                Ok(response) => response,
                Err(error) => Response::Error(view.text(&error)),
            };
            let _ = reply.send(response);
        });
    }
}
