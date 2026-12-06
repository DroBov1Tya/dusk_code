//! The Compact page in the system WebView. HTTP and WebSocket use the same
//! authenticated loopback service as a browser. Only this window also has IPC.
mod files;
mod menu;

use crate::interface::{Interface, Preference};
use std::sync::Arc;
use std::time::Duration;

#[cfg(target_os = "linux")]
use anyhow::Context;
use anyhow::Result;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use dusk_core::client::{Client, Hub};
use dusk_protocol::client::{
    CatalogRequest, Event as CoreEvent, GitRequest, ProjectRequest, Request, Response,
};
use serde::Deserialize;
use serde_json::{Value, json};
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    platform::run_return::EventLoopExtRunReturn,
    window::WindowBuilder,
};
use tokio::{runtime::Runtime, sync::mpsc};
use wry::{NewWindowResponse, WebViewBuilder};

#[derive(Deserialize)]
struct Message {
    key: String,
    // Each document has its own namespace for in-flight promises, including after reload.
    document: String,
    id: u64,
    command: Command,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum Command {
    Request(Value),
    FileAction(files::FileAction),
    SetInterface(Interface),
    PickFolder,
    OpenExternal(String),
    SetShortcuts(std::collections::BTreeMap<String, String>),
    DragWindow,
    Attention,
    Focus,
}

enum WindowMessage {
    Command(Message),
    Menu(String),
    Reply(Value),
    #[cfg(target_os = "macos")]
    TurnFinished(Box<dusk_protocol::thread::ThreadEvent>),
    Terminal(CoreEvent),
}

/// Keep the same owner and ordered terminal events as the GPUI client. All writes still
/// go through the core, including its project-root and stale-file checks.
fn permitted(request: &Request) -> bool {
    matches!(
        request,
        Request::Terminal(_)
            | Request::UsageReport { .. }
            | Request::Project(
                ProjectRequest::WriteFile { .. }
                    | ProjectRequest::GitHistory { .. }
                    | ProjectRequest::CommitPatch { .. }
                    | ProjectRequest::Repository {
                        request: GitRequest::Stash
                            | GitRequest::PopStash
                            | GitRequest::AddRemote { .. }
                            | GitRequest::RemoveRemote { .. }
                            | GitRequest::DeleteMergedBranch { .. },
                        ..
                    }
            )
            | Request::Catalog(CatalogRequest::SaveMcpServer { .. })
    )
}

fn open_link(url: &str) -> Result<()> {
    let uri = url.parse::<wry::http::Uri>()?;
    anyhow::ensure!(
        matches!(uri.scheme_str(), Some("http" | "https")) && uri.authority().is_some(),
        "Only web links can open in the system browser."
    );
    open::that_detached(url)?;
    Ok(())
}

pub fn run(
    runtime: &Runtime,
    hub: Arc<Hub>,
    mut owner: Client,
    interface: Preference,
) -> Result<()> {
    let server = runtime.block_on(dusk_server::start_desktop(hub))?;
    let events = std::mem::replace(&mut owner.events, mpsc::unbounded_channel().1);
    let owner = Arc::new(owner);
    let result = window(runtime, &server, &owner, events, interface);
    runtime.block_on(async {
        server.stop().await;
        let _ = tokio::time::timeout(Duration::from_secs(10), owner.shutdown()).await;
    });
    result
}

fn window(
    runtime: &Runtime,
    server: &dusk_server::WebServer,
    owner: &Arc<Client>,
    mut events: mpsc::UnboundedReceiver<CoreEvent>,
    mut interface: Preference,
) -> Result<()> {
    let mut event_loop = EventLoopBuilder::<WindowMessage>::with_user_event().build();
    let window = WindowBuilder::new()
        .with_title("Duskcode")
        .with_inner_size(LogicalSize::new(1320, 860));
    #[cfg(target_os = "macos")]
    let window = {
        use tao::platform::macos::WindowBuilderExtMacOS;
        window
            .with_title_hidden(true)
            .with_titlebar_transparent(true)
            .with_fullsize_content_view(true)
    };
    #[cfg(target_os = "linux")]
    let window = {
        let pixels =
            image::load_from_memory(include_bytes!("../../assets/window-icon.png"))?.into_rgba8();
        let (width, height) = pixels.dimensions();
        let icon = tao::window::Icon::from_rgba(pixels.into_raw(), width, height)?;
        window.with_window_icon(Some(icon))
    };
    let window = window.build(&event_loop)?;
    crate::platform::icon::set_dock_icon();
    let menus = menu::Menus::install(&window, event_loop.create_proxy())?;

    let origin = format!("http://{}", server.addr());
    let root = format!("{origin}/");
    let delivery_origin = serde_json::to_string(&origin)?;
    // WebKitGTK reports the parent URL for iframe IPC. Give only our top-level
    // document a second, process-local capability, separate from the HTTP login token.
    let mut secret = [0u8; 32];
    getrandom::fill(&mut secret)
        .map_err(|e| anyhow::anyhow!("cannot initialize window IPC: {e}"))?;
    let key = URL_SAFE_NO_PAD.encode(secret);
    let startup = format!(
        "({})({},{},{});",
        include_str!("bridge.js"),
        json!(origin),
        json!(key),
        json!(if cfg!(target_os = "macos") {
            "darwin"
        } else {
            "linux"
        }),
    );
    let ipc = event_loop.create_proxy();
    let builder = WebViewBuilder::new()
        .with_incognito(true)
        .with_initialization_script(startup)
        .with_url(server.sign_in_url())
        .with_ipc_handler(move |message| {
            if message.uri().scheme_str() != Some("http")
                || message.uri().authority().map(|a| a.as_str()) != origin.strip_prefix("http://")
                || message.uri().path() != "/"
                || message.body().len() > 8 * 1024 * 1024
            {
                return;
            }
            if let Ok(call) = serde_json::from_str::<Message>(message.body())
                && call.key == key
            {
                let _ = ipc.send_event(WindowMessage::Command(call));
            }
        })
        .with_navigation_handler(move |url| {
            if url.starts_with(&root) || matches!(url.as_str(), "about:blank" | "about:srcdoc") {
                return true;
            }
            // The sandboxed development preview uses the opposite loopback name,
            // so the window's host-only 127.0.0.1 session cookie never goes to it.
            url.parse::<wry::http::Uri>().is_ok_and(|uri| {
                matches!(uri.scheme_str(), Some("http" | "https"))
                    && uri.host() == Some("localhost")
            })
        })
        .with_new_window_req_handler(|url, _| {
            let _ = open_link(&url);
            NewWindowResponse::Deny
        });

    #[cfg(not(target_os = "linux"))]
    let webview = builder.build(&window)?;
    #[cfg(target_os = "linux")]
    let webview = {
        use tao::platform::unix::WindowExtUnix;
        use wry::WebViewBuilderExtUnix;
        builder.build_gtk(
            window
                .default_vbox()
                .context("GTK window has no web content area")?,
        )?
    };

    let file_proxy = event_loop.create_proxy();
    let event_proxy = event_loop.create_proxy();
    let forwarding = runtime.spawn(async move {
        while let Some(event) = events.recv().await {
            #[cfg(target_os = "macos")]
            if let CoreEvent::Thread { event, .. } = event {
                if matches!(*event, dusk_protocol::thread::ThreadEvent::TurnFinished(_))
                    && event_proxy
                        .send_event(WindowMessage::TurnFinished(event))
                        .is_err()
                {
                    break;
                }
                continue;
            }
            if matches!(
                event,
                CoreEvent::Terminal { .. }
                    | CoreEvent::TerminalClosed { .. }
                    | CoreEvent::TerminalOpened { .. }
            ) && event_proxy
                .send_event(WindowMessage::Terminal(event))
                .is_err()
            {
                break;
            }
        }
    });
    // Preserve request order, in particular successive terminal keystrokes and resizes.
    let (requests, mut inbox) = mpsc::unbounded_channel::<(String, u64, Value)>();
    let reply_proxy = event_loop.create_proxy();
    let client = Arc::clone(owner);
    let servicing = runtime.spawn(async move {
        while let Some((document, id, request)) = inbox.recv().await {
            let response = match serde_json::from_value(request) {
                Ok(request) if permitted(&request) => client.request(request).await,
                Ok(_) => {
                    Response::Error("This operation is unavailable through window IPC.".to_owned())
                }
                Err(error) => Response::Error(format!("Invalid desktop request: {error}")),
            };
            let message = json!({ "document": document, "id": id, "result": response });
            if reply_proxy
                .send_event(WindowMessage::Reply(message))
                .is_err()
            {
                break;
            }
        }
    });

    #[cfg(target_os = "macos")]
    let mut badge = crate::platform::badge::Badge::default();
    event_loop.run_return(|event, _, flow| {
        *flow = ControlFlow::Wait;
        let delivery = match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                *flow = ControlFlow::Exit;
                return;
            }
            #[cfg(target_os = "macos")]
            Event::WindowEvent { event: WindowEvent::Focused(true), .. } => {
                badge.focused();
                return;
            }
            #[cfg(target_os = "macos")]
            Event::UserEvent(WindowMessage::TurnFinished(turn)) => {
                badge.hear(&turn);
                return;
            }
            Event::UserEvent(WindowMessage::Terminal(event)) => json!({ "event": event }),
            Event::UserEvent(WindowMessage::Reply(reply)) => reply,
            Event::UserEvent(WindowMessage::Menu(id)) => match id.as_str() {
                "quit" | "quit_window" => {
                    *flow = ControlFlow::Exit;
                    return;
                }
                "reload" => {
                    let _ = webview.reload();
                    return;
                }
                "minimize" => {
                    window.set_minimized(true);
                    return;
                }
                "fullscreen" => {
                    let fullscreen = window
                        .fullscreen()
                        .is_none()
                        .then(|| tao::window::Fullscreen::Borderless(window.current_monitor()));
                    window.set_fullscreen(fullscreen);
                    return;
                }
                "folder" => {
                    let Some(path) = rfd::FileDialog::new().set_parent(&window).pick_folder()
                    else {
                        return;
                    };
                    json!({ "menu": "folder", "value": path })
                }
                "switcher" => json!({ "menu": "find" }),
                "files" | "git" | "terminal" | "tasks" | "health" => {
                    json!({ "menu": "workbench", "value": id })
                }
                "help" => json!({ "menu": "workbench", "value": "health" }),
                _ => json!({ "menu": id }),
            },
            Event::UserEvent(WindowMessage::Command(call)) => {
                let result = match call.command {
                    Command::Request(request) => {
                        let _ = requests.send((call.document, call.id, request));
                        return;
                    }
                    Command::FileAction(action) => {
                        let owner = Arc::clone(owner);
                        let proxy = file_proxy.clone();
                        runtime.spawn(async move {
                            let result = match action.run(&owner).await {
                                Ok(()) => Value::Null,
                                Err(error) => json!({ "Error": error.to_string() }),
                            };
                            let _ = proxy.send_event(WindowMessage::Reply(json!({
                                "document": call.document, "id": call.id, "result": result
                            })));
                        });
                        return;
                    }
                    Command::SetShortcuts(keys) => match menus.shortcuts(keys) {
                        Ok(()) => Value::Null,
                        Err(error) => json!({ "Error": error.to_string() }),
                    },
                    Command::OpenExternal(url) => match open_link(&url) {
                        Ok(()) => Value::Null,
                        Err(error) => json!({ "Error": error.to_string() }),
                    },
                    Command::SetInterface(choice) => match interface.switch(Interface::Compact, choice) {
                        Ok(true) => { *flow = ControlFlow::Exit; return; }
                        Ok(false) => json!(choice),
                        Err(error) => json!({ "Error": error.to_string() }),
                    },
                    Command::PickFolder => {
                        json!(rfd::FileDialog::new().set_parent(&window).pick_folder())
                    }
                    Command::DragWindow => {
                        let _ = window.drag_window();
                        Value::Null
                    }
                    Command::Attention => {
                        #[cfg(not(target_os = "macos"))]
                        window.request_user_attention(Some(tao::window::UserAttentionType::Informational));
                        Value::Null
                    }
                    Command::Focus => {
                        window.set_focus();
                        Value::Null
                    }
                };
                json!({ "document": call.document, "id": call.id, "result": result })
            }
            _ => return,
        };
        let _ = webview.evaluate_script(&format!(
            "if(location.origin==={delivery_origin} && location.pathname==='/') window.__duskDeliver?.({delivery})"
        ));
    });
    forwarding.abort();
    servicing.abort();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use dusk_protocol::client::TerminalRequest;

    #[test]
    fn desktop_ipc_accepts_workbench_requests_and_refuses_owner_admin() {
        assert!(permitted(&Request::Terminal(TerminalRequest::Host)));
        assert!(permitted(&Request::Project(ProjectRequest::WriteFile {
            path: "file".into(),
            text: "content".into(),
            seen: None
        })));
        assert!(permitted(&Request::Catalog(
            CatalogRequest::SaveMcpServer {
                old: Some("example".into()),
                text: String::new()
            }
        )));
        assert!(permitted(&Request::UsageReport { since_ms: 0 }));
        assert!(!permitted(&Request::Shutdown));
        assert!(!permitted(&Request::Clients));
    }
}
