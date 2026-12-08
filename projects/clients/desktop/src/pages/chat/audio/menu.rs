//! What `...` on a card offers.

use crate::ui::Reported;
use crate::ui::elevation::{Elevation, Level};
use crate::{ui::widgets, workspace::Workspace};
use gpui_kit::{
    component::{ActiveTheme, IconName},
    *,
};

/// What `...` on a card offers: the file in the system's file manager, and its path.
pub fn menu(
    ws: &Workspace,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) -> Option<Stateful<Div>> {
    // Closed, it stays a moment to fade; see `linger`.
    let shown = crate::ui::motion::linger(
        "audio-menu-shown",
        ws.audio.menu.clone(),
        (crate::ui::motion::OPEN, crate::ui::motion::CLOSE),
        window,
        cx,
    )?;
    let (path, at) = shown.value.clone();
    const HEIGHT: f32 = 84.;
    let room = window.viewport_size().height - at.y;
    let top = if room < px(HEIGHT + 8.) {
        at.y - px(HEIGHT)
    } else {
        at.y
    };
    let theme = cx.theme();
    let muted = theme.muted_foreground;
    let (reveal, copy) = (path.clone(), path);
    Some(
        shown.dress(
            div()
                .id("audio-menu")
                .absolute()
                .left(at.x)
                .top(top)
                .occlude()
                .w(px(200.))
                .p_1()
                .flex()
                .flex_col()
                .rounded(px(crate::ui::radius::M))
                .elevation(Level::Floating, cx)
                .child(
                    widgets::menu_item("audio-menu-reveal", cx)
                        .child(widgets::icon(IconName::FolderOpen, muted))
                        .child(if cfg!(target_os = "macos") {
                            "Show in Finder"
                        } else {
                            "Show in files"
                        })
                        .on_press(
                            "chat.audio_reveal",
                            cx.listener(move |ws, _, _, cx| {
                                ws.audio.menu = None;
                                cx.reveal_path(&reveal);
                                cx.notify();
                            }),
                        ),
                )
                .child(
                    widgets::menu_item("audio-menu-copy", cx)
                        .child(widgets::icon(IconName::Copy, muted))
                        .child("Copy path")
                        .on_press(
                            "chat.audio_copy_path",
                            cx.listener(move |ws, _, _, cx| {
                                ws.audio.menu = None;
                                cx.write_to_clipboard(ClipboardItem::new_string(
                                    copy.display().to_string(),
                                ));
                                cx.notify();
                            }),
                        ),
                )
                .on_mouse_down_out(cx.listener(|ws, _, _, cx| {
                    ws.audio.menu = None;
                    cx.notify();
                })),
            crate::ui::motion::RISE,
        ),
    )
}
