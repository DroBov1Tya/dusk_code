//! Permissions: what the operating system lets the app do, as a list that checks itself.
//! The core reads each permission with the system's own calls; this page asks it again
//! every moment while it is in view and when the window comes forward, so a switch
//! flipped in System Settings shows here without a click.
//! - `view`: the rows, their pills and buttons, and what a test showed;
//! - `test`: the tests that run in the app: a second of the microphone, a notice.
//!
//! The same list is the Permissions page of the settings and a page of the welcome.

mod test;
mod view;

pub use view::{checklist, page};

use std::{
    collections::HashSet,
    sync::Arc,
    time::{Duration, Instant},
};

use dusk_protocol::system::{PermissionKind, PermissionsReport, PermissionsRequest};
use gpui_kit::*;

use crate::{
    pages::{settings::SettingsPage, welcome},
    workspace::{Center, Workspace},
};

/// How often the list is read while it is in view: soon enough that a switch flipped in
/// System Settings is seen on coming back, seldom enough to cost nothing.
const POLL: Duration = Duration::from_millis(1500);

/// What a test of a permission showed.
pub enum Tested {
    /// The picture of the screen the core took, and when it came: it fades after
    /// `SCREEN_SHOWN`.
    Screen(Arc<Image>, Instant),
    /// The loudest sample of a second of the microphone, 0 to 1.
    Level(f32),
    /// A notice was posted; only the user can say whether it showed.
    Notified,
    Failed(String),
}

#[derive(Default)]
pub struct Permissions {
    pub report: Option<PermissionsReport>,
    /// The loop that reads the list is running.
    watching: bool,
    /// Asked for in this run: their rows offer the system's settings next, and a
    /// relaunch where the system reads the permission only at start.
    pub(super) asked: HashSet<PermissionKind>,
    /// The test under way.
    pub(super) testing: Option<PermissionKind>,
    pub(super) tested: Vec<(PermissionKind, Tested)>,
}

impl Permissions {
    pub(super) fn tested(&self, kind: PermissionKind) -> Option<&Tested> {
        self.tested
            .iter()
            .find_map(|(tested, result)| (*tested == kind).then_some(result))
    }

    fn set_tested(&mut self, kind: PermissionKind, result: Tested) {
        self.tested.retain(|(tested, _)| *tested != kind);
        self.tested.push((kind, result));
        self.testing = None;
    }
}

/// Whether the list is in view: as the settings page or as the welcome's page.
fn shown(ws: &Workspace) -> bool {
    (ws.center == Center::Settings && ws.settings_page == SettingsPage::Permissions)
        || (welcome::shown(ws) && ws.welcome.page == Some(welcome::Page::Permissions))
}

impl Workspace {
    /// Opens the Permissions page of the settings, from wherever a missing permission
    /// was met.
    pub fn open_permissions(&mut self, cx: &mut Context<Self>) {
        self.drop_modal();
        self.center = Center::Settings;
        self.settings_page = SettingsPage::Permissions;
        self.load_settings(cx);
        self.watch_permissions(cx);
        cx.notify();
    }

