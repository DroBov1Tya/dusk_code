//! `fake=keys`: a chat whose messages hold made-up keys, to look at how a key is drawn:
//! hidden with its eye in the user's message and the answer's prose, and the line of eyes
//! under a code block; `fake=keys-show` shows one. Made-up keys only.

use gpui_kit::*;

use crate::{
    pages::chat::{
        keys,
        transcript::{Item, Transcript},
    },
    workspace::{Center, Workspace},
};

const KEY: &str = "s\x6b-proj-Q1w2E3r4T5y6U7i8O9p0A1s2D3f4";
const OLD: &str = "s\x6b-proj-Z9x8C7v6B5n4M3a2S1d0F9g8H7j6";

pub fn fake(ws: &mut Workspace, cx: &mut Context<Workspace>) {
    let thread_id = ws.shown.clone().unwrap_or_else(|| "shot".to_owned());
    let mut chat = Transcript::default();
    chat.extend(
        vec![
            Item::User {
                text: format!("Here is the key for the staging project: {KEY}\nPlease set it up."),
                sequence: Some(1),
                answered: Vec::new(),
            },
            Item::Assistant {
                text: format!(
                    "Done. The old key {OLD} is revoked, and the new one {KEY} is set in \
                     `.env`:\n\n```sh\nexport OPENAI_API_KEY={KEY}\n```\n\nClick the eye \
                     beside a key to see it whole."
                ),
                reasoning: String::new(),
            },
        ],
        0,
    );
    ws.chats.insert(thread_id.clone(), chat);
    ws.shown = Some(thread_id);
    ws.center = Center::Chat;
    // Works without a provider: the first run's welcome would stand in its place.
    ws.welcome.page = None;
    cx.notify();
}

/// `fake=keys-show`, after a `shot` has drawn the chat (opening a chat hides its keys): the
/// new key of the answer, its second, is shown.
pub fn show(ws: &mut Workspace, cx: &mut Context<Workspace>) {
    let thread_id = ws.shown.clone().unwrap_or_else(|| "shot".to_owned());
    keys::show(format!("answer-{thread_id}-1").into(), 1, cx);
    cx.notify();
}
