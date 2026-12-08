//! The shown chat's background jobs, one line each by name, with a stop for those this
//! run owns. A line unfolds in place to the whole command and what it printed.

use crate::ui::Reported;
use crate::ui::Type;
use crate::ui::press::Press;
use gpui_kit::{
    component::{
        ActiveTheme, Sizable,
        button::{Button, ButtonVariants},
    },
    prelude::FluentBuilder,
    *,
};

use crate::ui::looping::Loop;
use crate::{ui::widgets, workspace::Workspace};
use dusk_protocol::thread::JobInfo;

/// Lines of an unfolded job's output the column shows: the end, where a failure is.
const OUTPUT_LINES: usize = 40;

pub fn render(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    if ws.jobs.is_empty() {
        return div().child(widgets::muted("No background jobs in this chat.", cx));
    }
    let theme = cx.theme();
    let (muted, hover, surface) = (theme.muted_foreground, theme.list_hover, theme.muted);
    let mut column = div().flex().flex_col().gap_0p5().p_2();
    for job in &ws.jobs {
        let id = job.job_id.clone();
        let open = ws.job_open.as_ref().filter(|(open, _)| *open == job.job_id);
        let stop = (job.running && job.stoppable).then(|| {
            Button::new(SharedString::from(format!("stop-{id}")))
                .danger()
                .xsmall()
                .label("Stop")
                .tooltip("Stops the command; the agent is told it was cancelled")
                .on_press(
                    "inspector.stop_job",
                    cx.listener(move |ws, _, _, cx| {
                        cx.stop_propagation();
                        ws.stop_job(&id, cx);
                    }),
                )
        });
        let toggle = job.job_id.clone();
        let row = div()
            .id(SharedString::from(format!("job-{}", job.job_id)))
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .px_2()
            .py_1()
            .rounded(px(crate::ui::radius::S))
            .when(open.is_some(), |row| row.bg(surface))
            .cursor_pointer()
            .hover(move |row| row.bg(hover))
            .press(hover, cx)
            .on_press(
                "inspector.fold_job",
                cx.listener(move |ws, _, _, cx| ws.toggle_job(&toggle, cx)),
            )
            .child(dot(job, cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .small()
                    .truncate()
                    .child(job.name.clone()),
            )
            .child(div().meta().text_color(muted).child(state(job)))
            .children(stop);
        column = column.child(row);
        if let Some((_, output)) = open {
            column = column.child(detail(job, output.as_deref(), cx));
        }
    }
    column
}

/// Green done, red failed, the accent breathing while it runs, grey otherwise.
fn dot(job: &JobInfo, cx: &Context<Workspace>) -> AnyElement {
    let theme = cx.theme();
    let color = match job.status.as_str() {
        "completed" => theme.success,
        "failed" | "timed_out" => theme.danger,
        _ if job.running => theme.primary,
        _ => theme.muted_foreground,
    };
    let dot = div().flex_none().size_1p5().rounded_full().bg(color);
    if job.running {
        dot.looping(std::time::Duration::from_millis(1400), |dot, phase| {
            dot.opacity(0.35 + 0.65 * (phase * std::f32::consts::TAU).cos().abs())
        })
        .breathing()
        .into_any_element()
    } else {
        dot.into_any_element()
    }
}

/// How long it runs while it runs or after it ended well; how it ended otherwise.
fn state(job: &JobInfo) -> String {
    match job.status.as_str() {
        "completed" => ran(job),
        _ if job.running => ran(job),
        status => status.replace('_', " "),
    }
}

/// How long a job runs, or ran.
fn ran(job: &JobInfo) -> String {
    let end = job
        .finished_at
        .unwrap_or_else(dusk_protocol::system::now_ms);
    dusk_protocol::thread::duration_words((end - job.started_at).max(0))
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

    fn stop_job(&mut self, job_id: &str, cx: &mut Context<Self>) {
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
