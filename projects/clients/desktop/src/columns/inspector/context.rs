//! What the shown chat's next request carries, as one bar in colored parts and a row
//! per part: its tokens and its share of the window, then the free space.

use crate::ui::Reported;
use crate::ui::Type;
use dusk_protocol::{
    client::{Answer, Command},
    thread::ContextSection,
};
use gpui_kit::{component::ActiveTheme, *};

use crate::{ui::widgets, workspace::Workspace};

pub fn render(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    let Some(report) = &ws.context else {
        return div().child(widgets::muted("Open a chat to see its context.", cx));
    };
    let theme = cx.theme();
    let (muted, track, foreground) = (theme.muted_foreground, theme.border, theme.foreground);
    // One color per part, the largest first; the rest share a quiet grey. Fixed hues, six
    // apart from each other in every theme, so no two parts look alike whatever the accent.
    let lightness = if theme.is_dark() { 0.66 } else { 0.42 };
    let colors = [0.74, 0.5, 0.4, 0.11, 0.93, 0.6].map(|hue| hsla(hue, 0.6, lightness, 1.));
    // How full the context is comes from the chat's `Tokens`, as the ring beside the box
    // reads it; the report only breaks it into parts. Until the chat told any, the
    // report's own count stands in.
    let (total, limit) = ws
        .shown_chat()
        .and_then(|chat| chat.tokens)
        .filter(|&(_, limit)| limit > 0)
        .unwrap_or((report.total, report.limit));
    let free = limit.saturating_sub(total);
    let share = |tokens: u64| (tokens as f32 / limit.max(1) as f32).min(1.);
    let mut parts: Vec<_> = report.sections.iter().collect();
    parts.sort_by_key(|section| std::cmp::Reverse(section.tokens));
    let color = |index: usize| colors.get(index).copied().unwrap_or(muted.opacity(0.6));
    let mut bar = div()
        .flex()
        .flex_row()
        .h(px(8.))
        .rounded_full()
        .overflow_hidden()
        .bg(track);
    for (index, section) in parts.iter().enumerate() {
        bar = bar.child(
            div()
                .h_full()
                .w(relative(share(section.tokens)))
                .bg(color(index)),
        );
    }
    let row = |swatch: Hsla, name: String, tokens: u64| {
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .small()
            .child(div().size(px(10.)).rounded_sm().bg(swatch))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(foreground.opacity(0.85))
                    .child(name),
            )
            .child(
                div()
                    .w(px(56.))
                    .text_right()
                    .text_color(muted)
                    .child(widgets::short(tokens)),
            )
            .child(
                div()
                    .w(px(48.))
                    .text_right()
                    .child(format!("{:.1}%", share(tokens) * 100.)),
            )
    };
    let mut column = div()
        .flex()
        .flex_col()
        .gap_2()
        .px_4()
        .child(
            div()
                .flex()
                .flex_row()
                .justify_between()
                .child(format!("{:.0}% used", share(total) * 100.))
                .child(div().text_color(muted).child(format!(
                    "{} / {}",
                    widgets::short(total),
                    widgets::short(limit)
                ))),
        )
        .child(bar)
        .children(
            report
                .saved_line()
                .map(|saved| div().text_color(muted).child(saved)),
        );
    for (index, section) in parts.iter().enumerate() {
        let name = section.name.clone();
        let open = ws.context_open.contains(&name);
        column = column.child(
            row(color(index), section.name.clone(), section.tokens)
                .id(("context-part", index))
                .cursor_pointer()
                .on_press(
                    "inspector.fold_context_part",
                    cx.listener(move |ws, _, _, cx| {
                        if !ws.context_open.remove(&name) {
                            ws.context_open.insert(name.clone());
                        }
                        cx.notify();
                    }),
                ),
        );
        if open {
            column = column.child(items(section, muted, cx));
        }
    }
    column.child(row(track, "Free space".to_owned(), free))
}

