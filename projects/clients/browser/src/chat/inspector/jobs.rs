//! The Background tab: everything the chat runs in the background, its commands and its
//! subagents, those at work first with a live clock and a stop, then a quiet line of how
//! many finished and failed that unfolds to the finished ones. A command's line unfolds
//! in place to the whole command and what it printed; an agent's opens its chat.

use crate::{api, chat::data::now_ms, state::state, ui::run};
use dusk_protocol::thread::{
    Background, BackgroundTask, JobInfo, TaskEnd, TaskKind, duration_words,
};
use leptos::prelude::*;

/// Finished tasks the unfolded line lists, newest first.
const FINISHED_SHOWN: usize = 50;

#[component]
pub fn BackgroundTab(id: String) -> impl IntoView {
    let app = state();
    let jobs = RwSignal::new(Vec::<JobInfo>::new());
    // The unfolded job and what it printed, once read.
    let open = RwSignal::new(None::<(String, Option<String>)>);
    let all = RwSignal::new(false);
    // The clocks are read once a second, and not at all while the page is hidden.
    let now = RwSignal::new(now_ms());
    let handle = set_interval_with_handle(
        move || {
            let hidden = web_sys::window()
                .and_then(|w| w.document())
                .is_some_and(|d| d.hidden());
            if !hidden {
                now.set(now_ms());
            }
        },
        std::time::Duration::from_secs(1),
    )
    .ok();
    on_cleanup(move || {
        if let Some(handle) = handle {
            handle.clear();
        }
    });
    let thread = id.clone();
    let reload = move || {
        let thread = thread.clone();
        run(async move { api::jobs(&thread).await }, move |list| {
            jobs.set(list)
        });
    };
    reload();
    let thread = id.clone();
    let tasks = Memo::new(move |_| {
        let chat = app.chat(&thread);
        jobs.with(|jobs| match chat {
            Some(chat) => chat.with(|c| Background::gather(jobs, c.agents.values())),
            None => Background::gather(jobs, []),
        })
    });
    let read = {
        let thread = id.clone();
        move |job_id: String| {
            let thread = thread.clone();
            run(
                async move { api::job_output(&thread, &job_id).await.map(|t| (job_id, t)) },
                move |(job_id, text)| {
                    open.update(|open| {
                        if let Some((shown, output)) = open
                            && *shown == job_id
                        {
                            *output = Some(text);
                        }
                    })
                },
            );
        }
    };
    let row = {
        let (id, reload, read) = (id.clone(), reload.clone(), read.clone());
        move |task: BackgroundTask| {
            let (thread, reload, read) = (id.clone(), reload.clone(), read.clone());
            let shown = task.id.clone();
            let unfolded =
                move || open.with(|open| open.as_ref().is_some_and(|(id, _)| *id == shown));
            let job =
                jobs.with_untracked(|jobs| jobs.iter().find(|job| job.job_id == task.id).cloned());
            let (toggle, kind, stop_id, stop_thread) =
                (task.id.clone(), task.kind, task.id.clone(), thread.clone());
            let clock = {
                let task = task.clone();
                move || state_words(&task, now.get())
            };
            view! {
                <div class="job" class:open=unfolded.clone()>
                    <button class="job-row" title=job.as_ref().map(|job| job.command.clone()) data-ui="inspector.open_task" on:click=move |_| match kind {
                        TaskKind::Command => {
                            if open.with_untracked(|open| open.as_ref().is_some_and(|(id, _)| *id == toggle)) {
                                open.set(None);
                            } else {
                                open.set(Some((toggle.clone(), None)));
                                read(toggle.clone());
                            }
                        }
                        _ => app.subagent.set(Some((thread.clone(), toggle.clone()))),
                    }>
                        <span class=format!("job-dot {}", tone(&task))></span>
                        <span class="job-kind muted">{kind_word(kind)}</span>
                        <span class="job-name">{task.name.clone()}</span>
                        <span class="muted job-state" class:bad=task.end == TaskEnd::Failed>{clock}</span>
                    </button>
                    {task.stoppable.then(|| view! {
                        <button class="ghost danger job-stop" data-ui="inspector.stop_task" on:click=move |_| {
                            let (thread, task_id, reload) = (stop_thread.clone(), stop_id.clone(), reload.clone());
                            match kind {
                                TaskKind::Command => run(async move { api::stop_job(&thread, &task_id).await }, move |_| reload()),
                                _ => run(async move { api::stop_agent(&task_id).await }, |()| ()),
                            }
                        }>"Stop"</button>
                    })}
                    {job.map(|job| {
                        let output = {
                            let shown = job.job_id.clone();
                            move || open.with(|open| match open {
                                Some((id, output)) if *id == shown => output.clone(),
                                _ => None,
                            })
                        };
                        view! {
                            <Show when=unfolded.clone()>
                                <div class="job-detail">
                                    <div class="muted">"Command"</div>
                                    <pre class="tool-out">{job.command.clone()}</pre>
                                    {let output = output.clone(); move || match output() {
                                        None => view! { <div class="muted">"Reading its output..."</div> }.into_any(),
                                        Some(text) if text.trim().is_empty() => view! { <div class="muted">"It printed nothing yet."</div> }.into_any(),
                                        Some(text) => view! {
                                            <div class="muted">"Output"</div>
                                            <pre class="tool-out"><crate::chat::keys::KeyedText text=text.trim_end().to_owned() /></pre>
                                        }.into_any(),
                                    }}
                                </div>
                            </Show>
                        }
                    })}
                </div>
            }
        }
    };
    let finished_row = row.clone();
    view! {
        <div class="jobs">
            <button class="ghost" data-ui="inspector.refresh_jobs" on:click={let reload = reload.clone(); let read = read.clone(); move |_| {
                reload();
                if let Some((job_id, _)) = open.get_untracked() { read(job_id) }
            }}>"Refresh"</button>
            <Show when=move || tasks.with(|t| !t.running.is_empty()) fallback=|| view! { <p class="muted">"Nothing runs in the background."</p> }>
                {let row = row.clone(); move || tasks.get().running.into_iter().map(row.clone()).collect_view()}
            </Show>
            {move || {
                let tasks = tasks.get();
                let failed = tasks.failed();
                (!tasks.finished.is_empty()).then(|| view! {
                    <button class="job-row background-finished" aria-expanded=move || if all.get() { "true" } else { "false" } data-ui="inspector.background_finished" on:click=move |_| all.update(|all| *all = !*all)>
                        <span class="job-name muted">{format!("{} finished", tasks.finished.len())}</span>
                        {(failed > 0).then(|| view! { <span class="job-state bad">{format!("{failed} failed")}</span> })}
                    </button>
                })
            }}
            <Show when=move || all.get()>
                {let row = finished_row.clone(); move || tasks.get().finished.into_iter().take(FINISHED_SHOWN).map(row.clone()).collect_view()}
            </Show>
        </div>
    }
}

/// The dot's color class: done, failed, running, or neither.
fn tone(task: &BackgroundTask) -> &'static str {
    match task.end {
        TaskEnd::Running => "running",
        TaskEnd::Done => "good",
        TaskEnd::Failed => "bad",
        TaskEnd::Stopped => "",
    }
}

fn kind_word(kind: TaskKind) -> &'static str {
    match kind {
        TaskKind::Command => "cmd",
        TaskKind::Agent => "agent",
        TaskKind::Member => "team",
    }
}

/// How long it runs, or ran; how it ended beside that when it did not end well.
fn state_words(task: &BackgroundTask, now: i64) -> String {
    let took = duration_words(task.run_ms(now));
    match task.end {
        TaskEnd::Running | TaskEnd::Done => took,
        end => format!("{} \u{00B7} {took}", end.word()),
    }
}
