//! The Team page's merge queue strip and the delivery card: the team branch isolated
//! tasks land on, the queue in order with what the head does, and, once the team is
//! over, the one question whether to merge the team branch into the user's branch. The
//! question is asked in the chat too, over the message box (`dock_strip`): that is
//! where the user reads that the team ended. The words are the protocol's
//! (`TeamBranch`, `TeamDelivery`); this module lays them out.

use crate::ui::Reported;
use dusk_protocol::thread::{DeliveryState, QueueStep, Task, TeamBranch, TeamDelivery, Tone};
use gpui_kit::{
    component::{
        ActiveTheme,
        button::{Button, ButtonVariants},
    },
    *,
};

use crate::{
    ui::{Type, widgets},
    workspace::Workspace,
};

/// Characters of a task's title on a queue chip.
const CHIP_TITLE: usize = 32;
/// Tasks the delivery card names before "and n more".
const NAMED: usize = 6;

/// "Merge queue", the team branch, then each task in line: the head with its step,
/// those back with their member or held for the lead marked.
pub fn strip(branch: &TeamBranch, tasks: &[Task], cx: &App) -> Div {
    let theme = cx.theme();
    let muted = theme.muted_foreground;
    let mut row = div()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap_x_2()
        .gap_y_1()
        .child(
            div()
                .flex_none()
                .small()
                .font_weight(FontWeight::MEDIUM)
                .child("Merge queue"),
        )
        .child(widgets::badge(branch.name.clone(), muted))
        .child(
            div()
                .meta()
                .text_color(muted)
                .child(format!("from {}", branch.into)),
        );
    if branch.queue.is_empty() {
        return row.child(div().meta().text_color(muted).child("empty"));
    }
    for (index, entry) in branch.queue.iter().enumerate() {
        let title = tasks
            .iter()
            .find(|task| task.task_id == entry.task_id)
            .map(|task| clip(&task.title(), CHIP_TITLE))
            .unwrap_or_else(|| format!("#{}", short_task_id(&entry.task_id)));
        let conflict = tasks.iter().any(|task| {
            task.task_id == entry.task_id
                && task.branch.as_ref().and_then(|b| b.merge)
                    == Some(dusk_protocol::thread::TaskMerge::Conflict)
        });
        let (word, tone) = match entry.step {
            QueueStep::Held => ("held", Tone::Warning),
            QueueStep::Resolving if conflict => ("conflict", Tone::Warning),
            QueueStep::Resolving => ("fixing its gate", Tone::Warning),
            QueueStep::Waiting => ("waiting", Tone::Neutral),
            step => (step.word(), Tone::Info),
        };
        let color = match tone {
            Tone::Neutral => muted,
            tone => widgets::tone(tone, cx),
        };
        let place = match branch.position(&entry.task_id) {
            Some(place) => format!("{place}. "),
            None => String::new(),
        };
        row = row.child(
            div()
                .id(SharedString::from(format!("team-queue-{index}")))
                .flex()
                .flex_row()
                .items_center()
                .gap_1()
                .px_1p5()
                .py_0p5()
                .rounded(px(crate::ui::radius::S))
                .border_1()
                .border_color(color.opacity(0.4))
                .child(div().meta().child(format!("{place}{title}")))
                .child(div().meta().text_color(color).child(word)),
        );
    }
    row
}

