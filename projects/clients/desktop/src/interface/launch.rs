//! What the app shows at start and after: its own window, or a plugin's interface in its
//! place. With a plugin's the app opens no window: it keeps the core, answers the
//! interface's host lines, and opens the native window when the interface asks for it,
//! cannot start or ends badly. Started again while it has no window (a click on its icon),
//! it opens the native window on the list of interfaces, so an interface that shows
//! nothing usable can always be left.

use std::path::PathBuf;

use anyhow::{Context as _, Result};
use dusk_protocol::client::{Event, Status};
use gpui_kit::*;
use tokio::{
    sync::{mpsc, oneshot, watch},
    task::JoinHandle,
};

use super::{
    Choice, Preference,
    carry::{self, Left},
};
use crate::{core::Core, platform, workspace::Workspace};

/// What the native window does once it is there.
pub enum Then {
    Nothing,
    /// Says one line that stays until it is put away.
    Notice(String),
    /// Opens the list of interfaces.
    Pick,
}

/// What the native window is opened with, kept until it opens, and the window after.
pub struct Launcher {
    core: Core,
    home: PathBuf,
    status: watch::Receiver<Status>,
    /// The owner's events; gone once the window took them.
    events: Option<Events>,
    window: Option<(AnyWindowHandle, Entity<Workspace>)>,
    /// The Dock icon is hidden: an interface stands in the window's place.
    hidden: bool,
}

impl Global for Launcher {}

enum Events {
    Held(mpsc::UnboundedReceiver<Event>),
    Drained(Drain),
}

/// The owner's events read and dropped while no window shows them, so they do not pile
/// up for as long as an interface runs. The window reads the core's state when it opens.
struct Drain {
    stop: oneshot::Sender<()>,
    task: JoinHandle<mpsc::UnboundedReceiver<Event>>,
}

impl Drain {
    fn start(core: &Core, mut events: mpsc::UnboundedReceiver<Event>) -> Self {
        let (stop, mut stopped) = oneshot::channel();
        let task = core.spawn(async move {
            loop {
                tokio::select! {
                    _ = &mut stopped => break,
                    event = events.recv() => if event.is_none() { break },
                }
            }
            events
        });
        Self { stop, task }
    }

    async fn finish(self) -> Option<mpsc::UnboundedReceiver<Event>> {
        let _ = self.stop.send(());
        self.task.await.ok()
    }
}

/// Shows what this launch is for.
pub fn start(
    choice: Choice,
    core: Core,
    home: PathBuf,
    events: mpsc::UnboundedReceiver<Event>,
    status: watch::Receiver<Status>,
    cx: &mut App,
) {
    cx.set_global(Launcher {
        core,
        home,
        status,
        events: Some(Events::Held(events)),
        window: None,
        hidden: false,
    });
    match choice {
        Choice::Native => show_native(Then::Nothing, cx),
        Choice::Plugin(name) => in_place(name, cx),
    }
}

/// Runs the plugin's interface in place of the window, and what it asks for next.
fn in_place(name: String, cx: &mut App) {
    let launcher = cx.global_mut::<Launcher>();
    if let Some(Events::Held(events)) = launcher.events.take() {
        launcher.events = Some(Events::Drained(Drain::start(&launcher.core, events)));
    }
    launcher.hidden = true;
    let core = launcher.core.clone();
    platform::dock::show(false);
    cx.spawn(async move |cx| {
        let mut name = name;
        loop {
            let title = cx.update(|cx| title(&name, cx));
            let work = carry::run(core.hub(), core.client(), name.clone());
            let left = core.spawn(work).await.unwrap_or_else(|error| {
                Left::Failed(format!("carrying the interface failed: {error}"))
            });
            match left {
                // Its window was the app's: closed, the app quits, unless the native
                // window was opened beside it meanwhile.
                Left::Closed => {
                    cx.update(|cx| {
                        let launcher = cx.global::<Launcher>();
                        if launcher.window.is_none() && launcher.events.is_some() {
                            cx.quit();
                        }
                    });
                    return;
                }
                Left::Use(choice) => {
                    cx.update(|cx| save(choice.clone(), cx));
                    match choice {
                        Choice::Plugin(next) => name = next,
                        Choice::Native => {
                            cx.update(|cx| show_native(Then::Nothing, cx));
                            return;
                        }
                    }
                }
                Left::Failed(reason) => {
                    // The saved choice stays, so the next launch tries it again.
                    let notice = could_not_start(&title, &reason);
                    tracing::warn!("{notice}");
                    cx.update(|cx| show_native(Then::Notice(notice), cx));
                    return;
                }
            }
        }
    })
    .detach();
}

