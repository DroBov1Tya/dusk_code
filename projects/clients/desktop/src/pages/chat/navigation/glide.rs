//! The scroll to the newest message, glided instead of jumped.
//!
//! The list measures its rows as they come into sight, so how far the end is can change
//! under way. The glide therefore never aims at a place in pixels: each frame it reads
//! what is left and covers a share of it, and when its time is up it is simply at the end
//! and follows the chat again, exactly as the jump did. From far away it first jumps to
//! within `REACH` of the end, so the eye sees an arrival and not a long ride.

use std::time::Instant;

use gpui_kit::{FollowMode, px, *};

use crate::{
    ui::{looping, motion},
    workspace::Workspace,
};

/// The most the glide covers; what lies beyond is jumped over.
const REACH: f32 = 900.;
/// The seconds in which the glide covers about two thirds of what is left: fast at
/// first, soft at the end, and nearly there well within `motion::GLIDE`.
const PACE: f32 = 0.055;

pub struct Glide {
    /// The chat it scrolls; another chat shown meanwhile ends it.
    chat: String,
    since: Instant,
    stepped: Instant,
}

/// What is left to the end after `elapsed` seconds more, of `left` pixels.
fn left_after(left: f32, elapsed: f32) -> f32 {
    left.min(REACH) * (-elapsed / PACE).exp()
}

impl Workspace {
    /// Goes to the newest message of the shown chat and follows it again.
    pub fn glide_to_end(&mut self, cx: &mut Context<Self>) {
        let now = Instant::now();
        self.glide = self.shown.clone().map(|chat| Glide {
            chat,
            since: now,
            stepped: now,
        });
        cx.notify();
    }
}

/// Moves the glide on by one frame, before the list is laid out.
pub fn step(ws: &mut Workspace, window: &mut Window, cx: &mut App) {
    let Some(glide) = ws.glide.as_mut() else {
        return;
    };
    if ws.shown.as_ref() != Some(&glide.chat) {
        ws.glide = None;
        return;
    }
    let now = Instant::now();
    let left = (ws.list.max_offset_for_scrollbar().y + ws.list.scroll_px_offset_for_scrollbar().y)
        .as_f32();
    if motion::still(cx) || now.duration_since(glide.since) >= motion::GLIDE || left < 1. {
        ws.glide = None;
        ws.list.scroll_to_end();
        ws.list.set_follow_mode(FollowMode::Tail);
        return;
    }
    let elapsed = now.duration_since(glide.stepped).as_secs_f32();
    glide.stepped = now;
    ws.list.scroll_by(px(left - left_after(left, elapsed)));
    looping::ask_frame(window, cx);
}

#[cfg(test)]
mod tests {
    use super::{REACH, left_after};
    use crate::ui::motion::GLIDE;

    #[test]
    fn the_glide_only_nears_the_end_and_is_all_but_there_in_time() {
        let mut left = 5000.;
        let mut last = left;
        // Sixty frames a second, for as long as a glide may take.
        let frame = 1. / 60.;
        for _ in 0..(GLIDE.as_secs_f32() / frame) as usize {
            left = left_after(left, frame);
            assert!(left > 0. && left < last, "never past the end, never back");
            last = left;
        }
        assert!(
            left < 12.,
            "the jump that ends it is too small to see: {left}"
        );
        // From far away the first frame leaves no more than the reach.
        assert!(left_after(50_000., frame) < REACH);
        // The frame rate does not change where it stands.
        let twice = left_after(left_after(600., frame / 2.), frame / 2.);
        assert!((twice - left_after(600., frame)).abs() < 1e-2);
    }
}
