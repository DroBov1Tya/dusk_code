//! The project form: a name, a description to write at length, and a folder typed in
//! or picked with the system's own folder dialog.

use crate::ui::Reported;
use crate::ui::Type;
use dusk_protocol::project::{Project, ProjectRemoval};
use gpui_kit::{
    component::{
        ActiveTheme, IconName,
        button::{Button, ButtonVariants},
        input::{Input, InputState, Textarea, TextareaState},
    },
    *,
};

use super::{Modal, ProjectForm};
use crate::ui::controls::{Fit, Height};
use crate::workspace::Workspace;

pub fn render(form: &ProjectForm, cx: &mut Context<Workspace>) -> Div {
    let muted = cx.theme().muted_foreground;
    let label = |text: &'static str| div().meta().text_color(muted).child(text);
    let mut actions = div().flex().flex_row().gap_2().justify_end().pt_2();
    if let Some(id) = form.id.clone() {
        let archived = id.clone();
        actions = actions.child(
            Button::new("project-remove")
                .fit(Height::Form)
                .ghost()
                .label("Delete project")
                .tooltip("Deletes its chats; the folder stays")
                .on_press(
                    "project.delete",
                    cx.listener(move |ws, _, _, cx| ws.ask_remove_project(&id, cx)),
                ),
        );
        actions = actions.child(
            Button::new("project-archive")
                .fit(Height::Form)
                .ghost()
                .label("Archive project")
                .tooltip("Hides it with its chats; Restore brings them back")
                .on_press(
                    "project.archive",
                    cx.listener(move |ws, _, _, cx| ws.archive_project(&archived, cx)),
                ),
        );
        actions = actions.child(div().flex_1());
    }
    actions = actions
        .child(
            Button::new("project-cancel")
                .fit(Height::Form)
                .ghost()
                .label("Cancel")
                .on_press(
                    "project.cancel",
                    cx.listener(|ws, _, _, cx| ws.close_modal(cx)),
                ),
        )
        .child(
            Button::new("project-save")
                .fit(Height::Form)
                .primary()
                .label("Save")
                .on_press("project.save", cx.listener(|ws, _, _, cx| ws.save_form(cx))),
        );
    div()
        .flex()
        .flex_col()
        .gap_2()
        .p_5()
        .child(label("Name"))
        .child(Input::new(&form.name).fit(Height::Form))
        .child(div().h_2())
        .child(label("Folder"))
        .child(
            div()
                .flex()
                .flex_row()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .child(Input::new(&form.dir).fit(Height::Form)),
                )
                .child(
                    Button::new("project-browse")
                        .fit(Height::Form)
                        .icon(IconName::FolderOpen)
                        .label("Browse")
                        .on_press(
                            "project.browse",
                            cx.listener(|ws, _, window, cx| ws.browse_folder(window, cx)),
                        ),
                ),
        )
        .child(div().h_2())
        .child(label(
            "Description: what the project is, for you and the agents",
        ))
        .child(Textarea::new(&form.description).h(px(120.)))
        .children(form.id.is_some().then(|| variables(form, cx)))
        .child(actions)
}

/// The yes deleting a project asks for: how many chats go, the branches with work that
/// stay, and that the folder stays.
pub fn remove(removal: &ProjectRemoval, cx: &mut Context<Workspace>) -> Div {
    let muted = cx.theme().muted_foreground;
    let question = removal.question();
    let mut lines = question.lines();
    div()
        .flex()
        .flex_col()
        .gap_3()
        .p_5()
        .child(lines.next().unwrap_or_default().to_owned())
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .small()
                .text_color(muted)
                .children(lines.map(|line| div().child(line.to_owned()))),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .justify_end()
                .gap_2()
                .child(
                    Button::new("project-keep")
                        .fit(Height::Form)
                        .ghost()
                        .label("Keep it")
                        .on_press(
                            "project.delete_keep",
                            cx.listener(|ws, _, _, cx| ws.close_modal(cx)),
                        ),
                )
                .child(
                    Button::new("project-delete")
                        .fit(Height::Form)
                        .danger()
                        .label("Delete for good")
                        .on_press(
                            "project.delete_confirm",
                            cx.listener(|ws, _, _, cx| ws.remove_project(cx)),
                        ),
                ),
        )
}

