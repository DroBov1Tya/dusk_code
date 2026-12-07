//! Projects: adding and editing one, and its page with git, files and environment.

use super::review::DiffView;
use crate::{
    api,
    state::{View, state},
    ui::{Icon, IconName, Section, confirm, run},
};
use dusk_protocol::project::{
    Check, CheckStage, CheckState, FileDiff, FileEntry, Forge, GitInfo, Project, PullState,
    PullStatus, RepositoryStatus,
};
use leptos::prelude::*;

/// The dialog that adds a project (`Some(None)`) or edits one (`Some(Some(project))`).
#[component]
pub fn ProjectDialog(editing: RwSignal<Option<Option<Project>>>) -> impl IntoView {
    let app = state();
    let dialog = NodeRef::<leptos::html::Dialog>::new();
    let (name, description, dir) = (
        RwSignal::new(String::new()),
        RwSignal::new(String::new()),
        RwSignal::new(String::new()),
    );
    Effect::new(move |_| {
        if let Some(open) = editing.get() {
            name.set(open.as_ref().map(|p| p.name.clone()).unwrap_or_default());
            description.set(
                open.as_ref()
                    .map(|p| p.description.clone())
                    .unwrap_or_default(),
            );
            dir.set(
                open.as_ref()
                    .map(|p| p.dir.display().to_string())
                    .unwrap_or_default(),
            );
        }
    });
    Effect::new(move |_| {
        if let Some(element) = dialog.get()
            && element.is_connected()
            && !element.open()
            && element.show_modal().is_err()
        {
            editing.set(None);
            app.fail("Could not open the project editor.");
        }
    });
    let dismiss = move || {
        if let Some(element) = dialog.get_untracked() {
            element.close();
        }
        editing.set(None);
    };
    let save = move |_| {
        let id = editing.get_untracked().flatten().map(|p| p.id);
        let (n, d, p) = (
            name.get_untracked(),
            description.get_untracked(),
            dir.get_untracked(),
        );
        run(api::save_project(id, n, d, p), move |_| {
            dismiss();
            app.refresh();
        });
    };
    let remove = move |_| {
        let Some(project) = editing.get_untracked().flatten() else {
            return;
        };
        // The core says what goes first: the chats and the branches it keeps.
        let id = project.id;
        let asked = id.clone();
        run(
            async move { api::project_removal(&asked).await },
            move |removal| {
                if confirm(&removal.question()) {
                    run(async move { api::remove_project(&id).await }, move |()| {
                        dismiss();
                        app.refresh();
                    });
                }
            },
        );
    };
    view! {
        <Show when=move || editing.get().is_some()>
            <dialog class="project-dialog" node_ref=dialog aria-labelledby="project-dialog-title"
                on:click=move |_| dismiss()
                on:keydown=move |event| {
                    event.stop_propagation();
                    if event.key() == "Escape" {
                        event.prevent_default();
                        dismiss();
                    }
                }>
                <div class="dialog" on:click=|ev| ev.stop_propagation()>
                    <h3 id="project-dialog-title">{move || if editing.get().flatten().is_some() { "Edit project" } else { "Add a project" }}</h3>
                    <label>"Name"<input autofocus prop:value=move || name.get() on:input=move |ev| name.set(event_target_value(&ev)) /></label>
                    <label>"Folder on the machine running duskcode"
                        <input placeholder="/Users/me/code/app" prop:value=move || dir.get()
                            on:input=move |ev| dir.set(event_target_value(&ev)) /></label>
                    <label>"What it is, for the agents"
                        <textarea rows="3" prop:value=move || description.get()
                            on:input=move |ev| description.set(event_target_value(&ev))></textarea></label>
                    <div class="row-actions">
                        <button class="primary" data-ui="project.save" on:click=save>"Save"</button>
                        <button class="ghost" data-ui="project.cancel" on:click=move |_| dismiss()>"Cancel"</button>
                        <span class="grow"></span>
                        <Show when=move || editing.get().flatten().is_some()>
                            <button class="ghost" title="Hides it with its chats; Restore brings them back" data-ui="project.archive" on:click=move |_| {
                                if let Some(project) = editing.get_untracked().flatten() {
                                    crate::pages::archive::archive_project(project.id, project.name, dismiss);
                                }
                            }>"Archive"</button>
                            <button class="ghost danger" data-ui="project.delete" on:click=remove>"Delete"</button>
                        </Show>
                    </div>
                </div>
            </dialog>
        </Show>
    }
}

