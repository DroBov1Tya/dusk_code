//! The Dock counts turns completed while Duskcode is in the background.
use std::collections::HashSet;

#[cfg(target_os = "macos")]
use dusk_protocol::thread::ThreadEvent;
use dusk_protocol::thread::TurnStatus;

/// macOS can retain a Dock label yet hide it until notifications are authorized.
/// Request the badge permission alongside the app's configured notification styles.
#[cfg(target_os = "macos")]
#[allow(
    dead_code,
    reason = "kept for an interface plugin's headless owner, which shows only the badge"
)]
pub fn authorize(notifications: bool, sound: bool) {
    use block2::RcBlock;
    use objc2::{MainThreadMarker, runtime::Bool};
    use objc2_app_kit::NSApplication;
    use objc2_foundation::{NSBundle, NSError, NSOperationQueue};
    use objc2_user_notifications::{UNAuthorizationOptions, UNUserNotificationCenter};

    if NSBundle::mainBundle().bundleIdentifier().is_none() {
        return;
    }
    let mut options = UNAuthorizationOptions::Badge;
    if notifications {
        options |= UNAuthorizationOptions::Alert;
        if sound {
            options |= UNAuthorizationOptions::Sound;
        }
    }
    let reply = RcBlock::new(|granted: Bool, _: *mut NSError| {
        if !granted.as_bool() {
            return;
        }
        let refresh = RcBlock::new(|| {
            if let Some(main) = MainThreadMarker::new() {
                let tile = NSApplication::sharedApplication(main).dockTile();
                if let Some(label) = tile.badgeLabel() {
                    tile.setBadgeLabel(Some(&label));
                    tile.display();
                }
            }
        });
        // SAFETY: this block captures no state and AppKit is accessed on the main queue.
        unsafe { NSOperationQueue::mainQueue().addOperationWithBlock(&refresh) };
    });
    UNUserNotificationCenter::currentNotificationCenter()
        .requestAuthorizationWithOptions_completionHandler(options, &reply);
}

#[derive(Default)]
pub struct Badge {
    unseen: HashSet<String>,
}

impl Badge {
    fn record(&mut self, id: &str, status: TurnStatus, foreground: bool) -> Option<usize> {
        if foreground || !matches!(status, TurnStatus::Completed | TurnStatus::Failed) {
            return None;
        }
        self.unseen
            .insert(id.to_owned())
            .then_some(self.unseen.len())
    }

    #[cfg(target_os = "macos")]
    pub fn hear(&mut self, event: &ThreadEvent) {
        use objc2::MainThreadMarker;
        use objc2_app_kit::NSApplication;

        let ThreadEvent::TurnFinished(turn) = event else {
            return;
        };
        let Some(main) = MainThreadMarker::new() else {
            return;
        };
        let app = NSApplication::sharedApplication(main);
        let foreground = app.isActive() && app.keyWindow().is_some();
        if let Some(count) = self.record(&turn.turn_id, turn.status, foreground) {
            let label = objc2_foundation::NSString::from_str(&count.to_string());
            app.dockTile().setBadgeLabel(Some(&label));
        }
    }

    fn clear_count(&mut self) -> bool {
        let was_visible = !self.unseen.is_empty();
        self.unseen.clear();
        was_visible
    }

    #[cfg(target_os = "macos")]
    pub fn focused(&mut self) {
        if self.clear_count()
            && let Some(main) = objc2::MainThreadMarker::new()
        {
            objc2_app_kit::NSApplication::sharedApplication(main)
                .dockTile()
                .setBadgeLabel(None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_background_results_once_and_starts_over_on_focus() {
        let mut badge = Badge::default();
        assert_eq!(badge.record("visible", TurnStatus::Completed, true), None);
        assert_eq!(
            badge.record("cancelled", TurnStatus::Interrupted, false),
            None
        );
        assert_eq!(badge.record("first", TurnStatus::Completed, false), Some(1));
        assert_eq!(badge.record("first", TurnStatus::Completed, false), None);
        assert_eq!(badge.record("second", TurnStatus::Failed, false), Some(2));
        assert!(badge.clear_count());
        assert!(!badge.clear_count());
        assert_eq!(badge.record("third", TurnStatus::Completed, false), Some(1));
    }
}
