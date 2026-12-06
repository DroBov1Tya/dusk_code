//! macOS: each permission read with the call the system has for it, asked for with its
//! own prompt, and its pane of System Settings opened by address.
//!
//! Screen Recording and Accessibility answer only yes or no, so "never asked" and
//! "refused" are told apart by whether this run has asked. The microphone and the
//! notification center say which it is.

use std::{
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

use anyhow::{Context, Result, ensure};
use block2::RcBlock;
use dusk_protocol::system::{PermissionKind, PermissionStatus};
use objc2::{
    msg_send,
    rc::Retained,
    runtime::{AnyClass, AnyObject, Bool},
};
use objc2_foundation::{NSBundle, NSError, NSString};
use objc2_user_notifications::{
    UNAuthorizationOptions, UNAuthorizationStatus, UNNotificationSettings, UNUserNotificationCenter,
};

use super::{Probe, Probed};
use crate::tools::screen_access;

// AVCaptureDevice is found by name at run time; the framework has to be loaded for that.
#[link(name = "AVFoundation", kind = "framework")]
unsafe extern "C" {}

/// `AVMediaTypeAudio`.
const AUDIO: &str = "soun";
/// The notification center answers on a queue of its own; a second is far more than it
/// takes, and the list is read again in a moment anyway.
const ANSWER: Duration = Duration::from_secs(1);

static ASKED_SCREEN: AtomicBool = AtomicBool::new(false);
static ASKED_INPUT: AtomicBool = AtomicBool::new(false);

pub struct Mac;

impl Probe for Mac {
    fn read(&self, kind: PermissionKind) -> Probed {
        let yes_or_no = |allowed: bool, asked: &AtomicBool| {
            let asked = asked.load(Ordering::Relaxed);
            Probed {
                status: match (allowed, asked) {
                    (true, _) => PermissionStatus::Granted,
                    (false, false) => PermissionStatus::NotDetermined,
                    (false, true) => PermissionStatus::Denied,
                },
                // The system's prompt shows once; after it, only the settings help.
                prompts: !allowed && !asked,
                settings: true,
                detail: None,
            }
        };
        match kind {
            PermissionKind::ScreenRecording => {
                yes_or_no(screen_access::screen().allowed == Some(true), &ASKED_SCREEN)
            }
            PermissionKind::Accessibility => {
                yes_or_no(screen_access::input().allowed == Some(true), &ASKED_INPUT)
            }
            PermissionKind::Microphone => {
                let status = microphone();
                Probed {
                    status,
                    prompts: status == PermissionStatus::NotDetermined && may_ask_microphone(),
                    settings: true,
                    detail: None,
                }
            }
            PermissionKind::Notifications => match bundled() {
                true => {
                    let status = notifications();
                    Probed {
                        status,
                        prompts: status == PermissionStatus::NotDetermined,
                        settings: true,
                        detail: None,
                    }
                }
                // A bare binary posts through a helper program, under its name.
                false => Probed {
                    status: PermissionStatus::Unknown,
                    prompts: false,
                    settings: true,
                    detail: Some(
                        "Outside the app bundle notices are posted by a helper, listed \
                         as Script Editor."
                            .into(),
                    ),
                },
            },
            PermissionKind::Files => Probed {
                settings: true,
                ..Probed::of(PermissionStatus::Unknown)
            },
        }
    }

    fn prompt(&self, kind: PermissionKind) -> Result<()> {
        match kind {
            PermissionKind::ScreenRecording => {
                ASKED_SCREEN.store(true, Ordering::Relaxed);
                screen_access::ask_screen();
            }
            PermissionKind::Accessibility => {
                ASKED_INPUT.store(true, Ordering::Relaxed);
                screen_access::ask_input();
            }
            PermissionKind::Microphone => ask_microphone()?,
            PermissionKind::Notifications => ask_notifications(),
            PermissionKind::Files => return self.open_settings(kind),
        }
        Ok(())
    }

    fn open_settings(&self, kind: PermissionKind) -> Result<()> {
        let status = Command::new("open")
            .arg(pane(kind))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .context("cannot run open")?;
        ensure!(status.success(), "System Settings did not open");
        Ok(())
    }

    /// The system reads Screen Recording when a process starts; a grant made while it
    /// runs shows only after a restart on most versions.
    fn restart_may_be_needed(&self, kind: PermissionKind) -> bool {
        kind == PermissionKind::ScreenRecording
    }
}

/// The address of the pane of System Settings where `kind` is switched.
fn pane(kind: PermissionKind) -> String {
    const PRIVACY: &str = "x-apple.systempreferences:com.apple.preference.security?";
    match kind {
        PermissionKind::ScreenRecording => format!("{PRIVACY}Privacy_ScreenCapture"),
        PermissionKind::Accessibility => format!("{PRIVACY}Privacy_Accessibility"),
        PermissionKind::Microphone => format!("{PRIVACY}Privacy_Microphone"),
        PermissionKind::Files => format!("{PRIVACY}Privacy_FilesAndFolders"),
        PermissionKind::Notifications => {
            let pane = "x-apple.systempreferences:com.apple.Notifications-Settings.extension";
            match NSBundle::mainBundle().bundleIdentifier() {
                Some(id) => format!("{pane}?id={id}"),
                None => pane.to_owned(),
            }
        }
    }
}

/// Whether this process is an app of its own to the system, with a bundle identifier.
fn bundled() -> bool {
    NSBundle::mainBundle().bundleIdentifier().is_some()
}

fn capture_device() -> Option<&'static AnyClass> {
    AnyClass::get(c"AVCaptureDevice")
}

