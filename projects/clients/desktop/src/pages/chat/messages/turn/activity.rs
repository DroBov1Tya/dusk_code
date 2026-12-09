//! A group of activity folded into one row, and the foldable texts inside it: thoughts,
//! agent reports, background results.

use crate::ui::press::Press;
use crate::ui::{OwnsPress, Reported};
use dusk_protocol::thread::ToolState;
use gpui_kit::{
    component::{ActiveTheme, Colorize, IconName},
    prelude::FluentBuilder,
    *,
};

use super::super::{ACTIVITY, TURN, Texts, step::step};
use crate::{
    pages::chat::{
        keys, links,
        transcript::{Item, Transcript},
    },
    ui::{
        Type, sticky,
        widgets::{self, Focusable},
    },
    workspace::Workspace,
};

/// A group of the turn's steps and thoughts, folded into its heading; or, with `answer`,
/// a finished turn's whole way to its final answer (that item), folded into the line that
/// says how long it worked, its words in order among its steps.
#[allow(clippy::too_many_arguments)]
pub fn turn_activity(
    ws: &Workspace,
    shown: &str,
    start: usize,
    items: &[Item],
    span: Option<crate::pages::chat::timing::Span>,
    spend: Option<(String, bool)>,
    live: bool,
    answer: Option<usize>,
    cx: &mut Context<Workspace>,
) -> Div {
    let key = start | if answer.is_some() { TURN } else { ACTIVITY };
    let open = ws.unfolded.contains(&(shown.to_owned(), key));
    // A turn's way folding or opening in motion is drawn open, its way at this opacity.
    let fading = answer.and_then(|_| ws.fold_detail(shown, key));
    let ended = matches!(span, Some((_, Some(_))));
    let working = ws.chats.get(shown).filter(|chat| chat.working && !ended);
    // The group the turn works in now, when it is the last row, is the working row: one
    // line of the kind's mark and its words, the clock and the step, on the row
    // that unfolds the group's steps. Folded, that line is all it shows, so nothing
    // under it is laid out anew with every step.
    let live = working.filter(|_| live).and_then(|chat| {
        Some((
            chat,
            super::working_row::status(chat, dusk_protocol::system::now_ms())?,
        ))
    });
    let latest = items.iter().rev().find_map(|item| match item {
        Item::Tool(tool) => Some(tool),
        _ => None,
    });
    // A group says its latest step, finished or not, and the row unfolds the rest; a turn
    // under way says what it does now on the live line: its step's description, else
    // the kind's words.
    let title = match &live {
        Some((_, status)) => status.work.said().to_owned(),
        None => heading_phrase(latest).to_owned(),
    };
    let id = shown.to_owned();
    let foot_id = id.clone();
    let header = disclosure(
        SharedString::from(format!("activity-{shown}-{start}")),
        open,
        cx,
    );
    let (header, foot_title) = match (answer, span) {
        // Above a finished turn's answer: how long it worked, then the chevron.
        (Some(_), Some((began, Some(ended)))) => (
            // As wide as its words, which stand in line with the answer's.
            header
                .self_start()
                .ml(px(-8.))
                .aria_label("How the turn worked")
                .child(worked(began, ended, spend.clone(), cx))
                .child(disclosure_icon(open, step_muted(cx))),
            "How the turn worked".to_owned(),
        ),
        _ => (
            group_heading(header, open, &live, working, (start, &title, items), cx),
            title,
        ),
    };
    let header = header.on_press(
        "chat.fold_turn",
        cx.listener(move |ws, _, _, cx| ws.fold(&id, key, cx)),
    );
    let mut block = div().flex().flex_col().gap_1().child(header);
    // A change to a file or a skill stays in sight when the turn is folded; open, its
    // step shows it. While the turn works in this group, they wait for it to end.
    if !open && live.is_none() && fading.is_none() {
        for item in items {
            if let Item::Tool(tool) = item {
                block = block.children(super::super::file_diff::rows(ws, shown, &tool.call_id, cx));
                block = block.children(super::super::skill_change::rows(
                    ws,
                    shown,
                    &tool.call_id,
                    cx,
                ));
            }
        }
    }
    if open || fading.is_some() {
        let opacity = fading.unwrap_or(1.);
        block =
            match answer {
                // A turn's way comes and goes with its fold's motion (`fold`).
                Some(answer) => block
                    .child(worked_history(ws, shown, (start, items), answer, cx).opacity(opacity)),
                None => block.child(widgets::unfold(
                    SharedString::from(format!("unfold-{shown}-{start}")),
                    rail(cx).children(items.iter().enumerate().filter_map(|(offset, item)| {
                        quiet_item(ws, shown, start + offset, item, cx)
                    })),
                )),
            };
        if items.len() > 3 {
            block = block.child(
                fold_foot(
                    SharedString::from(format!("activity-foot-{shown}-{start}")),
                    foot_title,
                    cx,
                )
                .opacity(opacity)
                .on_press(
                    "chat.fold_turn",
                    cx.listener(move |ws, _, _, cx| ws.fold(&foot_id, key, cx)),
                ),
            );
        }
    }
    // A finished turn that ends on its steps, with no answer after them, says how long it
    // worked under them, plainly; one with an answer says it on its fold.
    if let (None, Some((began, Some(ended)))) = (answer, span) {
        block = block.child(div().px_2().child(worked(began, ended, spend, cx)));
    }
    block
}

