//! Asking providers for their models, which waits on the network: answered beside the
//! loop, so a slow provider holds back neither the other providers' answers nor a setting
//! changed meanwhile.

use super::super::{ErrorView, Server};
use crate::message::commands;
use dusk_protocol::client::{Command, Request, Response};
use std::sync::Arc;
use tokio::sync::oneshot;

/// Whether the request only asks providers for their models. Switching the model stays
/// in the loop: two switches must land in the order they were made.
pub(in crate::client::serve) fn asks_providers(request: &Request) -> bool {
    matches!(
        request,
        Request::Command(Command::Model { name: None, .. } | Command::Provider { name: Some(_) })
    )
}

impl Server {
    pub(in crate::client::serve) fn ask_providers(
        &self,
        request: Request,
        view: ErrorView,
        reply: oneshot::Sender<Response>,
    ) {
        let Request::Command(command) = request else {
            let _ = reply.send(Response::Error("not a question for the providers".into()));
            return;
        };
        let runtime = Arc::clone(&self.runtime);
        tokio::spawn(async move {
            let response = match commands::answer(command, &runtime).await {
                Ok(answer) => Response::Answer(Box::new(answer)),
                Err(error) => Response::Error(view.text(&error)),
            };
            let _ = reply.send(response);
        });
    }
}
