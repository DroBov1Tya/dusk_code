//! Everything the shown chat runs in the background: its background commands and its
//! subagents, those at work first with a live clock and a stop, then a quiet line of how
//! many finished and failed that unfolds to the finished ones. A command's row unfolds in
//! place to the whole command and what it printed; an agent's opens its chat.

use crate::ui::Reported;
use crate::ui::Type;
use gpui_kit::{
    component::{
        ActiveTheme, Icon, IconName,
        button::{Button, ButtonVariants},
    },
    *,
};

use crate::{
    ui::{
        controls::{Fit, Height},
        widgets,
    },
    workspace::{Right, Workspace},
};
use dusk_protocol::thread::{Background, BackgroundTask, JobInfo, TaskEnd, TaskKind};

/// Lines of an unfolded job's output the column shows: the end, where a failure is.
const OUTPUT_LINES: usize = 40;
/// Finished tasks the unfolded summary lists, newest first.
const FINISHED_SHOWN: usize = 50;

/// The shown chat's background tasks.
pub fn background(ws: &Workspace) -> Background {
    let agents = ws.shown_chat().map(|chat| chat.agents.values());
    Background::gather(&ws.jobs, agents.into_iter().flatten())
}

pub fn render(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    let tasks = background(ws);
    let theme = cx.theme();
    let (muted, danger) = (theme.muted_foreground, theme.danger);
    let now = dusk_protocol::system::now_ms();
    let mut column = div().flex().flex_col();
    if tasks.running.is_empty() {
        column = column.child(widgets::muted("Nothing runs in the background.", cx));
    } else {
        // The clocks of what runs tick each second.
        column = column.child(crate::pages::chat::activity::second_tick());
    }
    for task in &tasks.running {
        column = task_rows(column, ws, task, now, cx);
    }
    if tasks.finished.is_empty() {
        return column;
    }
    let all = ws.unfolded_modules.contains(&Right::Jobs);
    let failed = tasks.failed();
    let done = tasks.finished.len();
    column = column.child(
        widgets::row("background-finished", false, cx)
            .text_color(muted)
            .child(widgets::icon(
                if all {
                    IconName::ChevronDown
                } else {
                    IconName::ChevronRight
                },
                muted,
            ))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .small()
                    .truncate()
                    .child(format!("{done} finished")),
            )
            .children((failed > 0).then(|| {
                div()
                    .small()
                    .text_color(danger)
                    .child(format!("{failed} failed"))
            }))
            .on_press(
                "inspector.background_finished",
                cx.listener(|ws, _, _, cx| {
                    if !ws.unfolded_modules.remove(&Right::Jobs) {
                        ws.unfolded_modules.insert(Right::Jobs);
                    }
                    cx.notify();
                }),
            ),
    );
    if all {
        let mut finished = div().flex().flex_col();
        for task in tasks.finished.iter().take(FINISHED_SHOWN) {
            finished = task_rows(finished, ws, task, now, cx);
        }
        column = column.child(widgets::unfold("background-finished-list", finished));
    }
    column
}

/// A task's row, and under a command's row, when it is unfolded, the command and what it
/// printed.
fn task_rows(
    column: Div,
    ws: &Workspace,
    task: &BackgroundTask,
    now: i64,
    cx: &mut Context<Workspace>,
) -> Div {
    let theme = cx.theme();
    let (muted, danger) = (theme.muted_foreground, theme.danger);
    let open = match task.kind {
        TaskKind::Command => ws.job_open.as_ref().filter(|(open, _)| *open == task.id),
        _ => None,
    };
    let icon: Icon = match task.kind {
        TaskKind::Command => IconName::SquareTerminal.into(),
        TaskKind::Agent => IconName::Bot.into(),
        TaskKind::Member => IconName::Map.into(),
    };
    let took = dusk_protocol::thread::duration_words(task.run_ms(now));
    let (state, color) = match task.end {
        TaskEnd::Running | TaskEnd::Done => (took, muted),
        TaskEnd::Failed => (format!("failed \u{00B7} {took}"), danger),
        TaskEnd::Stopped => (format!("stopped \u{00B7} {took}"), muted),
    };
    let stop = task.stoppable.then(|| {
        let (id, kind) = (task.id.clone(), task.kind);
        Button::new(SharedString::from(format!("background-stop-{}", task.id)))
            .fit_square(Height::Compact)
            .ghost()
            .icon(IconName::Square)
            .tooltip(match kind {
                TaskKind::Command => "Stop the command; the agent is told it was cancelled",
                _ => "Stop this agent",
            })
            .on_press(
                "inspector.background_stop",
                cx.listener(move |ws, _, _, cx| {
                    cx.stop_propagation();
                    match kind {
                        TaskKind::Command => ws.stop_job(&id, cx),
                        _ => ws.stop_agent(&id, cx),
                    }
                }),
            )
    });
    let (id, kind) = (task.id.clone(), task.kind);
    let row = widgets::row(
        SharedString::from(format!("background-{}", task.id)),
        open.is_some(),
        cx,
    )
    .child(widgets::icon(
        icon,
        if task.end == TaskEnd::Failed {
            danger
        } else {
            muted
        },
    ))
    .child(
        div()
            .flex_1()
            .min_w_0()
            .small()
            .truncate()
            .child(task.name.clone()),
    )
    .child(
        div()
            .flex_none()
            .meta()
            .text_color(color)
            .font_features(crate::pages::chat::working::tabular())
            .child(state),
    )
    .children(stop)
    .on_press(
        "inspector.background_open",
        cx.listener(move |ws, _, _, cx| match kind {
            TaskKind::Command => ws.toggle_job(&id, cx),
            _ => ws.open_agent_chat(&id, cx),
        }),
    );
    let column = column.child(row);
    match (open, ws.jobs.iter().find(|job| job.job_id == task.id)) {
        (Some((_, output)), Some(job)) => column.child(detail(job, output.as_deref(), cx)),
        _ => column,
    }
}