/// The rail the folded steps stand on: a thin line at the left, the steps a little in
/// from it.
fn rail(cx: &App) -> Div {
    div()
        .ml_4()
        .pl_2()
        .border_l_1()
        .border_color(cx.theme().border)
        .flex()
        .flex_col()
        .gap_1()
}

/// What a finished turn did and said on its way to its answer. What it said reads as the
/// chat's own text, in line with the answer; each run of steps and thoughts between two of
/// its words stands apart on a rail of its own, smaller and quieter, under a line that
/// counts its steps.
fn worked_history(
    ws: &Workspace,
    shown: &str,
    (start, items): (usize, &[Item]),
    answer: usize,
    cx: &mut Context<Workspace>,
) -> Div {
    let mut history = div().flex().flex_col().gap_3();
    let mut run: Vec<Div> = Vec::new();
    let mut steps = 0;
    let flush = |history: Div, run: &mut Vec<Div>, steps: &mut usize, cx: &App| {
        if run.is_empty() {
            return history;
        }
        let count = std::mem::take(steps);
        let label = (count > 0).then(|| {
            div()
                .px_2()
                .meta()
                .text_color(cx.theme().muted_foreground)
                .child(match count {
                    1 => "1 step".to_owned(),
                    count => format!("{count} steps"),
                })
        });
        history.child(
            div()
                .ml_1()
                .pl_2()
                .border_l_1()
                .border_color(cx.theme().border)
                .flex()
                .flex_col()
                .gap_0p5()
                .children(label)
                .children(std::mem::take(run)),
        )
    };
    for (offset, item) in items.iter().enumerate() {
        let index = start + offset;
        if let Item::Tool(_) = item {
            steps += 1;
        }
        run.extend(quiet_item(ws, shown, index, item, cx));
        if let Item::Assistant { text, .. } = item
            && index != answer
            && !text.trim().is_empty()
        {
            history = flush(history, &mut run, &mut steps, cx);
            let key = SharedString::from(format!("said-{shown}-{index}"));
            history = history.child(
                div()
                    .text_color(cx.theme().foreground)
                    .child(ws.texts.message(key, index, text, cx)),
            );
        }
    }
    flush(history, &mut run, &mut steps, cx)
}

