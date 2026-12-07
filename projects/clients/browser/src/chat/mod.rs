//! The chat page: header, transcript, approvals, queue and composer.

mod composer;
pub mod data;
pub mod inspector;
mod pins;
pub mod seen;
mod shown;
mod strips;
pub mod subagent;
mod text;
mod transcript;

pub use composer::message_box::Draft;
pub use composer::pictures::Picture;
pub use text::{keys, markdown};

use strips::{approval, delivery, goal, plan};
use transcript::{blocks, file_diff, skill_change};

use crate::{
    api,
    state::{AppState, Chat as ChatSignal, state},
    ui::{Icon, IconName, run},
};
use blocks::{Source, Transcript};
use composer::message_box::Composer;
use data::ChatData;
use leptos::prelude::*;

/// The chat signal of `id`, or a fresh empty one for a draft.
pub fn chat_of(app: AppState, id: Option<&str>) -> ChatSignal {
    id.and_then(|id| app.chat(id))
        .unwrap_or_else(|| RwSignal::new(ChatData::default()))
}

#[component]
pub fn Chat(id: Option<String>) -> impl IntoView {
    let app = state();
    let chat = chat_of(app, id.as_deref());
    let open = id.is_some();
    let menu_id = id.clone();
    let (composer_id, strips_id) = (id.clone(), id.clone());
    // An archived chat is read only: a bar to restore it stands in the composer's place.
    let writable = {
        let id = id.clone();
        move || {
            !id.as_deref()
                .is_some_and(|id| app.archive.with(|archive| archive.hides(id)))
        }
    };
    if let Some(id) = id.clone() {
        skill_change::load(id.clone(), chat);
        // The diffs under the steps are read only while the switch in Appearance draws
        // them: once it is on, and again when a step that may have changed a file ended.
        let diffs = file_diff::shown();
        Effect::new(move |was_on: Option<bool>| {
            let on = diffs.get();
            let stale = chat.with(|c| c.changes_stale);
            if on && (stale || was_on != Some(true)) {
                if stale {
                    chat.update(|c| c.changes_stale = false);
                }
                file_diff::load(id.clone(), chat);
            }
            on
        });
    }
    let project_name = move || {
        app.project
            .get()
            .and_then(|id| app.project_by_id(&id))
            .map(|p| p.name)
    };
    // The branch the chat works on in a worktree of its own, when it branched off.
    let branch_id = id.clone();
    let branch = Memo::new(move |_| {
        let id = branch_id.as_deref()?;
        app.threads.with(|threads| {
            let own = threads.iter().find(|t| t.id == id)?.branch.as_ref()?;
            Some((
                format!("on {}", own.branch),
                format!("from {} in {}", own.base, own.dir.display()),
            ))
        })
    });
    view! {
        <div class="chat">
            <Show when=move || open || project_name().is_some()>
                <header class="chat-head">
                    <span class="chat-project muted">{move || project_name().unwrap_or_default()}</span>
                    {move || branch.get().map(|(name, place)| view! {
                        <span class="chat-project muted" title=place>{name}</span>
                    })}
                    {menu_id.clone().map(|id| view! { <ChatMenu id chat /> })}
                </header>
            </Show>
            {id.clone().map(|id| view! { <pins::Pins id chat /> })}
            <Transcript source=Source::of(chat) thread=id.clone() />
            {crate::pages::archive::restore_bar(id.clone())}
            // Its requests, plan and goal take no answer while it is archived.
            <Show when=writable>
                <approval::Approvals chat id=strips_id.clone() />
                <approval::AskUser chat id=strips_id.clone() />
                {strips_id.clone().map(|id| view! { <plan::PlanStrip id chat /> })}
                {strips_id.clone().map(|id| view! { <goal::GoalStrip id chat /> })}
                {strips_id.clone().map(|id| view! { <delivery::DeliveryStrip id chat /> })}
                <Composer id=composer_id.clone() chat />
            </Show>
        </div>
    }
}

/// Rename, copy the link of, close and delete the chat, and bring back a plan Main mode
/// hid.
#[component]
fn ChatMenu(id: String, chat: ChatSignal) -> impl IntoView {
    let app = state();
    // The plan Main mode hid comes back from here.
    let plan_hidden = move || app.plan_hidden() && !chat.with(|c| c.tasks.is_empty());
    let rename = {
        let id = id.clone();
        move |_| {
            let Some(title) = web_sys::window()
                .and_then(|w| w.prompt_with_message("New title").ok().flatten())
                .filter(|t| !t.trim().is_empty())
            else {
                return;
            };
            let id = id.clone();
            run(async move { api::rename(&id, title).await }, move |()| {
                app.refresh()
            });
        }
    };
    let link = dusk_protocol::thread::thread_link(&id);
    let close = {
        let id = id.clone();
        move |_| app.close_chat(id.clone())
    };
    view! {
        <div class="chat-menu">
            <button class="ghost" title="Rename this chat" data-ui="chat.rename" on:click=rename>
                <Icon name=IconName::FileText />"Rename"
            </button>
            <button class="ghost" title="Copy a link to paste into another chat" data-ui="chat.copy_link" on:click=move |_| blocks::copy(&link)>
                <Icon name=IconName::Copy />"Copy link"
            </button>
            <Show when=plan_hidden>
                <button class="ghost" title="Show the plan Main mode hides" data-ui="chat.show_plan" on:click=move |_| app.plan_reopened.set(true)>
                    <Icon name=IconName::Map />"Show the plan"
                </button>
            </Show>
            <button class="ghost" title="Stop using it here; it stays in the list" data-ui="chat.close" on:click=close>
                <Icon name=IconName::Close />"Close"
            </button>
        </div>
    }
}