#[component]
pub fn ProjectPage(id: String) -> impl IntoView {
    let app = state();
    let Some(project) = app.project_by_id(&id) else {
        return view! { <p class="muted pad">"This project is gone."</p> }.into_any();
    };
    view! {
        <div class="page">
            <h2>{project.name.clone()}</h2>
            <p class="muted">{project.dir.display().to_string()}</p>
            <p>{project.description.clone()}</p>
            <div class="row-actions">
                <button class="primary" data-ui="project.new_chat" on:click={let id = id.clone(); move |_| app.new_chat(Some(id.clone()))}>"New chat here"</button>
            </div>
            <GitSection id=id.clone() dir=project.dir.clone() />
            <FilesSection id=id.clone() />
            <EnvSection id />
        </div>
    }
    .into_any()
}

#[component]
fn GitSection(id: String, dir: std::path::PathBuf) -> impl IntoView {
    let info = RwSignal::new(None::<GitInfo>);
    let diff = RwSignal::new(Vec::<FileDiff>::new());
    // What the last review said instead of a diff, shown in place of it.
    let failed = RwSignal::new(None::<String>);
    let load = {
        let id = id.clone();
        move || {
            let id = id.clone();
            let asked = id.clone();
            run(async move { api::git(&asked).await }, move |git| {
                info.set(Some(git))
            });
            let asked = id.clone();
            run(
                async move { api::repository_status(&asked).await },
                move |status| state().repository.set(Some((id, status))),
            );
        }
    };
    let pulls = {
        let id = id.clone();
        move || {
            state()
                .repository
                .get()
                .filter(|(shown, _)| *shown == id)
                .map(|(_, status)| status)
        }
    };
    load();
    let switch = {
        let (id, load) = (id.clone(), load.clone());
        move |ev| {
            let (id, branch, load) = (id.clone(), event_target_value(&ev), load.clone());
            run(
                async move { api::switch_branch(&id, branch).await },
                move |()| load(),
            );
        }
    };
    let show = {
        let id = id.clone();
        move |path: Option<String>| {
            let id = id.clone();
            failed.set(None);
            leptos::task::spawn_local(async move {
                match api::project_diff(&id, path).await {
                    Ok(files) => diff.set(files),
                    Err(error) => {
                        diff.set(Vec::new());
                        failed.set(Some(error));
                    }
                }
            });
        }
    };
    let show_all = show.clone();
    let reread = load.clone();
    let in_repository = move || info.with(|git| git.as_ref().is_some_and(is_repository));
    view! {
        <Section title="Git">
            {move || info.get().map(|git| {
                if !is_repository(&git) {
                    return inside(&dir, git.repositories.clone(), load.clone()).into_any();
                }
                let current = git.branch.clone();
                let (show, load) = (show.clone(), load.clone());
                // A new repository names its branch before it has one to list.
                let mut branches = git.branches.clone();
                if let Some(current) = &current
                    && !branches.contains(current)
                {
                    branches.insert(0, current.clone());
                }
                view! {
                    <div class="git-bar">
                        <select aria-label="Branch" on:change={let switch = switch.clone(); move |ev| switch(ev)}>
                            {current.is_none().then(|| view! { <option value="" selected disabled>"Detached head"</option> })}
                            {branches.into_iter().map(|b| {
                                let selected = current.as_deref() == Some(b.as_str());
                                view! { <option value=b.clone() selected=selected>{b.clone()}</option> }
                            }).collect_view()}
                        </select>
                        {git.ahead_behind.map(|(a, b)| view! { <span class="muted num">{format!("↑{a} ↓{b}")}</span> })}
                        <span class="grow"></span>
                        <button class="ghost" data-ui="project.refresh" on:click=move |_| load()>"Refresh"</button>
                        <button class="ghost" data-ui="project.review_all" on:click={let show_all = show_all.clone(); move |_| show_all(None)}>"Review all"</button>
                    </div>
                    {git.changes.is_empty().then(|| view! { <p class="muted">"No changes since the last commit."</p> })}
                    <ul class="files">{git.changes.clone().into_iter().map(|change| {
                        let (path, show) = (change.path.clone(), show.clone());
                        view! { <li><button class="file" data-ui="project.open_change" on:click=move |_| show(Some(path.clone()))>{change.path.clone()}</button></li> }
                    }).collect_view()}</ul>
                }.into_any()
            })}
            {move || failed.get().map(|error| view! {
                <div class="error-row" role="alert">
                    <Icon name=IconName::TriangleAlert />
                    <span class="error-text">{error}</span>
                    <button class="ghost" title="Read the repository again" data-ui="project.refresh" on:click={
                        let reread = reread.clone();
                        move |_| { failed.set(None); reread(); }
                    }>"Refresh"</button>
                </div>
            })}
            {move || pulls().filter(|_| in_repository()).map(|status| view! {
                <ul class="pulls">
                    {served_pulls(&status).iter().map(|pull| pull_row(&status.repository, pull)).collect_view()}
                </ul>
                {forge_note(&status)}
            })}
            <DiffView files=diff />
        </Section>
    }
}

