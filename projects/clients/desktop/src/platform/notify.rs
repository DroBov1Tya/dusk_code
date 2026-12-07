//! System notifications while the window is in the background: a chat finished or
//! failed its turn, or waits for an answer. A click brings the window and that chat
//! forward. Like the TUI, a turn rings once, and only the chat's own turns ring.

use std::collections::HashMap;

use dusk_protocol::thread::{ThreadEvent, TurnStatus};
use gpui_kit::*;

use crate::workspace::Workspace;

/// The turn a chat runs, and whether it has rung already.
#[derive(Default)]
pub struct Alerts(HashMap<String, (Option<String>, bool)>);

impl Workspace {
    pub fn notify_event(&mut self, thread_id: &str, event: &ThreadEvent, cx: &mut Context<Self>) {
        let (turn, alerted) = self.alerts.0.entry(thread_id.to_owned()).or_default();
        let body = match event {
            ThreadEvent::TurnStarted(started) | ThreadEvent::TurnRunning(started) => {
                *turn = Some(started.turn_id.clone());
                *alerted = false;
                return;
            }
            ThreadEvent::Idle => {
                (*turn, *alerted) = (None, false);
                return;
            }
            ThreadEvent::TurnFinished(finished)
                if turn.as_deref() == Some(finished.turn_id.as_str()) =>
            {
                *turn = None;
                let body = match finished.status {
                    TurnStatus::Completed => "Done",
                    TurnStatus::Failed => "Failed",
                    TurnStatus::Running | TurnStatus::Interrupted => return,
                };
                if std::mem::replace(alerted, true) {
                    return;
                }
                body
            }
            ThreadEvent::Failed(_) => {
                *turn = None;
                if std::mem::replace(alerted, true) {
                    return;
                }
                "Failed"
            }
            ThreadEvent::Approval(_) => "Waits for your approval",
            ThreadEvent::Question(_) => "Asks you a question",
            _ => return,
        };
        // The window in front shows it already.
        if !self.status.notifications || cx.active_window().is_some() {
            return;
        }
        let Some(chat) = self.chats.get(thread_id) else {
            return;
        };
        let title = chat.title.clone().unwrap_or_else(|| "duskcode".into());
        if self.status.sound_notifications {
            dusk_core::app::notify::sound(self.status.notification_sound.as_deref());
        }
        post(&title, body, thread_id, cx);
    }

    /// A click on a notification opens its chat in front.
    pub fn answer_notifications(cx: &mut Context<Self>) {
        let this = cx.entity().downgrade();
        cx.on_system_notification_response(move |response, cx| {
            cx.activate(true);
            let thread_id = response.tag.to_string();
            // The Permissions page's test notice is no chat's.
            if thread_id == TEST_TAG {
                return;
            }
            let _ = this.update(cx, |ws, cx| ws.open_chat(&thread_id, cx));
        });
    }
}

/// The tag of the notice the Permissions page posts to try them.
pub const TEST_TAG: &str = "permission-test";

/// Posts a notice now. Only an app bundle may post through the system's own center, and
/// its click opens the chat `tag` names; a bare binary, as in development, posts through
/// a helper.
pub fn post(title: &str, body: &'static str, tag: &str, cx: &mut App) {
    if bundled() {
        cx.show_system_notification(SystemNotification {
            tag: tag.to_owned().into(),
            title: title.to_owned().into(),
            body: body.into(),
            actions: Vec::new(),
        });
    } else {
        dusk_core::app::notify::show(title, body);
    }
}

/// Whether this process runs from inside a macOS `.app`, or anywhere else, where the
/// system's center takes notices from the program itself.
fn bundled() -> bool {
    !cfg!(target_os = "macos")
        || std::env::current_exe()
            .is_ok_and(|exe| exe.to_string_lossy().contains(".app/Contents/MacOS/"))
}