/// What a part is made of, largest first; skills and MCP tools also say how often
/// they were used, here and in every chat.
fn items(section: &ContextSection, muted: Hsla, cx: &App) -> Div {
    let mut list = div().flex().flex_col().gap_1().pl_5().pb_1().meta();
    if section.items.is_empty() {
        return list.child(div().text_color(muted).child("nothing"));
    }
    for (name, tokens) in &section.items {
        let uses = section
            .details
            .iter()
            .find(|detail| &detail.name == name)
            .map(|detail| {
                format!(
                    "used {} here, {} in all",
                    detail.uses_in_chat, detail.uses_total
                )
            });
        list = list.child(
            div()
                .flex()
                .flex_row()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .child(div().truncate().child(name.clone()))
                        .children(uses.map(|uses| div().text_color(muted).child(uses))),
                )
                .child(
                    div()
                        .text_color(cx.theme().muted_foreground)
                        .child(widgets::short(*tokens)),
                ),
        );
    }
    list
}

/// Whether a report is on its way, so the counts of a busy turn ask for one at a time.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum ContextLoad {
    #[default]
    Idle,
    Loading,
    /// The thread counted again meanwhile: the report on its way is already old.
    Stale,
}

impl Workspace {
    pub fn load_context(&mut self, cx: &mut Context<Self>) {
        let Some(thread_id) = self.shown.clone() else {
            return;
        };
        if self.context_load != ContextLoad::Idle {
            self.context_load = ContextLoad::Stale;
            return;
        }
        self.context_load = ContextLoad::Loading;
        self.context_asked_at = Some(std::time::Instant::now());
        let asked = thread_id.clone();
        self.core.call(
            cx,
            move |client| async move {
                let thread_id = Some(thread_id);
                client.command(Command::Context { thread_id }).await
            },
            move |ws, result, cx| {
                let stale = ws.context_load == ContextLoad::Stale;
                ws.context_load = ContextLoad::Idle;
                // Another chat is shown by now, or the thread counted again: ask anew.
                if stale || ws.shown.as_deref() != Some(asked.as_str()) {
                    return ws.load_context(cx);
                }
                match result {
                    Ok(Answer::Context(report)) => {
                        // A chat that told no `Tokens` yet takes the report's count, so
                        // the ring shows what the Overview does; later events stand over it.
                        if let Some(chat) = ws.chats.get_mut(&asked) {
                            chat.context_report(&report);
                        }
                        ws.context = Some(report);
                        cx.notify();
                    }
                    Ok(_) => {}
                    Err(error) => ws.fail(error, cx),
                }
            },
        );
    }

    /// The shown thread counted its context again (`Tokens`): the open Overview asks for
    /// the parts anew, at most once every `RECOUNT`; how full it is it reads from the
    /// chat, live. A running call tells its count every second, and the parts change
    /// slowly, so asking each time would only load the core. The last count of a burst
    /// is asked for once the spacing is over, so the parts settle on it.
    pub fn context_counted(&mut self, thread_id: &str, cx: &mut Context<Self>) {
        if !self.overview_open() || self.shown.as_deref() != Some(thread_id) || self.context_due {
            return;
        }
        let since = self.context_asked_at.map_or(RECOUNT, |at| at.elapsed());
        let Some(wait) = RECOUNT.checked_sub(since).filter(|wait| !wait.is_zero()) else {
            return self.load_context(cx);
        };
        self.context_due = true;
        cx.spawn(async move |ws, cx| {
            cx.background_executor().timer(wait).await;
            let _ = ws.update(cx, |ws, cx| {
                ws.context_due = false;
                if ws.overview_open() {
                    ws.load_context(cx);
                }
            });
        })
        .detach();
    }
}

/// The least time between two asks for the context's parts while a chat counts.
const RECOUNT: std::time::Duration = std::time::Duration::from_secs(3);
