//! A short note over any page that goes away on its own: information, not an error.
//! Errors stay in `notice`, shown until they are dismissed.

use crate::ui::Reported;
use crate::ui::elevation::{Elevation, Level};
use std::time::{Duration, Instant};

use gpui_kit::{component::ActiveTheme, *};

use super::Workspace;
use crate::ui::{Type, motion};

/// How long a note shows.
const SHOWN: Duration = Duration::from_secs(5);

impl Workspace {
    /// Shows a note for a few seconds; a newer note takes its place and its time.
    pub fn toast(&mut self, text: String, cx: &mut Context<Self>) {
        let since = Instant::now();
        self.toast = Some((since, text));
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SHOWN).await;
            let _ = this.update(cx, |ws, cx| {
                if ws.toast.as_ref().is_some_and(|(shown, _)| *shown == since) {
                    ws.toast = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }
}

/// The note under the header, clear of the message box, while there is one; a click puts
/// it away. Put away or timed out, it fades where it stood.
pub fn render(ws: &Workspace, window: &mut Window, cx: &mut Context<Workspace>) -> Option<Div> {
    // Its entrance is `appear` below, played for every new note, a note that takes the
    // place of another too; only its leaving is kept here.
    let lengths = (Duration::ZERO, motion::CLOSE);
    let shown = motion::linger("toast", ws.toast.clone(), lengths, window, cx)?;
    let (since, text) = &shown.value;
    // A new note comes in as a menu does, so it is seen arriving, not just there.
    let appear = SharedString::from(format!("toast-{since:?}"));
    let theme = cx.theme();
    Some(
        div()
            .absolute()
            .top(px(crate::columns::topbar::HEIGHT + 12.))
            .left_0()
            .right_0()
            .flex()
            .justify_center()
            .child(
                shown.dress(
                    div().child(crate::ui::widgets::appear(
                        appear,
                        div()
                            .id("toast")
                            .max_w(px(480.))
                            .px_3()
                            .py_2()
                            .rounded(px(crate::ui::radius::M))
                            .elevation(Level::Floating, cx)
                            .text_color(theme.popover_foreground)
                            .meta()
                            .cursor_pointer()
                            .child(crate::pages::chat::keys::mask(text, cx).into_owned())
                            .on_press(
                                "toast.dismiss",
                                cx.listener(|ws, _, _, cx| {
                                    ws.toast = None;
                                    cx.notify();
                                }),
                            ),
                    )),
                    motion::RISE,
                ),
            ),
    )
}