fn microphone() -> PermissionStatus {
    let Some(device) = capture_device() else {
        return PermissionStatus::Unknown;
    };
    let audio = NSString::from_str(AUDIO);
    // SAFETY: a class method taking a media type and returning AVAuthorizationStatus,
    // an NSInteger.
    let status: isize = unsafe { msg_send![device, authorizationStatusForMediaType: &*audio] };
    match status {
        0 => PermissionStatus::NotDetermined,
        // Restricted (1) is a refusal the user cannot lift here; it reads the same.
        1 | 2 => PermissionStatus::Denied,
        3 => PermissionStatus::Granted,
        _ => PermissionStatus::Unknown,
    }
}

/// The system ends an app that asks for the microphone without saying why in its
/// Info.plist. A bare binary has no Info.plist and the system asks in the name of the
/// app that started it, such as the terminal, so only a bundle must carry the line.
fn may_ask_microphone() -> bool {
    if !bundled() {
        return true;
    }
    let key = NSString::from_str("NSMicrophoneUsageDescription");
    // SAFETY: reads one key of the bundle's Info.plist; the answer is an object or nil.
    let line: Option<Retained<AnyObject>> =
        unsafe { msg_send![&*NSBundle::mainBundle(), objectForInfoDictionaryKey: &*key] };
    line.is_some()
}

fn ask_microphone() -> Result<()> {
    let device = capture_device().context("this system has no microphone access to ask for")?;
    ensure!(
        may_ask_microphone(),
        "this build cannot ask for the microphone: its Info.plist does not say why"
    );
    let audio = NSString::from_str(AUDIO);
    // The answer is read from the status on the next report.
    let heard = RcBlock::new(|_granted: Bool| {});
    // SAFETY: a class method taking a media type and a block the system copies.
    let _: () = unsafe {
        msg_send![device, requestAccessForMediaType: &*audio, completionHandler: &*heard]
    };
    Ok(())
}

fn notifications() -> PermissionStatus {
    let (tell, told) = std::sync::mpsc::channel();
    let heard = RcBlock::new(move |settings: std::ptr::NonNull<UNNotificationSettings>| {
        // SAFETY: the center hands a valid settings object for the length of the call.
        let status = unsafe { settings.as_ref() }.authorizationStatus();
        let _ = tell.send(status);
    });
    UNUserNotificationCenter::currentNotificationCenter()
        .getNotificationSettingsWithCompletionHandler(&heard);
    match told.recv_timeout(ANSWER) {
        Ok(UNAuthorizationStatus::NotDetermined) => PermissionStatus::NotDetermined,
        Ok(UNAuthorizationStatus::Denied) => PermissionStatus::Denied,
        Ok(
            UNAuthorizationStatus::Authorized
            | UNAuthorizationStatus::Provisional
            | UNAuthorizationStatus::Ephemeral,
        ) => PermissionStatus::Granted,
        _ => PermissionStatus::Unknown,
    }
}

fn ask_notifications() {
    let options = UNAuthorizationOptions::Alert
        | UNAuthorizationOptions::Sound
        | UNAuthorizationOptions::Badge;
    // The answer is read from the settings on the next report.
    let heard = RcBlock::new(|_granted: Bool, _error: *mut NSError| {});
    UNUserNotificationCenter::currentNotificationCenter()
        .requestAuthorizationWithOptions_completionHandler(options, &heard);
}