/// The names of the variables the project's commands run with, and a pair of boxes to
/// add one. A value is typed masked and never read back.
fn variables(form: &ProjectForm, cx: &mut Context<Workspace>) -> Div {
    let muted = cx.theme().muted_foreground;
    let mut column = div().flex().flex_col().gap_1().child(div().h_2()).child(
        div()
            .meta()
            .text_color(muted)
            .child("Variables: for the commands that run in this project; values are secret"),
    );
    for (index, name) in form.env.iter().enumerate() {
        let target = name.clone();
        column = column.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .small()
                .child(div().flex_1().child(name.clone()))
                .child(div().text_color(muted).child("••••••"))
                .child(
                    Button::new(("env-remove", index))
                        .fit_square(Height::Inline)
                        .ghost()
                        .icon(IconName::Close)
                        .tooltip("Remove the variable")
                        .on_press(
                            "project.remove_env",
                            cx.listener(move |ws, _, _, cx| ws.remove_env(&target, cx)),
                        ),
                ),
        );
    }
    column.child(
        div()
            .flex()
            .flex_row()
            .gap_2()
            .child(
                div()
                    .w(px(180.))
                    .child(Input::new(&form.env_name).fit(Height::Form)),
            )
            .child(
                div()
                    .flex_1()
                    .child(Input::new(&form.env_value).fit(Height::Form)),
            )
            .child(
                Button::new("env-add")
                    .fit(Height::Form)
                    .label("Set")
                    .on_press(
                        "project.set_env",
                        cx.listener(|ws, _, window, cx| ws.set_env(window, cx)),
                    ),
            ),
    )
}