/// A repository has a branch, or branches with a detached head; a folder with neither is
/// not one, and a branch choice there would be empty.
fn is_repository(git: &GitInfo) -> bool {
    git.branch.is_some() || !git.branches.is_empty()
}

/// A folder that is not a repository: it says so, and names the repositories right
/// inside it, each to open as a project of its own (added first when it is not one yet).
fn inside<L: Fn() + Clone + 'static>(
    dir: &std::path::Path,
    repositories: Vec<String>,
    load: L,
) -> impl IntoView + use<L> {
    let app = state();
    let rows = repositories
        .into_iter()
        .map(|name| {
            let path = dir.join(&name);
            let shown = path.display().to_string();
            let known = app.projects.with_untracked(|projects| {
                projects
                    .iter()
                    .find(|p| p.dir == path)
                    .map(|p| p.id.clone())
            });
            let label = if known.is_some() {
                "Open"
            } else {
                "Open as project"
            };
            let title = name.clone();
            let open_it = move |_| match known.clone() {
                Some(id) => {
                    app.project.set(Some(id.clone()));
                    open(id);
                }
                None => {
                    let (name, dir) = (name.clone(), path.display().to_string());
                    run(
                        api::save_project(None, name, String::new(), dir),
                        move |project| {
                            let id = project.id.clone();
                            app.projects.update(|projects| projects.push(project));
                            app.refresh();
                            app.project.set(Some(id.clone()));
                            open(id);
                        },
                    );
                }
            };
            view! {
                <li class="repo-row">
                    <Icon name=IconName::GitBranch />
                    <span class="repo-name" title=shown>{title}</span>
                    <button class="ghost" data-ui="project.open_repo" on:click=open_it>{label}</button>
                </li>
            }
        })
        .collect::<Vec<_>>();
    let none = rows.is_empty();
    view! {
        <div class="git-bar">
            <p class="muted grow">"This folder is not a git repository."</p>
            <button class="ghost" data-ui="project.refresh" on:click=move |_| load()>"Refresh"</button>
        </div>
        {(!none).then(|| view! {
            <h4 class="subhead">"Repositories inside"</h4>
            <ul class="repo-rows">{rows}</ul>
        })}
    }
}

/// The pull requests the forge serves; none when none does.
pub fn served_pulls(status: &RepositoryStatus) -> &[PullStatus] {
    status.forge.served().map_or(&[], |served| &served.pulls)
}

/// The quiet line when the forge has no pull requests to show: why the core said, how
/// to sign in (the hint is a command to copy, never run), or that a plugin serves the
/// host. The offer's button comes with the plugins that make one.
fn forge_note(status: &RepositoryStatus) -> impl IntoView + use<> {
    match &status.forge {
        Forge::SignIn(sign_in) => view! {
            <p class="muted">{format!("{}: ", sign_in.host)}<code>{sign_in.hint.clone()}</code></p>
        }
        .into_any(),
        Forge::Unserved { host, .. } => view! {
            <p class="muted">{format!("Pull requests on {host} come from a plugin.")}</p>
        }
        .into_any(),
        forge => {
            let reason = forge
                .served()
                .and_then(|served| served.unavailable.clone())
                .or_else(|| status.unavailable.clone());
            reason
                .map(|reason| view! { <p class="muted">{reason}</p> })
                .into_any()
        }
    }
}

/// A pull request: its state, title, number and lines, and its checks as a dot and a
/// "passed/total" count whose click opens the list of every check, as the desktop app
/// has it. The core gives https links only.
pub fn pull_row(repository: &str, pull: &PullStatus) -> impl IntoView + use<> {
    let (tone, state) = match pull.state {
        PullState::Open => ("tone-success", "open"),
        PullState::Draft => ("tone-neutral", "draft"),
        PullState::Merged => ("tone-accent", "merged"),
        PullState::Closed => ("tone-danger", "closed"),
    };
    let dot = pull.checks.state.map(|checks| match checks {
        CheckState::Passing => "dot on",
        CheckState::Pending => "dot wait running",
        CheckState::Failing => "dot off",
    });
    let said = format!(
        "{} checks: {} passed, {} running, {} failed",
        pull.checks.total, pull.checks.passed, pull.checks.running, pull.checks.failed
    );
    let url = Some(pull.url.clone()).filter(|url| url.starts_with("https://"));
    let open = RwSignal::new(false);
    let count = format!("{}/{}", pull.checks.passed, pull.checks.total);
    let list = pull.checks.list.clone();
    view! {
        <li>
            <span class=format!("tone {tone} pull-state")>{state}</span>
            <a class="pull-title" href=url target="_blank" rel="noopener noreferrer">
                {pull.title.clone()}
            </a>
            <span class="muted">{format!("{repository} #{}", pull.number)}</span>
            <span class="add">{format!("+{}", pull.added)}</span>
            <span class="del">{format!("\u{2212}{}", pull.removed)}</span>
            {dot.map(|dot| view! {
                <span class="pull-checks">
                    <button class="pull-count" title=said.clone() aria-label=said.clone()
                        aria-expanded=move || open.get().to_string()
                        data-ui="project.fold_checks" on:click=move |_| open.update(|o| *o = !*o)>
                        <span class=dot></span><span class="num">{count.clone()}</span>
                    </button>
                    <Show when=move || open.get()>
                        <div class="checks-pop" on:keydown=move |ev| if ev.key() == "Escape" { open.set(false) }>
                            <ul>{list.iter().map(check_row).collect_view()}</ul>
                        </div>
                    </Show>
                </span>
            })}
        </li>
    }
}