/// An item of a fold drawn as one of its quiet rows: a step, a thought, a subagent's
/// report, a background task's result. The words the agent said are not among them.
fn quiet_item(
    ws: &Workspace,
    shown: &str,
    index: usize,
    item: &Item,
    cx: &mut Context<Workspace>,
) -> Option<Div> {
    match item {
        Item::Tool(tool) => Some(step(ws, shown, index, tool, cx)),
        Item::Assistant { reasoning, .. } => (!reasoning.trim().is_empty()).then(|| {
            let growing = growing(ws, shown, index);
            activity_text(
                ws,
                shown,
                index,
                ("Thinking", IconName::Asterisk),
                reasoning,
                |cx| selectable(format!("thought-{shown}-{index}"), reasoning, growing, cx),
                cx,
            )
        }),
        Item::Agent { from, text, .. } => Some(agent_report(
            ws,
            shown,
            index,
            (from, text),
            Some(&ws.texts),
            cx,
        )),
        Item::User {
            text,
            sequence: None,
            ..
        } => Some(activity_text(
            ws,
            shown,
            index,
            ("Background task result", IconName::SquareTerminal),
            text,
            |cx| selectable(format!("background-{shown}-{index}"), text, false, cx),
            cx,
        )),
        _ => None,
    }
}

/// A group's heading: the live line of the step the turn works on now, else the phrase of
/// its latest step, with the live mark when a step of it still runs.
fn group_heading(
    header: Stateful<Div>,
    open: bool,
    live: &Option<(&Transcript, super::working_row::Status)>,
    working: Option<&Transcript>,
    (start, title, items): (usize, &str, &[Item]),
    cx: &App,
) -> Stateful<Div> {
    let header = header
        .flex_1()
        .aria_label(format!("Turn activity, {title}"))
        .child(disclosure_icon(open, step_muted(cx)));
    match live {
        Some((chat, status)) => header
            .child(crate::pages::chat::activity::mark_swapping(
                super::working_row::PLACE,
                &status.work,
                &chat.swaps,
                cx,
            ))
            .children(super::working_row::server_tag(status, cx))
            .child(super::working_row::line(status, chat, cx).text_color(cx.theme().foreground)),
        None => header.child(
            div()
                .min_w_0()
                .truncate()
                .text_color(cx.theme().foreground)
                // The phrase of a turn under way changes with its steps: one takes the
                // other's place in a short swap, as the working row's words do.
                .child(match working {
                    Some(chat) => crate::pages::chat::activity::phrase_swapping(
                        SharedString::from(format!("heading-{start}")),
                        title.to_owned().into(),
                        &chat.swaps,
                        cx,
                    )
                    .into_any_element(),
                    None => title.to_owned().into_any_element(),
                }),
        ),
    }
    // An earlier group of the turn whose step still runs carries the step's live mark.
    .children(
        (live.is_none()
            && working.is_some()
            && items
                .iter()
                .any(|item| matches!(item, Item::Tool(tool) if tool.state == ToolState::Running)))
        .then(|| crate::pages::chat::activity::live_mark(cx)),
    )
}

/// How long a finished turn worked and what it spent, as plain quiet text.
fn worked(began: i64, ended: i64, spend: Option<(String, bool)>, cx: &App) -> Div {
    let theme = cx.theme();
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .min_w_0()
        .meta()
        .text_color(theme.muted_foreground)
        .child(format!(
            "Worked for {}",
            crate::pages::chat::timing::duration(ended - began)
        ))
        .children(spend.map(|(text, dear)| {
            div()
                .flex_none()
                .when(dear, |chip| chip.text_color(theme.warning))
                .child(format!("\u{00B7}  {text}"))
        }))
}

/// What the heading of a group says when it is not the live line: the phrase of its
/// latest step's tool, "Thinking" before any step.
fn heading_phrase(latest: Option<&dusk_protocol::thread::Tool>) -> &'static str {
    latest.map_or("Thinking", |tool| {
        dusk_protocol::tools::phrase(&tool.name, &tool.call_id)
    })
}

pub fn notice(key: &str, body: Div, text: &str, cx: &App) -> Div {
    let group = SharedString::from(format!("notice-row-{key}"));
    div()
        .group(group.clone())
        .flex()
        .items_start()
        .gap_1()
        .child(body.flex_1().min_w_0().child(selectable(
            format!("notice-text-{key}"),
            text,
            false,
            cx,
        )))
        .child(widgets::copy(
            SharedString::from(format!("notice-copy-{key}")),
            &group,
            text,
            cx,
        ))
}