impl Workspace {
    pub fn open_form(
        &mut self,
        project: Option<Project>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (id, name, description, dir) = match project {
            Some(project) => (
                Some(project.id),
                project.name,
                project.description,
                project.dir.display().to_string(),
            ),
            None => Default::default(),
        };
        let field = |placeholder: &'static str,
                     value: String,
                     window: &mut Window,
                     cx: &mut Context<Self>| {
            cx.new(|cx| {
                let mut state = InputState::new(window, cx).placeholder(placeholder);
                state.set_value(value, window, cx);
                state
            })
        };
        let description = cx.new(|cx| {
            let mut state = TextareaState::new(window, cx).placeholder("Optional");
            state.set_value(description, window, cx);
            state
        });
        let env_name = field("NAME", String::new(), window, cx);
        let env_value = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("value")
                .masked(true)
        });
        let known = id.clone();
        self.modal = Some(Modal::Project(ProjectForm {
            id,
            name: field("My app", name, window, cx),
            description,
            dir: field("/Users/me/code/app", dir, window, cx),
            env: Vec::new(),
            env_name,
            env_value,
        }));
        if let Some(id) = known {
            self.core.call(
                cx,
                move |client| async move { client.projects().env(&id).await },
                |ws, result, cx| match result {
                    Ok(names) => ws.show_env(names, cx),
                    Err(error) => ws.fail(error, cx),
                },
            );
        }
        cx.notify();
    }

    fn show_env(&mut self, names: Vec<String>, cx: &mut Context<Self>) {
        if let Some(Modal::Project(form)) = &mut self.modal {
            form.env = names;
        }
        cx.notify();
    }

    /// Sets the variable in the boxes, then empties them.
    fn set_env(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Modal::Project(form)) = &self.modal else {
            return;
        };
        let Some(id) = form.id.clone() else {
            return;
        };
        let name = form.env_name.read(cx).value().trim().to_owned();
        let value = form.env_value.read(cx).value().to_string();
        for field in [&form.env_name, &form.env_value] {
            field.update(cx, |field, cx| field.set_value("", window, cx));
        }
        self.core.call(
            cx,
            move |client| async move { client.projects().set_env(&id, &name, &value).await },
            |ws, result, cx| match result {
                Ok(names) => ws.show_env(names, cx),
                Err(error) => ws.fail(error, cx),
            },
        );
    }

    fn remove_env(&mut self, name: &str, cx: &mut Context<Self>) {
        let Some(Modal::Project(form)) = &self.modal else {
            return;
        };
        let (Some(id), name) = (form.id.clone(), name.to_owned()) else {
            return;
        };
        self.core.call(
            cx,
            move |client| async move { client.projects().remove_env(&id, &name).await },
            |ws, result, cx| match result {
                Ok(names) => ws.show_env(names, cx),
                Err(error) => ws.fail(error, cx),
            },
        );
    }

    fn browse_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Choose".into()),
        });
        cx.spawn_in(window, async move |ws, cx| {
            let Ok(Ok(Some(paths))) = picked.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let _ = ws.update_in(cx, |ws, window, cx| {
                if let Some(Modal::Project(form)) = &ws.modal {
                    let shown = path.display().to_string();
                    let name_empty = form.name.read(cx).value().is_empty();
                    form.dir
                        .update(cx, |dir, cx| dir.set_value(shown, window, cx));
                    if name_empty && let Some(folder) = path.file_name() {
                        let folder = folder.to_string_lossy().into_owned();
                        form.name
                            .update(cx, |name, cx| name.set_value(folder, window, cx));
                    }
                }
            });
        })
        .detach();
    }

    pub fn save_form(&mut self, cx: &mut Context<Self>) {
        let Some(Modal::Project(form)) = &self.modal else {
            return;
        };
        let id = form.id.clone();
        let added = id.is_none();
        let name = form.name.read(cx).value().to_string();
        let description = form.description.read(cx).value().to_string();
        let dir = dusk_core::app::expand_home(form.dir.read(cx).value().trim());
        self.core.call(
            cx,
            move |client| async move { client.projects().save(id, name, description, dir).await },
            move |ws, result, cx| match result {
                Ok(project) => {
                    ws.drop_modal();
                    ws.project = None;
                    // A new project may sort out of sight: the sidebar shows it.
                    if added {
                        ws.reveal = Some(crate::columns::sidebar::Reveal::new(&project.id));
                    }
                    ws.select_project(Some(&project.id), cx);
                    ws.reload_projects(cx);
                }
                Err(error) => ws.fail(error, cx),
            },
        );
    }

    /// Asks the core what deleting the project takes, then asks the user.
    pub(crate) fn ask_remove_project(&mut self, id: &str, cx: &mut Context<Self>) {
        let id = id.to_owned();
        self.core.call(
            cx,
            {
                let id = id.clone();
                move |client| async move { client.projects().removal(&id).await }
            },
            move |ws, result, cx| match result {
                Ok(removal) => {
                    ws.modal = Some(Modal::RemoveProject { id, removal });
                    cx.notify();
                }
                Err(error) => ws.fail(error, cx),
            },
        );
    }

    fn remove_project(&mut self, cx: &mut Context<Self>) {
        let Some(Modal::RemoveProject { id, .. }) = &self.modal else {
            return;
        };
        let (id, removed) = (id.clone(), id.clone());
        // The chats the window shows of the project, to drop once they are gone.
        let dir = (self.projects.iter())
            .find(|project| project.id == id)
            .map(|project| project.dir.to_string_lossy().into_owned());
        let chats: Vec<String> = (self.threads.iter())
            .filter(|thread| dir.is_some() && thread.project == dir)
            .map(|thread| thread.id.clone())
            .collect();
        self.core.call(
            cx,
            move |client| async move { client.projects().remove(&id).await },
            move |ws, result, cx| match result {
                Ok(()) => {
                    ws.drop_modal();
                    for chat in &chats {
                        ws.forget_chat(chat, cx);
                    }
                    ws.reload_threads(cx);
                    // Files, git and the inspector still show the removed project otherwise.
                    if ws.project.as_deref() == Some(removed.as_str()) {
                        ws.select_project(None, cx);
                    }
                    ws.reload_projects(cx);
                }
                Err(error) => ws.fail(error, cx),
            },
        );
    }
}
