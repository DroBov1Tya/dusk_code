//! The ended team's one question above the composer, while it is asked: merge its branch
//! into the user's, or keep it. The Overview asks the same; here it stands where the
//! user reads that the team ended. The answer is the core's request, never a message.

use crate::{api, state::Chat, ui::run};
use dusk_protocol::thread::{DeliveryState, Team, TeamDelivery};
use leptos::prelude::*;

#[component]
pub fn DeliveryStrip(id: String, chat: Chat) -> impl IntoView {
    let id = StoredValue::new(id);
    let team = RwSignal::new(None::<Team>);
    // Read when the chat opens, then after each turn's end and each change of the plan
    // or team; a burst of changes asks once more after the answer, never twice at a time.
    let moved = Memo::new(move |_| chat.with(|data| data.moved));
    let asking = StoredValue::new(None::<u64>);
    let again = RwSignal::new(0u32);
    Effect::new(move |_| {
        again.track();
        let now = moved.get();
        if asking.get_value().is_some() {
            return;
        }
        asking.set_value(Some(now));
        let thread = id.get_value();
        leptos::task::spawn_local(async move {
            let read = api::team(&thread).await;
            let asked_at = asking.get_value();
            asking.set_value(None);
            match read {
                Ok(read) => team.set(read),
                Err(error) => crate::state::state().fail(error),
            }
            // The chat moved on while the core answered: the effect asks again.
            if asked_at != Some(moved.get_untracked()) {
                again.update(|count| *count += 1);
            }
        });
    });
    let asked = Memo::new(move |_| {
        team.with(|team| {
            let branch = team.as_ref()?.branch.as_ref()?;
            let delivery = branch
                .delivery
                .as_ref()
                .filter(|delivery| delivery.state == DeliveryState::PendingApproval)?;
            Some((
                format!("{}?", TeamDelivery::question(branch)),
                delivery.summary(),
            ))
        })
    });
    let answer = move |approve: bool| {
        let thread = id.get_value();
        run(
            async move { api::deliver_team(&thread, approve).await },
            move |()| team.set(None),
        );
    };
    view! {
        {move || asked.get().map(|(question, summary)| view! {
            <div class="goal-strip delivery-strip">
                <div class="delivery-line">
                    <b>{question}</b>
                    <span class="muted small grow">{summary}</span>
                    <button class="ghost" data-ui="delivery.keep_branch" on:click=move |_| answer(false)>"Keep branch"</button>
                    <button class="primary" data-ui="delivery.merge" on:click=move |_| answer(true)>"Merge"</button>
                </div>
            </div>
        })}
    }
}