/// The line the native window shows in place of an interface that is not there.
pub fn could_not_start(title: &str, reason: &str) -> String {
    format!("{title} could not start: {reason}; showing the native window")
}

/// The interface's title as the plugins list has it, or the plugin's name.
fn title(plugin: &str, cx: &App) -> String {
    let status = cx.global::<Launcher>().status.borrow();
    status
        .plugins
        .iter()
        .find(|each| each.name == plugin)
        .and_then(|each| each.interface.clone())
        .unwrap_or_else(|| plugin.to_owned())
}

fn save(choice: Choice, cx: &mut App) {
    if let Err(error) = cx.global_mut::<Preference>().save(choice) {
        tracing::warn!("the chosen interface was not saved: {error:#}");
    }
}

/// Opens the native window, or brings it forward when it is open, and then does `then`
/// in it.
pub fn show_native(then: Then, cx: &mut App) {
    let launcher = cx.global_mut::<Launcher>();
    if let Some((window, workspace)) = launcher.window.clone() {
        let _ = window.update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| ws.after_opening(then, window, cx));
        });
        cx.activate(true);
        return;
    }
    match launcher.events.take() {
        // It is opening already.
        None => {}
        Some(Events::Held(events)) => open_window(events, then, cx),
        Some(Events::Drained(drain)) => cx
            .spawn(async move |cx| match drain.finish().await {
                Some(events) => cx.update(|cx| open_window(events, then, cx)),
                None => {
                    tracing::error!("the core's events were lost; the window cannot open");
                    cx.update(|cx| cx.quit());
                }
            })
            .detach(),
    }
}

fn open_window(events: mpsc::UnboundedReceiver<Event>, then: Then, cx: &mut App) {
    let launcher = cx.global::<Launcher>();
    let (core, home, status) = (
        launcher.core.clone(),
        launcher.home.clone(),
        launcher.status.clone(),
    );
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::centered(size(px(1440.), px(900.)), cx)),
        titlebar: Some(TitlebarOptions {
            title: Some("duskcode".into()),
            ..Default::default()
        }),
        app_id: Some(platform::icon::APP_ID.to_owned()),
        icon: platform::icon::window_icon(),
        ..Default::default()
    };
    let opened = gpui_kit::open_window(options, cx, |window, cx| {
        cx.new(|cx| Workspace::new(core, home, events, status, window, cx))
    });
    let (window, workspace) = match opened {
        Ok(opened) => opened,
        Err(error) => {
            tracing::error!("cannot open the window: {error:#}");
            cx.quit();
            return;
        }
    };
    let launcher = cx.global_mut::<Launcher>();
    launcher.window = Some((window, workspace.clone()));
    if std::mem::take(&mut launcher.hidden) {
        platform::dock::show(true);
        cx.activate(true);
    }
    let _ = window.update(cx, |_, window, cx| {
        workspace.update(cx, |ws, cx| ws.after_opening(then, window, cx));
    });
    #[cfg(feature = "screenshot")]
    crate::dev::screenshot::run((window, workspace), cx);
}

/// The app was started again while it runs: with no window of its own, it opens the
/// native one on the list of interfaces.
pub fn reopened(cx: &mut App) {
    if !cx.has_global::<Launcher>() {
        return;
    }
    let then = match cx.global::<Launcher>().window {
        Some(_) => Then::Nothing,
        None => Then::Pick,
    };
    show_native(then, cx);
}

/// Quits and starts the app again once this process is gone, so it opens with the saved
/// interface. The core and its database are let go first: the new process waits for this
/// one to end.
pub fn relaunch(cx: &mut App) -> Result<()> {
    use std::{
        os::unix::process::CommandExt,
        process::{Command, Stdio},
    };
    let mut helper = Command::new("/bin/sh");
    helper
        .args([
            "-c",
            r#"while kill -0 "$1" 2>/dev/null; do sleep 0.1; done; shift; exec "$@""#,
            "dusk-reopen",
        ])
        .arg(std::process::id().to_string());
    // An AppImage starts again from its file: the copy mounted while it runs goes with it.
    match dusk_core::app::running_bundle() {
        Some(bundle) if cfg!(target_os = "macos") => helper.arg("/usr/bin/open").arg(bundle),
        Some(image) => helper.arg(image),
        None => helper.arg(std::env::current_exe()?),
    };
    helper
        .process_group(0)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .context("could not schedule the restart")?;
    cx.quit();
    Ok(())
}

impl Workspace {
    fn after_opening(&mut self, then: Then, window: &mut Window, cx: &mut Context<Self>) {
        match then {
            Then::Nothing => {}
            Then::Notice(notice) => {
                self.notice = Some(notice);
                cx.notify();
            }
            Then::Pick => self.open_interface_picker(window, cx),
        }
    }
}
