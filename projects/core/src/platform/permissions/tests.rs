use std::sync::Mutex;

use anyhow::Result;
use dusk_protocol::system::{PermissionKind as Kind, PermissionStatus as Status};

use super::{Needs, Probe, Probed, ask, open_settings, report};

/// A system that says what the test tells it to and remembers what was asked of it.
#[derive(Default)]
struct Fake {
    says: Vec<(Kind, Probed)>,
    did: Mutex<Vec<String>>,
}

impl Fake {
    fn with(mut self, kind: Kind, status: Status, prompts: bool, settings: bool) -> Self {
        self.says.push((
            kind,
            Probed {
                status,
                prompts,
                settings,
                detail: None,
            },
        ));
        self
    }

    fn did(&self) -> Vec<String> {
        self.did.lock().unwrap().clone()
    }
}

impl Probe for Fake {
    fn read(&self, kind: Kind) -> Probed {
        self.says
            .iter()
            .find(|(said, _)| *said == kind)
            .map(|(_, probed)| probed.clone())
            .unwrap_or_else(|| Probed::of(Status::Unknown))
    }

    fn prompt(&self, kind: Kind) -> Result<()> {
        self.did.lock().unwrap().push(format!("prompt {kind:?}"));
        Ok(())
    }

    fn open_settings(&self, kind: Kind) -> Result<()> {
        self.did.lock().unwrap().push(format!("settings {kind:?}"));
        Ok(())
    }

    fn restart_may_be_needed(&self, kind: Kind) -> bool {
        kind == Kind::ScreenRecording
    }
}

fn everything() -> Needs {
    Needs {
        screen: true,
        microphone: true,
        notifications: true,
        folders: Vec::new(),
    }
}

#[test]
fn the_report_lists_every_kind_once_in_order() {
    let report = report(&Fake::default(), &everything());
    let kinds: Vec<Kind> = report.permissions.iter().map(|row| row.kind).collect();
    assert_eq!(kinds, Kind::ALL);
    for row in &report.permissions {
        assert_eq!(row.needed_for, row.kind.needed_for());
    }
}

#[test]
fn a_needed_permission_reads_as_the_system_says() {
    let fake = Fake::default()
        .with(Kind::ScreenRecording, Status::NotDetermined, true, true)
        .with(Kind::Accessibility, Status::Denied, false, true)
        .with(Kind::Microphone, Status::Granted, false, true)
        .with(Kind::Notifications, Status::Unknown, false, false);
    let report = report(&fake, &everything());
    let row = |kind| report.of(kind).unwrap();
    assert_eq!(row(Kind::ScreenRecording).status, Status::NotDetermined);
    assert!(row(Kind::ScreenRecording).can_request);
    assert!(row(Kind::ScreenRecording).restart_may_be_needed);
    assert_eq!(row(Kind::Accessibility).status, Status::Denied);
    assert!(row(Kind::Accessibility).can_request);
    assert!(!row(Kind::Accessibility).restart_may_be_needed);
    // Granted: nothing left to ask for.
    assert_eq!(row(Kind::Microphone).status, Status::Granted);
    assert!(!row(Kind::Microphone).can_request);
    // Unknown with neither a prompt nor settings: a row with no button.
    assert_eq!(row(Kind::Notifications).status, Status::Unknown);
    assert!(!row(Kind::Notifications).can_request);
    assert_eq!(report.waiting(), 2);
}

#[test]
fn what_nothing_uses_is_not_needed_unless_already_granted() {
    let fake = Fake::default()
        .with(Kind::ScreenRecording, Status::Denied, false, true)
        .with(Kind::Accessibility, Status::Granted, false, true)
        .with(Kind::Microphone, Status::NotDetermined, true, true);
    let report = report(&fake, &Needs::default());
    let row = |kind| report.of(kind).unwrap();
    assert_eq!(row(Kind::ScreenRecording).status, Status::NotNeeded);
    // It can still be granted ahead of need.
    assert!(row(Kind::ScreenRecording).can_request);
    assert_eq!(row(Kind::Accessibility).status, Status::Granted);
    assert_eq!(row(Kind::Microphone).status, Status::NotNeeded);
    assert_eq!(row(Kind::Notifications).status, Status::NotNeeded);
    assert_eq!(row(Kind::Files).status, Status::NotNeeded);
    assert_eq!(report.waiting(), 0);
}

#[test]
fn folders_that_can_be_listed_are_granted_and_a_missing_one_is_passed_over() {
    let here = std::env::temp_dir();
    let needs = Needs {
        folders: vec![here.clone(), here.join("duskcode-no-such-folder")],
        ..Needs::default()
    };
    let report = report(&Fake::default(), &needs);
    assert_eq!(report.of(Kind::Files).unwrap().status, Status::Granted);
}

#[cfg(unix)]
#[test]
fn a_folder_the_system_keeps_closed_is_denied_and_named() {
    use std::os::unix::fs::PermissionsExt;
    let closed = std::env::temp_dir().join(format!("duskcode-closed-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&closed).unwrap();
    std::fs::set_permissions(&closed, std::fs::Permissions::from_mode(0o000)).unwrap();
    let needs = Needs {
        folders: vec![closed.clone()],
        ..Needs::default()
    };
    let report = report(&Fake::default(), &needs);
    std::fs::set_permissions(&closed, std::fs::Permissions::from_mode(0o700)).unwrap();
    std::fs::remove_dir(&closed).unwrap();
    // Root reads any folder, so the check says nothing there.
    if report.of(Kind::Files).unwrap().status == Status::Granted {
        return;
    }
    let row = report.of(Kind::Files).unwrap();
    assert_eq!(row.status, Status::Denied);
    assert!(row.detail.as_deref().unwrap().contains("duskcode-closed-"));
}

#[test]
fn asking_prompts_where_the_system_does_and_opens_its_settings_where_it_does_not() {
    let fake = Fake::default()
        .with(Kind::Microphone, Status::NotDetermined, true, true)
        .with(Kind::Accessibility, Status::Denied, false, true)
        .with(Kind::Notifications, Status::Unknown, false, false);
    ask(&fake, Kind::Microphone).unwrap();
    ask(&fake, Kind::Accessibility).unwrap();
    assert!(ask(&fake, Kind::Notifications).is_err());
    assert!(open_settings(&fake, Kind::Notifications).is_err());
    open_settings(&fake, Kind::Microphone).unwrap();
    assert_eq!(
        fake.did(),
        [
            "prompt Microphone",
            "settings Accessibility",
            "settings Microphone"
        ]
    );
}