/// An agent's report, folded to its first line. `kept`: the texts of the list it is a row
/// of, which keep its text so the list measures it at its height.
pub fn agent_report(
    ws: &Workspace,
    shown: &str,
    index: usize,
    (from, text): (&str, &str),
    kept: Option<&Texts>,
    cx: &mut Context<Workspace>,
) -> Div {
    let open = ws.unfolded.contains(&(shown.to_owned(), index));
    let label = if open {
        format!("{from} reported")
    } else {
        let first = text.lines().next().unwrap_or_default();
        format!("{from} reported: {}", keys::mask(first, cx))
    };
    let key = SharedString::from(format!("report-{shown}-{index}"));
    let body = kept.filter(|_| open).map(|texts| {
        texts
            .message(key.clone(), index, text, cx)
            .into_any_element()
    });
    // A report is often taken whole into another chat: its copy button is in sight on
    // the folded row, not only under the pointer.
    text_row(
        ws,
        shown,
        index,
        (&label, IconName::Bot),
        text,
        |cx| body.unwrap_or_else(|| links::markdown_keyed(&key, text, cx).into_any_element()),
        true,
        cx,
    )
}

pub fn activity_text(
    ws: &Workspace,
    shown: &str,
    index: usize,
    heading: (&str, IconName),
    text: &str,
    body: impl FnOnce(&App) -> AnyElement,
    cx: &mut Context<Workspace>,
) -> Div {
    text_row(ws, shown, index, heading, text, body, false, cx)
}

#[allow(clippy::too_many_arguments)]
fn text_row(
    ws: &Workspace,
    shown: &str,
    index: usize,
    (title, icon): (&str, IconName),
    text: &str,
    body: impl FnOnce(&App) -> AnyElement,
    copy_shown: bool,
    cx: &mut Context<Workspace>,
) -> Div {
    let open = ws.unfolded.contains(&(shown.to_owned(), index));
    let long = long(text);
    let id = shown.to_owned();
    let foot_id = id.clone();
    let muted = step_muted(cx);
    let group = SharedString::from(format!("activity-text-row-{shown}-{index}"));
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .group(group.clone())
                .flex()
                .items_center()
                .gap_1()
                .child(
                    disclosure(
                        SharedString::from(format!("activity-text-{shown}-{index}")),
                        open,
                        cx,
                    )
                    .flex_1()
                    .aria_label(title.to_owned())
                    .child(widgets::icon(icon, muted))
                    .child(div().flex_1().min_w_0().truncate().child(title.to_owned()))
                    // Folded, inside the row before its chevron, so the chevrons of a
                    // turn's rows stand in one column; unfolded, it moves into the text.
                    .when(!open, |row| {
                        let id = SharedString::from(format!("activity-text-copy-{shown}-{index}"));
                        row.child(if copy_shown {
                            widgets::copy_shown(id, text, cx)
                        } else {
                            widgets::copy(id, &group, text, cx)
                        })
                    })
                    .child(disclosure_icon(open, muted))
                    .on_press(
                        "chat.fold_text",
                        cx.listener(move |ws, _, _, cx| ws.fold(&id, index, cx)),
                    ),
                ),
        )
        .when(open, |block| {
            // The copy button rides at the top-right of what is in sight of the text, so
            // it is at hand wherever the reading is, not only at the heading.
            let copy = SharedString::from(format!("activity-text-copy-{shown}-{index}"));
            block.child(widgets::unfold(
                SharedString::from(format!("unfold-text-{shown}-{index}")),
                div()
                    .relative()
                    .ml_4()
                    .pl_3()
                    .pr_8()
                    .border_l_1()
                    .border_color(cx.theme().border)
                    .small()
                    .text_color(muted)
                    .child(body(cx))
                    .child(sticky::top_right(
                        widgets::copy_shown(copy, text, cx)
                            .rounded(px(crate::ui::radius::S))
                            .bg(cx.theme().background),
                    )),
            ))
        })
        .when(open && long, |block| {
            block.child(
                fold_foot(
                    SharedString::from(format!("activity-text-foot-{shown}-{index}")),
                    title.to_owned(),
                    cx,
                )
                .on_press(
                    "chat.fold_text",
                    cx.listener(move |ws, _, _, cx| ws.fold(&foot_id, index, cx)),
                ),
            )
        })
}