/// An unfolded job under its row: its whole command and the end of what it printed.
fn detail(job: &JobInfo, output: Option<&str>, cx: &mut Context<Workspace>) -> Div {
    let theme = cx.theme();
    let (muted, surface) = (theme.muted_foreground, theme.muted);
    let mono = crate::ui::theme::prefs(cx)
        .mono_font
        .clone()
        .unwrap_or_else(|| "Menlo".to_owned());
    let block = |name: &'static str, title: String, shown: &str, whole: &str| {
        let group = SharedString::from(format!("job-{name}"));
        div()
            .group(group.clone())
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(div().meta().text_color(muted).child(title))
                    .child(widgets::copy(
                        SharedString::from(format!("job-copy-{name}")),
                        &group,
                        whole,
                        cx,
                    )),
            )
            .child(
                div()
                    .p_2()
                    .rounded(px(crate::ui::radius::S))
                    .bg(surface)
                    .meta()
                    .font_family(mono.clone())
                    .child(shown.to_owned()),
            )
    };
    let foreign = (job.running && !job.stoppable).then(|| {
        div()
            .meta()
            .text_color(muted)
            .child("Another duskcode runs it, so it is stopped from there.")
    });
    let mut column = div()
        .flex()
        .flex_col()
        .gap_2()
        .px_2()
        .pt_1()
        .pb_3()
        .children(foreign)
        .child(block(
            "command",
            "Command".to_owned(),
            &job.command,
            &job.command,
        ));
    column = match output.map(str::trim_end) {
        Some(output) if !output.trim().is_empty() => {
            let lines: Vec<&str> = output.lines().collect();
            let skip = lines.len().saturating_sub(OUTPUT_LINES);
            let title = match (job.running, skip) {
                (true, 0) => "Output so far".to_owned(),
                (false, 0) => "Output".to_owned(),
                (_, skip) => format!(
                    "Output, last {OUTPUT_LINES} lines of {}",
                    skip + OUTPUT_LINES
                ),
            };
            column.child(block("output", title, &lines[skip..].join("\n"), output))
        }
        Some(_) => column.child(
            div()
                .meta()
                .text_color(muted)
                .child("It printed nothing yet."),
        ),
        None => column.child(widgets::muted("Reading its output...", cx)),
    };
    column
}

impl Workspace {
    /// Unfolds a job, or folds the one unfolded, and keeps an unfolded job current: the
    /// clock every second, the job and its output with it.
    pub fn toggle_job(&mut self, job_id: &str, cx: &mut Context<Self>) {
        if self
            .job_open
            .as_ref()
            .is_some_and(|(open, _)| open == job_id)
        {
            self.job_open = None;
            cx.notify();
            return;
        }
        self.job_open = Some((job_id.to_owned(), None));
        cx.notify();
        let watched = job_id.to_owned();
        cx.spawn(async move |this, cx| {
            loop {
                let open = this.update(cx, |ws, cx| {
                    let open = ws.job_open.as_ref().is_some_and(|(id, _)| *id == watched);
                    if open {
                        ws.read_job(&watched, cx);
                    }
                    open
                });
                if !matches!(open, Ok(true)) {
                    return;
                }
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(1))
                    .await;
            }
        })
        .detach();
    }

    fn read_job(&mut self, job_id: &str, cx: &mut Context<Self>) {
        let Some(thread_id) = self.shown.clone() else {
            return;
        };
        // A job that ended is read once more for its last lines, then left alone.
        let running = self
            .jobs
            .iter()
            .any(|job| job.job_id == job_id && job.running);
        let read = matches!(&self.job_open, Some((_, output)) if output.is_some());
        if read && !running {
            return;
        }
        let asked = job_id.to_owned();
        self.core.call(
            cx,
            move |client| async move {
                let work = client.work();
                let output = work.job_output(&thread_id, &asked).await?;
                let jobs = work.jobs(&thread_id).await?;
                anyhow::Ok((thread_id, asked, output, jobs))
            },
            |ws, result, cx| {
                let Ok((thread_id, asked, read, jobs)) = result else {
                    return;
                };
                if ws.shown.as_deref() != Some(thread_id.as_str()) {
                    return;
                }
                ws.jobs = jobs;
                if let Some((job_id, output)) = &mut ws.job_open
                    && *job_id == asked
                {
                    *output = Some(read);
                }
                cx.notify();
            },
        );
    }

    pub fn load_jobs(&mut self, cx: &mut Context<Self>) {
        let Some(thread_id) = self.shown.clone() else {
            return;
        };
        self.core.call(
            cx,
            move |client| async move {
                let jobs = client.work().jobs(&thread_id).await?;
                anyhow::Ok((thread_id, jobs))
            },
            |ws, result, cx| match result {
                // An answer for a chat left meanwhile is not this chat's.
                Ok((thread_id, jobs)) => {
                    if ws.shown.as_deref() == Some(thread_id.as_str()) {
                        ws.jobs = jobs;
                        cx.notify();
                    }
                }
                Err(error) => ws.fail(error, cx),
            },
        );
    }

    pub fn stop_job(&mut self, job_id: &str, cx: &mut Context<Self>) {
        let Some(thread_id) = self.shown.clone() else {
            return;
        };
        let job_id = job_id.to_owned();
        self.core.call(
            cx,
            move |client| async move { client.work().stop_job(&thread_id, &job_id).await },
            |ws, result, cx| match result {
                Ok(_) => ws.load_jobs(cx),
                Err(error) => ws.fail(error, cx),
            },
        );
    }
}