/// The one question at the end, and what came of it.
pub fn card(
    branch: &TeamBranch,
    delivery: &TeamDelivery,
    tasks: &[Task],
    cx: &mut Context<Workspace>,
) -> Div {
    let theme = cx.theme();
    let muted = theme.muted_foreground;
    let named: Vec<String> = delivery
        .tasks
        .iter()
        .take(NAMED)
        .map(|id| match tasks.iter().find(|task| &task.task_id == id) {
            Some(task) => clip(&task.title(), 80),
            None => format!("#{}", short_task_id(id)),
        })
        .collect();
    let more = delivery.tasks.len().saturating_sub(NAMED);
    let mut list = div().flex().flex_col().gap_0p5();
    for title in named {
        list = list.child(div().small().child(format!("\u{2022} {title}")));
    }
    if more > 0 {
        list = list.child(
            div()
                .meta()
                .text_color(muted)
                .child(format!("and {more} more")),
        );
    }
    let (head, state) = match delivery.state {
        DeliveryState::PendingApproval => (TeamDelivery::question(branch), None),
        DeliveryState::Delivered => (
            format!("Team branch merged into {}", branch.into),
            Some(theme.success),
        ),
        DeliveryState::Kept => (format!("Team branch kept: {}", branch.name), Some(muted)),
    };
    let mut body = widgets::card(cx)
        .id("team-delivery")
        .child(
            div()
                .flex()
                .flex_row()
                .items_baseline()
                .gap_3()
                .child(
                    div()
                        .small()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(state.unwrap_or(theme.foreground))
                        .child(head),
                )
                .child(div().meta().text_color(muted).child(delivery.summary())),
        )
        .child(list);
    if !delivery.note.trim().is_empty() {
        body = body.child(div().small().text_color(muted).child(delivery.note.clone()));
    }
    if delivery.state == DeliveryState::PendingApproval {
        body = body.child(
            div()
                .flex()
                .flex_row()
                .justify_end()
                .gap_2()
                .child(
                    div()
                        .mr_auto()
                        .meta()
                        .text_color(muted)
                        .child(format!("{} \u{2192} {}", branch.name, branch.into)),
                )
                .child(
                    Button::new("team-delivery-keep")
                        .outline()
                        .label("Keep branch")
                        .on_press(
                            "team.keep_branch",
                            cx.listener(|ws, _, _, cx| ws.deliver_team(false, cx)),
                        ),
                )
                .child(
                    Button::new("team-delivery-approve")
                        .primary()
                        .label("Approve")
                        .on_press(
                            "team.approve",
                            cx.listener(|ws, _, _, cx| ws.deliver_team(true, cx)),
                        ),
                ),
        );
    }
    div().pt_1().pb_3().child(body)
}

/// The question in the chat's dock while it is asked: what would be merged, and the two
/// answers. `None` when the shown chat's team asks nothing.
pub fn dock_strip(ws: &Workspace, cx: &mut Context<Workspace>) -> Option<Div> {
    let branch = ws.shown_chat()?.team.as_ref()?.branch.as_ref()?;
    let delivery = branch
        .delivery
        .as_ref()
        .filter(|delivery| delivery.state == DeliveryState::PendingApproval)?;
    let muted = cx.theme().muted_foreground;
    Some(
        widgets::card(cx).id("chat-delivery").child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap_x_3()
                .gap_y_1()
                .child(
                    div()
                        .small()
                        .font_weight(FontWeight::MEDIUM)
                        .child(format!("{}?", TeamDelivery::question(branch))),
                )
                .child(
                    div()
                        .mr_auto()
                        .meta()
                        .text_color(muted)
                        .child(delivery.summary()),
                )
                .child(
                    Button::new("chat-delivery-keep")
                        .outline()
                        .label("Keep branch")
                        .on_press(
                            "chat.keep_branch",
                            cx.listener(|ws, _, _, cx| ws.deliver_team(false, cx)),
                        ),
                )
                .child(
                    Button::new("chat-delivery-approve")
                        .primary()
                        .label("Merge")
                        .on_press(
                            "chat.merge",
                            cx.listener(|ws, _, _, cx| ws.deliver_team(true, cx)),
                        ),
                ),
        ),
    )
    .map(|card| div().pb_2().child(card))
}

/// `#77aa01bc`: the end of a task's id, as the core names it.
fn short_task_id(id: &str) -> &str {
    let from = id.char_indices().rev().nth(7).map_or(0, |(index, _)| index);
    &id[from..]
}

/// `text` cut to `most` characters with an ellipsis.
fn clip(text: &str, most: usize) -> String {
    match text.chars().count() > most {
        true => format!(
            "{}\u{2026}",
            text.chars().take(most - 1).collect::<String>()
        ),
        false => text.to_owned(),
    }
}

impl Workspace {
    /// Answers the shown chat's team: merge its team branch, or keep it. The core's
    /// team event shows what came of it.
    pub fn deliver_team(&mut self, approve: bool, cx: &mut Context<Self>) {
        let Some(thread_id) = self.shown.clone() else {
            return;
        };
        self.core.call(
            cx,
            move |client| async move { client.work().deliver_team(&thread_id, approve).await },
            |ws, result, cx| match result {
                Ok(()) => ws.load_overview(cx),
                Err(error) => ws.fail(error, cx),
            },
        );
    }
}