/// A body that can be selected in part, not only copied whole from its button. Its keys
/// are hidden under `id`, with an eye under the text when it has any; `growing` while
/// the model still writes it.
pub fn selectable(id: String, text: &str, growing: bool, cx: &App) -> AnyElement {
    let (drawn, eye) = keys::plain(&id, text, growing, cx);
    let body = crate::ui::plain_text(SharedString::from(id), drawn);
    match eye {
        None => body.into_any_element(),
        Some(eye) => div()
            .flex()
            .flex_col()
            .items_start()
            .gap_1()
            .child(body)
            .child(eye)
            .into_any_element(),
    }
}

/// Whether item `index` of chat `shown` is the last while a turn runs, so its words may
/// still grow.
pub fn growing(ws: &Workspace, shown: &str, index: usize) -> bool {
    ws.chats
        .get(shown)
        .is_some_and(|chat| chat.working && index + 1 == chat.items.len())
}

pub fn step_muted(cx: &App) -> Hsla {
    let theme = cx.theme();
    theme.foreground.mix_oklab(theme.muted_foreground, 0.16)
}

pub fn disclosure(id: impl Into<ElementId>, open: bool, cx: &App) -> Stateful<Div> {
    let hover = cx.theme().list_hover;
    div()
        .id(id)
        .focusable_row(cx)
        .role(Role::Button)
        .aria_expanded(open)
        .flex()
        .items_center()
        .gap_2()
        .min_h(px(28.))
        .min_w_0()
        .px_2()
        .rounded(px(crate::ui::radius::S))
        .small()
        .text_color(step_muted(cx))
        .cursor_pointer()
        .owns_press()
        .when(open, |row| row.bg(hover))
        .hover(move |row| row.bg(hover))
        .press(hover, cx)
}

/// Whether an unfolded text is long enough that its end is far from its heading.
pub fn long(text: &str) -> bool {
    text.len() > 500 || text.lines().count() > 8
}

/// The heading again under a long unfolded block, so it folds from where the reading
/// ended instead of after a scroll back up to where it began.
pub fn fold_foot(
    id: impl Into<ElementId>,
    title: impl Into<SharedString>,
    cx: &App,
) -> Stateful<Div> {
    disclosure(id, false, cx)
        .aria_label("Fold")
        .child(widgets::icon(IconName::ChevronUp, step_muted(cx)))
        .child(div().min_w_0().truncate().child(title.into()))
}

pub fn disclosure_icon(open: bool, color: Hsla) -> impl IntoElement {
    widgets::icon(
        if open {
            IconName::ChevronDown
        } else {
            IconName::ChevronRight
        },
        color,
    )
}

impl Workspace {
    pub fn fold(&mut self, chat: &str, key: usize, cx: &mut Context<Self>) {
        let unfolded = (chat.to_owned(), key);
        let opening = !self.unfolded.remove(&unfolded);
        if opening {
            self.unfolded.insert(unfolded);
        }
        if key & TURN != 0 {
            self.fold_pressed(chat, key, opening, cx);
        }
        self.measure_again = true;
        self.agent_list.measure_again = true;
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use dusk_protocol::{
        model::ToolCall,
        thread::{Tool, ToolState},
    };

    use super::heading_phrase;

    #[test]
    fn a_heading_says_the_tools_phrase_and_never_the_calls_description() {
        assert_eq!(heading_phrase(None), "Thinking");
        let call = ToolCall {
            id: "a".into(),
            name: "run_command".into(),
            arguments: serde_json::json!({
                "command": "cargo test",
                "description": "Run the cache tests",
            }),
        };
        let tool = Tool::new(&call, ToolState::Running);
        assert_eq!(tool.description.as_deref(), Some("Run the cache tests"));
        assert_eq!(
            heading_phrase(Some(&tool)),
            dusk_protocol::tools::phrase("run_command", "a")
        );
    }
}
