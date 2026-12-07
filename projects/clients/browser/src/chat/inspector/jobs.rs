//! The Jobs tab: the chat's background jobs, one line each by name. A line unfolds in
//! place to the whole command and what it printed.

use crate::{api, chat::data::now_ms, ui::run};
use dusk_protocol::thread::{JobInfo, duration_words};
use leptos::prelude::*;

#[component]
pub fn JobsTab(id: String) -> impl IntoView {
    let jobs = RwSignal::new(Vec::<JobInfo>::new());
    // The unfolded job and what it printed, once read.
    let open = RwSignal::new(None::<(String, Option<String>)>);
    let thread = id.clone();
    let reload = move || {
        let thread = thread.clone();
        run(async move { api::jobs(&thread).await }, move |list| {
            jobs.set(list)
        });
    };
    reload();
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
    view! {
        <div class="jobs">
            <button class="ghost" data-ui="inspector.refresh_jobs" on:click={let reload = reload.clone(); let read = read.clone(); move |_| {
                reload();
                if let Some((job_id, _)) = open.get_untracked() { read(job_id) }
            }}>"Refresh"</button>
            <Show when=move || !jobs.get().is_empty() fallback=|| view! { <p class="muted">"No background jobs."</p> }>
                {let id = id.clone(); let reload = reload.clone(); let read = read.clone(); move || jobs.get().into_iter().map(|job| {
                    let (stop_thread, stop_job, reload) = (id.clone(), job.job_id.clone(), reload.clone());
                    let (toggle, read) = (job.job_id.clone(), read.clone());
                    let shown = job.job_id.clone();
                    let unfolded = move || open.with(|open| open.as_ref().is_some_and(|(id, _)| *id == shown));
                    let command = job.command.clone();
                    let output = {
                        let shown = job.job_id.clone();
                        move || open.with(|open| match open {
                            Some((id, output)) if *id == shown => output.clone(),
                            _ => None,
                        })
                    };
                    view! {
                        <div class="job" class:open=unfolded.clone()>
                            <button class="job-row" title=job.command.clone() data-ui="inspector.fold_job" on:click=move |_| {
                                if open.with_untracked(|open| open.as_ref().is_some_and(|(id, _)| *id == toggle)) {
                                    open.set(None);
                                } else {
                                    open.set(Some((toggle.clone(), None)));
                                    read(toggle.clone());
                                }
                            }>
                                <span class=format!("job-dot {}", tone(&job))></span>
                                <span class="job-name">{job.name.clone()}</span>
                                <span class="muted job-state">{state(&job)}</span>
                            </button>
                            {job.stoppable.then(|| view! {
                                <button class="ghost danger job-stop" data-ui="inspector.stop_job" on:click=move |_| {
                                    let (thread, job_id, reload) = (stop_thread.clone(), stop_job.clone(), reload.clone());
                                    run(async move { api::stop_job(&thread, &job_id).await }, move |_| reload());
                                }>"Stop"</button>
                            })}
                            <Show when=unfolded.clone()>
                                <div class="job-detail">
                                    <div class="muted">"Command"</div>
                                    <pre class="tool-out">{command.clone()}</pre>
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
                        </div>
                    }
                }).collect_view()}
            </Show>
        </div>
    }
}

/// The dot's color class: done, failed, running, or neither.
fn tone(job: &JobInfo) -> &'static str {
    match job.status.as_str() {
        "completed" => "good",
        "failed" | "timed_out" => "bad",
        _ if job.running => "running",
        _ => "",
    }
}

/// How long it runs while it runs or after it ended well; how it ended otherwise.
fn state(job: &JobInfo) -> String {
    if job.running || job.status == "completed" {
        let end = job.finished_at.unwrap_or_else(now_ms);
        return duration_words((end - job.started_at).max(0));
    }
    job.status.replace('_', " ")
}