/// One check, failed ones first as the core orders them; its page opens in a new tab.
fn check_row(check: &Check) -> impl IntoView + use<> {
    let (tone, word) = match check.stage {
        CheckStage::Failed => ("tone-danger", "failed"),
        CheckStage::Running => ("tone-warning", "running"),
        CheckStage::Queued => ("tone-neutral", "queued"),
        CheckStage::Passed => ("tone-success", "passed"),
        CheckStage::Skipped => ("tone-neutral", "skipped"),
    };
    let url = Some(check.url.clone()).filter(|url| url.starts_with("https://"));
    view! {
        <li>
            <span class=format!("tone {tone}")>{word}</span>
            <a href=url target="_blank" rel="noopener noreferrer">{check.name.clone()}</a>
            <span class="muted">{check.workflow.clone()}</span>
        </li>
    }
}

#[component]
fn FilesSection(id: String) -> impl IntoView {
    view! {
        <Section title="Files">
            <FolderList id path=String::new() />
        </Section>
    }
}

/// One folder of a project, which opens folder by folder.
#[component]
fn FolderList(id: String, path: String) -> impl IntoView {
    let entries = RwSignal::new(Vec::<FileEntry>::new());
    {
        let (id, path) = (id.clone(), path.clone());
        run(async move { api::files(&id, path).await }, move |list| {
            entries.set(list)
        });
    }
    view! {
        <ul class="tree">
            {move || entries.get().into_iter().map(|entry| {
                let name = entry.path.rsplit('/').next().unwrap_or(&entry.path).to_owned();
                if entry.is_dir {
                    let (id, folder) = (id.clone(), entry.path.clone());
                    let open = RwSignal::new(false);
                    view! {
                        <li>
                            <button class="file dir" data-ui="project.fold_folder" on:click=move |_| open.update(|o| *o = !*o)>{format!("{name}/")}</button>
                            <Show when=move || open.get()>
                                <FolderList id=id.clone() path=folder.clone() />
                            </Show>
                        </li>
                    }.into_any()
                } else {
                    view! { <li><span class="file">{name}</span></li> }.into_any()
                }
            }).collect_view()}
        </ul>
    }
}

/// The variables a project's commands get; only their names are ever shown.
#[component]
fn EnvSection(id: String) -> impl IntoView {
    let names = RwSignal::new(Vec::<String>::new());
    let (name, value) = (RwSignal::new(String::new()), RwSignal::new(String::new()));
    {
        let id = id.clone();
        run(async move { api::env_names(&id).await }, move |list| {
            names.set(list)
        });
    }
    let add = {
        let id = id.clone();
        move |_| {
            let (id, n, v) = (id.clone(), name.get_untracked(), value.get_untracked());
            run(async move { api::set_env(&id, n, v).await }, move |list| {
                names.set(list);
                name.set(String::new());
                value.set(String::new());
            });
        }
    };
    view! {
        <Section title="Environment">
            <p class="muted">"Values stay in the core and are never shown here."</p>
            <ul class="files">
                {move || names.get().into_iter().map(|n| {
                    let (id, remove) = (id.clone(), n.clone());
                    view! { <li><code>{n}</code>
                        <button class="icon" aria-label=format!("Remove environment variable {remove}") data-ui="project.remove_env" on:click=move |_| {
                            let (id, remove) = (id.clone(), remove.clone());
                            run(async move { api::remove_env(&id, remove).await }, move |list| names.set(list));
                        }><Icon name=IconName::Close /></button></li> }
                }).collect_view()}
            </ul>
            <div class="row-actions">
                <input placeholder="NAME" prop:value=move || name.get() on:input=move |ev| name.set(event_target_value(&ev)) />
                <input type="password" autocomplete="off" placeholder="value" prop:value=move || value.get()
                    on:input=move |ev| value.set(event_target_value(&ev)) />
                <button class="ghost" data-ui="project.set_env" on:click=add>"Set"</button>
            </div>
        </Section>
    }
}

pub fn open(id: String) {
    state().show(View::Project(id));
}