    /// Reads the list now and keeps reading it while it is in view. The pictures of the
    /// screenshot tool show the list a fake gave, so nothing is read there.
    pub fn watch_permissions(&mut self, cx: &mut Context<Self>) {
        if cfg!(feature = "screenshot") || self.permissions.watching {
            return;
        }
        self.permissions.watching = true;
        self.read_permissions(cx);
        cx.spawn(async move |ws, cx| {
            loop {
                cx.background_executor().timer(POLL).await;
                let go = ws.update(cx, |ws, cx| {
                    if shown(ws) {
                        ws.read_permissions(cx);
                        return true;
                    }
                    ws.permissions.watching = false;
                    false
                });
                if !matches!(go, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
    }

    /// The window came forward: the user may be back from System Settings.
    pub fn permissions_on_activation(&mut self, cx: &mut Context<Self>) {
        if !shown(self) {
            return;
        }
        match self.permissions.watching {
            true => self.read_permissions(cx),
            false => self.watch_permissions(cx),
        }
    }

    fn read_permissions(&mut self, cx: &mut Context<Self>) {
        self.ask_permissions(PermissionsRequest::Report, cx);
    }

    fn ask_permissions(&mut self, request: PermissionsRequest, cx: &mut Context<Self>) {
        let report = matches!(request, PermissionsRequest::Report);
        self.core.call(
            cx,
            |client| async move { client.permissions(request).await },
            move |ws, result, cx| match result {
                Ok(read) => {
                    if ws.permissions.report.as_ref() != Some(&read) {
                        ws.permissions.report = Some(read);
                        cx.notify();
                    }
                }
                // A poll that fails says so once in the log, not in a banner every moment.
                Err(error) if report => tracing::warn!("cannot read the permissions: {error:#}"),
                Err(error) => ws.fail(error, cx),
            },
        );
    }

    /// The row's main button: the system's prompt the first time, its settings after.
    pub(super) fn request_permission(&mut self, kind: PermissionKind, cx: &mut Context<Self>) {
        let again = !self.permissions.asked.insert(kind);
        let settings = self
            .permissions
            .report
            .as_ref()
            .and_then(|report| report.of(kind))
            .is_some_and(|row| row.has_settings);
        let request = match again && settings {
            true => PermissionsRequest::OpenSettings(kind),
            false => PermissionsRequest::Ask(kind),
        };
        self.ask_permissions(request, cx);
        cx.notify();
    }

    pub(super) fn test_permission(&mut self, kind: PermissionKind, cx: &mut Context<Self>) {
        if self.permissions.testing.is_some() {
            return;
        }
        self.permissions.testing = Some(kind);
        cx.notify();
        match kind {
            PermissionKind::ScreenRecording => self.core.call(
                cx,
                |client| async move { client.test_screen_recording().await },
                move |ws, result, cx| {
                    let tested = match result {
                        Ok(png) => {
                            let picture = Arc::new(Image::from_bytes(ImageFormat::Png, png));
                            let taken = Instant::now();
                            ws.forget_screen(taken, cx);
                            Tested::Screen(picture, taken)
                        }
                        Err(error) => Tested::Failed(format!("{error:#}")),
                    };
                    ws.permissions.set_tested(kind, tested);
                    cx.notify();
                },
            ),
            PermissionKind::Microphone => test::microphone(self, cx),
            PermissionKind::Notifications => {
                let tag = crate::platform::notify::TEST_TAG;
                crate::platform::notify::post("duskcode", "Notifications work.", tag, cx);
                self.permissions.set_tested(kind, Tested::Notified);
                cx.notify();
            }
            PermissionKind::Accessibility | PermissionKind::Files => {
                self.permissions.testing = None;
            }
        }
    }
}

impl Workspace {
    /// The picture taken at `taken` fades once it has been shown `SCREEN_SHOWN`, and then
    /// goes; one taken since, by a second press of the test, stays its own time.
    fn forget_screen(&mut self, taken: Instant, cx: &mut Context<Self>) {
        cx.spawn(async move |ws, cx| {
            cx.background_executor().timer(SCREEN_SHOWN).await;
            // Drawn again, it plays its fade.
            let _ = ws.update(cx, |_, cx| cx.notify());
            cx.background_executor().timer(SCREEN_FADE).await;
            let _ = ws.update(cx, |ws, cx| {
                let tested = &mut ws.permissions.tested;
                tested
                    .retain(|(_, result)| !matches!(result, Tested::Screen(_, at) if *at == taken));
                cx.notify();
            });
        })
        .detach();
    }
}

/// How long the picture a screen test took stays before it fades.
pub(super) const SCREEN_SHOWN: Duration = Duration::from_secs(5);
/// How long it takes to fade.
pub(super) const SCREEN_FADE: Duration = crate::ui::motion::REMOVE;

#[cfg(feature = "screenshot")]
impl Workspace {
    /// For pictures: the list as a system in `state` would give it. `fresh` is a first
    /// run with a screen tool on and nothing granted, `mixed` some of each with a row
    /// asked for and a failed test, `granted` everything, `linux` what Linux can tell.
    pub fn fake_permissions(&mut self, state: &str) {
        use PermissionKind as Kind;
        use dusk_protocol::system::{Permission, PermissionStatus as Status};
        let row = |kind: Kind, status: Status, detail: Option<&str>| Permission {
            kind,
            needed_for: kind.needed_for().to_owned(),
            status,
            can_request: status != Status::Granted && state != "linux",
            has_settings: state != "linux",
            can_test: kind == Kind::ScreenRecording,
            restart_may_be_needed: kind == Kind::ScreenRecording && status != Status::Granted,
            detail: detail.map(str::to_owned),
        };
        let permissions = match state {
            "granted" => Kind::ALL
                .map(|kind| row(kind, Status::Granted, None))
                .to_vec(),
            "mixed" => vec![
                row(Kind::ScreenRecording, Status::Denied, None),
                row(Kind::Accessibility, Status::Granted, None),
                row(Kind::Microphone, Status::NotDetermined, None),
                row(Kind::Notifications, Status::Granted, None),
                row(
                    Kind::Files,
                    Status::Denied,
                    Some("/Users/you/Documents/site cannot be read."),
                ),
            ],
            "linux" => vec![
                row(
                    Kind::ScreenRecording,
                    Status::Unknown,
                    Some("grim takes the picture; the compositor decides."),
                ),
                row(
                    Kind::Accessibility,
                    Status::Denied,
                    Some("Install ydotool and start ydotoold."),
                ),
                row(Kind::Microphone, Status::Unknown, None),
                row(Kind::Notifications, Status::Unknown, None),
                row(Kind::Files, Status::Granted, None),
            ],
            _ => vec![
                row(Kind::ScreenRecording, Status::NotDetermined, None),
                row(Kind::Accessibility, Status::NotDetermined, None),
                row(Kind::Microphone, Status::NotNeeded, None),
                row(Kind::Notifications, Status::NotDetermined, None),
                row(Kind::Files, Status::NotNeeded, None),
            ],
        };
        self.permissions.report = Some(PermissionsReport { permissions });
        self.permissions.asked.clear();
        self.permissions.tested.clear();
        if state == "mixed" {
            self.permissions.asked.insert(Kind::ScreenRecording);
            self.permissions
                .tested
                .push((Kind::Microphone, Tested::Level(0.42)));
            self.permissions.tested.push((
                Kind::ScreenRecording,
                Tested::Failed(format!(
                    "{}: allow duskcode under System Settings > Privacy & Security > Screen Recording, then start it again",
                    Kind::ScreenRecording.missing()
                )),
            ));
        }
    }
}
