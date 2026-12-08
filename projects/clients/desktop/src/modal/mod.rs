//! What opens over the window: the chat search, the project form, the file viewer and
//! the source reader.
//! One at a time; a click on the dimmed backdrop or the close button shuts it.

mod arbiter;
mod chat_menu;
pub mod detail;
mod project;
mod search;
mod subagents;
mod viewers;
mod whats_new;

use crate::ui::Reported;
use subagents::{agent_chat, agents, task_card, team};
use viewers::picture;
pub use viewers::source;
pub use viewers::viewer;

use crate::ui::elevation::{Elevation, Level};
use crate::ui::{Type, motion};
use std::path::PathBuf;

use gpui_kit::{
    component::{
        ActiveTheme, IconName,
        button::{Button, ButtonVariants},
        input::{InputState, TextareaState},
    },
    prelude::FluentBuilder,
    *,
};

use crate::workspace::Workspace;

pub use agent_chat::AgentList;
pub use agents::StepCounts;
pub use chat_menu::{FADE, render as chat_menu};

use crate::pages::customize::plugins::workshop::detail as listing;
use crate::ui::controls::{Fit, Height};
pub use viewer::ViewerContent;

pub enum Modal {
    Search,
    /// The list the interface is chosen from.
    Interface,
    /// The settings' card that connects a provider, opened from the model menu.
    ConnectProvider,
    Project(ProjectForm),
    Viewer {
        path: PathBuf,
        content: ViewerContent,
    },
    Detail(detail::Detail),
    /// A source of the shown chat, opened from the side panel to read.
    Source(source::SourceView),
    DeleteFile {
        path: PathBuf,
    },
    /// Every artifact a tab shows, deleted at once after a yes.
    DeleteFiles {
        paths: Vec<PathBuf>,
    },
    AgentChat {
        agent: String,
        name: String,
    },
    /// The arbiter of one chat; another chat shown meanwhile does not change it.
    Arbiter {
        thread_id: String,
    },
    /// The chat's subagents by role.
    Agents {
        thread_id: String,
    },
    Rename {
        thread_id: String,
        title: Entity<InputState>,
    },
    Delete {
        thread_id: String,
        title: String,
    },
    /// Deleting several entries of the archive for good; asks first.
    DeleteArchived {
        entries: Vec<crate::pages::archive::Entry>,
        /// Each project among them, by name, with what its removal takes and keeps.
        removals: Vec<(String, dusk_protocol::project::ProjectRemoval)>,
    },
    /// Archiving a chat or a project in which something runs; asks first, saying what
    /// stops.
    Archive {
        entry: crate::pages::archive::Entry,
        name: String,
        effect: dusk_protocol::project::ArchiveEffect,
    },
    /// Deleting a project with its chats; asks first, saying what goes.
    RemoveProject {
        id: String,
        removal: dusk_protocol::project::ProjectRemoval,
    },
    /// What the update brought, once after it; `from` is the version left behind.
    WhatsNew {
        from: Option<String>,
    },
    /// A picture over the whole window, to zoom and move; a click beside it closes it.
    Picture {
        image: ImageSource,
        /// Its pixel size, when its bytes were at hand.
        size: Option<(u32, u32)>,
        view: picture::PictureView,
    },
    /// A speech button was pressed with no server connected for it.
    VoiceMissing {
        speech: crate::pages::settings::ai::voice::Speech,
    },
    /// Making or changing a scheduled task.
    Schedule(crate::pages::schedules::editor::Editor),
    /// Removing duskcode from the machine, in steps.
    Uninstall(crate::pages::settings::uninstall::Uninstall),
    /// Forgetting every connected provider, after a yes.
    RemoveProviders,
    /// A push or a discard of the review page, after a yes.
    Git(crate::pages::review::GitConfirm),
    /// Installing or removing a plugin of the store, after a yes.
    Workshop(crate::pages::customize::plugins::Confirm),
    /// A listing of the Workshop as a store page, by its source and name.
    Listing {
        source: String,
        name: String,
    },
    /// A plugin's part that opens as a window.
    Plugin(crate::plugins::Key),
    /// A task of the shown chat's plan, opened from its row.
    TaskCard {
        task_id: String,
    },
    /// Deleting a plan of the shown chat, or its old ones; asks first.
    DeletePlan(crate::columns::inspector::plan::PlanDelete),
    /// Stopping the shown chat's team; asks first.
    StopTeam {
        thread_id: String,
    },
    /// How many members of the shown chat's running team work at once, being changed.
    TeamAtOnce(team::AtOnceForm),
    /// Going back to a message of the chat erases it and all after it; asks first.
    Rollback {
        thread_id: String,
        sequence: u64,
        /// The item the view is cut at.
        at: usize,
        text: String,
    },
}

/// The form that adds a project, or changes the one with `id`.
pub struct ProjectForm {
    pub id: Option<String>,
    pub name: Entity<InputState>,
    pub description: Entity<TextareaState>,
    pub dir: Entity<InputState>,
    /// The names of the project's variables; their values stay in the core.
    pub env: Vec<String>,
    pub env_name: Entity<InputState>,
    pub env_value: Entity<InputState>,
}

/// The window over the page, its shade, and for a moment after it closed the two of them
/// leaving: the shade always, the window itself where `close_modal` kept it.
pub fn render(ws: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) -> Option<Div> {
    if ws.modal.is_some() {
        // A window opened while the last one was leaving takes its place at once.
        ws.modal_leaving = None;
    }
    let shown = motion::linger(
        "modal",
        ws.modal.is_some().then_some(()),
        (motion::OPEN_WINDOW, motion::CLOSE_WINDOW),
        window,
        cx,
    );
    let Some(shown) = shown else {
        ws.modal_leaving = None;
        return None;
    };
    if !shown.leaving {
        return layer(ws, &shown, window, cx);
    }
    let Some(kept) = ws.modal_leaving.take() else {
        return Some(div().absolute().inset_0().child(shade(shown.t)));
    };
    // Drawn as if it were open, for this call only: to the rest of the program it is
    // closed, and `layer` gives a leaving window nothing that can be pressed.
    ws.modal = Some(kept);
    let drawn = layer(ws, &shown, window, cx);
    ws.modal_leaving = ws.modal.take();
    drawn
}

/// The dimmed page behind a window, as much of it as the window is there.
fn shade(t: f32) -> Div {
    div()
        .absolute()
        .inset_0()
        .bg(gpui_kit::black().opacity(0.45 * t))
}

fn layer(
    ws: &mut Workspace,
    shown: &motion::Shown<()>,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) -> Option<Div> {
    let leaving = shown.leaving;
    let (title, width, body) = match ws.modal.as_ref()? {
        Modal::Search => ("Search chats".to_owned(), 640., search::render(ws, cx)),
        Modal::Interface => (
            "Switch interface".to_owned(),
            crate::interface::picker::WIDTH,
            crate::interface::picker::render(ws, cx),
        ),
        Modal::ConnectProvider => (
            "Providers".to_owned(),
            640.,
            div()
                .p_3()
                .child(crate::pages::settings::providers::connect_window(ws, cx)),
        ),
        Modal::Project(form) => (
            if form.id.is_some() {
                "Edit project"
            } else {
                "New project"
            }
            .to_owned(),
            640.,
            project::render(form, cx),
        ),
        Modal::Viewer { path, content } => (
            "File".to_owned(),
            880.,
            viewer::render(path, content, window, cx),
        ),
        Modal::Source(view) => (view.source.name.clone(), 880., source::render(view, cx)),
        Modal::Rename { title, .. } => {
            ("Rename chat".to_owned(), 480., chat_menu::rename(title, cx))
        }
        Modal::Delete { title, .. } => {
            ("Delete chat".to_owned(), 480., chat_menu::delete(title, cx))
        }
        Modal::DeleteArchived { entries, removals } => (
            "Delete from the archive".to_owned(),
            520.,
            crate::pages::archive::delete_dialog(entries, removals, cx),
        ),
        Modal::Archive { name, effect, .. } => (
            "Archive".to_owned(),
            480.,
            crate::pages::archive::archive_dialog(name, effect, cx),
        ),
        Modal::RemoveProject { removal, .. } => (
            "Delete project".to_owned(),
            520.,
            project::remove(removal, cx),
        ),
        Modal::TaskCard { task_id } => (
            task_card::title(ws, task_id).unwrap_or_else(|| "Task".to_owned()),
            560.,
            task_card::render(ws, task_id, cx),
        ),
        Modal::StopTeam { .. } => ("Stop team".to_owned(), 480., team::stop(cx)),
        Modal::DeletePlan(delete) => {
            let title = match delete {
                crate::columns::inspector::plan::PlanDelete::One { .. } => "Delete plan",
                crate::columns::inspector::plan::PlanDelete::Old { .. } => "Delete old plans",
            };
            let body = crate::columns::inspector::plan::confirm(delete, cx);
            (title.to_owned(), 480., body)
        }
        Modal::TeamAtOnce(form) => ("Members at once".to_owned(), 400., team::at_once(form, cx)),
        // It has the whole window, not a panel with a title.
        Modal::Picture { image, size, view } => {
            return Some(picture::render(ws, image, *size, view, window, cx));
        }
        Modal::Uninstall(state) => (
            "Remove duskcode".to_owned(),
            520.,
            crate::pages::settings::uninstall::render(state, cx),
        ),
        Modal::Schedule(editor) => (
            if editor.id.is_some() {
                "Edit task"
            } else {
                "New task"
            }
            .to_owned(),
            600.,
            crate::pages::schedules::editor::render(ws, cx),
        ),
        Modal::WhatsNew { from } => (
            "What's new".to_owned(),
            640.,
            whats_new::render(from.as_deref(), cx),
        ),
        Modal::RemoveProviders => (
            "Remove all providers".to_owned(),
            480.,
            crate::pages::settings::providers::confirm_remove_all(cx),
        ),
        Modal::Git(confirm) => {
            let confirm = confirm.clone();
            (
                "Git".to_owned(),
                480.,
                crate::pages::review::git_confirm(&confirm, cx),
            )
        }
        Modal::VoiceMissing { speech } => (
            "Voice".to_owned(),
            480.,
            crate::pages::settings::ai::voice::missing(*speech, cx),
        ),
        Modal::Workshop(confirm) => {
            let confirm = confirm.clone();
            (
                confirm.title(),
                480.,
                crate::pages::customize::plugins::confirm(
                    &confirm,
                    ws.workshop.review.as_ref(),
                    &ws.confirm_focus,
                    cx,
                ),
            )
        }
        Modal::Listing { source, name } => {
            let (source, name) = (source.clone(), name.clone());
            let width = (window.viewport_size().width.as_f32() - 32.).clamp(320., listing::WIDTH);
            (
                name.clone(),
                width,
                listing::render(
                    ws,
                    &source,
                    &name,
                    (width, window.viewport_size().height.as_f32()),
                    cx,
                ),
            )
        }
        Modal::Rollback { .. } => ("Go back".to_owned(), 480., rollback(cx)),
        Modal::Arbiter { thread_id } => {
            let thread_id = thread_id.clone();
            (
                "Arbiter".to_owned(),
                1040.,
                arbiter::render(ws, &thread_id, cx),
            )
        }
        Modal::Agents { thread_id } => {
            let thread_id = thread_id.clone();
            let width = (window.viewport_size().width.as_f32() - 32.).clamp(220., 860.);
            (
                "Subagents".to_owned(),
                width,
                agents::render(ws, &thread_id, width >= 720., cx),
            )
        }
        Modal::AgentChat { agent, name } => {
            let (agent, name) = (agent.clone(), name.clone());
            let width = (window.viewport_size().width.as_f32() - 32.).clamp(220., 760.);
            (name, width, agent_chat::render(ws, &agent, window, cx))
        }
        Modal::DeleteFiles { paths } => (
            "Delete files".to_owned(),
            480.,
            chat_menu::delete_files(paths.len(), cx),
        ),
        Modal::DeleteFile { path } => (
            "Delete file".to_owned(),
            480.,
            chat_menu::delete_file(path, cx),
        ),
        Modal::Plugin(key) => {
            let key = key.clone();
            let room = crate::plugins::Room {
                width: 640. - 40.,
                height: f32::INFINITY,
            };
            (
                crate::plugins::title(ws, &key),
                640.,
                div().p_5().child(crate::plugins::view(ws, &key, room, cx)),
            )
        }
        Modal::Detail(item) => {
            let item = item.clone();
            (item.title().to_owned(), 720., detail::render(ws, &item, cx))
        }
    };
    // A subagent's chat opens from the list of subagents; Back returns to it.
    let back = matches!(ws.modal, Some(Modal::AgentChat { .. }))
        .then(|| ws.shown.clone())
        .flatten()
        .map(|thread_id| {
            Button::new("modal-back")
                .fit_square(Height::Inline)
                .ghost()
                .icon(IconName::ArrowLeft)
                .tooltip("Back to the subagents")
                .on_press(
                    "modal.back",
                    cx.listener(move |ws, _, _, cx| {
                        ws.modal = Some(Modal::Agents {
                            thread_id: thread_id.clone(),
                        });
                        cx.notify();
                    }),
                )
        });
    let agent_focus = matches!(
        ws.modal,
        Some(Modal::Agents { .. } | Modal::AgentChat { .. } | Modal::Listing { .. })
    )
    .then(|| ws.modal_focus.clone());
    // A listing's gallery steps with Left and Right.
    let gallery = matches!(ws.modal, Some(Modal::Listing { .. }));
    // A subagent's chat scrolls as a list of its own.
    let agent_chat = matches!(ws.modal, Some(Modal::AgentChat { .. }));
    let theme = cx.theme();
    // A press inside is marked rather than stopped: the window's text selection hears
    // presses only after every element, so a stopped one could not start a selection.
    let inside = std::rc::Rc::new(std::cell::Cell::new(false));
    let pressed = inside.clone();
    let panel = div()
        .id("modal-panel")
        // The window itself takes the keys, not its close button: a focused button
        // is drawn as if the pointer were on it.
        .when_some(agent_focus.filter(|_| !leaving), |panel, focus| {
            panel.track_focus(&focus)
        })
        .when(gallery && !leaving, |panel| {
            panel.on_key_down(cx.listener(|ws, event: &KeyDownEvent, _, cx| {
                match event.keystroke.key.as_str() {
                    "left" => ws.gallery_step(-1, cx),
                    "right" => ws.gallery_step(1, cx),
                    _ => {}
                }
            }))
        })
        .w(px(width))
        .max_h(relative(0.86))
        // A subagent's chat is a list that fills its window, so the window has a height
        // of its own; any other window is as tall as what it holds.
        .when(agent_chat, |panel| panel.h(relative(0.86)))
        .flex()
        .flex_col()
        .rounded(px(crate::ui::radius::L))
        .elevation(Level::Floating, cx)
        // Clicks inside stay inside.
        .on_mouse_down(MouseButton::Left, move |_, _, _| pressed.set(true))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .px_5()
                .py_3()
                .border_b_1()
                .border_color(theme.border)
                // A long title is cut short instead of pushing past the panel.
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .children(back)
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(title),
                        ),
                )
                .child(
                    div().flex_none().child(
                        Button::new("modal-close")
                            .fit_square(Height::Inline)
                            .ghost()
                            .icon(IconName::Close)
                            .tooltip("Close")
                            .on_press(
                                "modal.close",
                                cx.listener(|ws, _, window, cx| {
                                    ws.close_modal_from_window(window, cx)
                                }),
                            ),
                    ),
                ),
        )
        .child(
            div()
                .id("modal-body")
                .flex_1()
                .min_h_0()
                .when(agent_chat, |body| body.flex().flex_col())
                .when(!agent_chat, |body| body.overflow_y_scroll())
                .child(body),
        );
    let layer = div()
        .absolute()
        .inset_0()
        .flex()
        .items_start()
        .justify_center()
        .pt(px(72.))
        // The shade comes and goes with the panel instead of falling at once.
        .child(shade(shown.t));
    // A window that is leaving takes no mouse: a click beside it lands on the page.
    let layer = if leaving {
        layer
    } else {
        // Nothing behind takes the mouse, scrolling included.
        layer.occlude().on_mouse_down(
            MouseButton::Left,
            cx.listener(move |ws, _, window, cx| {
                if !inside.replace(false) {
                    ws.close_modal_from_window(window, cx);
                }
            }),
        )
    };
    Some(layer.child(shown.dress(panel, motion::RISE_WINDOW)))
}

impl Workspace {
    pub fn close_modal_from_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(
            self.modal,
            Some(Modal::Agents { .. } | Modal::AgentChat { .. })
        ) {
            self.agents_trigger_focus.focus(window, cx);
        }
        self.close_modal(cx);
    }

    pub fn close_modal(&mut self, cx: &mut Context<Self>) {
        // The app is taking itself away; its last word stays until it closes.
        if self.uninstall_busy() {
            return;
        }
        // A plugin's window that closes tells its plugin.
        if let Some(Modal::Plugin(key)) = &self.modal {
            let key = key.clone();
            self.close_plugin_part(key, cx);
        }
        // The next connection starts from the kinds again.
        if matches!(self.modal, Some(Modal::ConnectProvider)) {
            self.providers_page.forget_connected();
        }
        self.drop_modal();
        self.team_unpick(cx);
        cx.notify();
    }

    /// Takes the window off the page and nothing more. It is kept to be drawn while it
    /// leaves (see `render`), but for a plugin's window, whose view goes with it, and a
    /// picture, which has the whole window and no panel to see off.
    pub fn drop_modal(&mut self) {
        // The models list of a scheduled task goes with its window.
        if self.picker == Some(crate::workspace::Picker::Schedule) {
            self.picker = None;
        }
        match self.modal.take() {
            Some(Modal::Plugin(_) | Modal::Picture { .. }) | None => {}
            kept => self.modal_leaving = kept,
        }
    }
}

/// What going back costs, said before it happens: there is no way to bring it back.
fn rollback(cx: &mut Context<Workspace>) -> Div {
    let muted = cx.theme().muted_foreground;
    div()
        .flex()
        .flex_col()
        .gap_3()
        .p_5()
        .child("Go back to this message?")
        .child(div().small().text_color(muted).child(
            "The message and everything after it are erased from the chat for good. \
             Files the agents wrote stay. The message returns to the box.",
        ))
        .child(
            div()
                .flex()
                .flex_row()
                .justify_end()
                .gap_2()
                .child(
                    Button::new("rollback-cancel")
                        .fit(Height::Form)
                        .ghost()
                        .label("Cancel")
                        .on_press(
                            "chat.rollback_cancel",
                            cx.listener(|ws, _, _, cx| ws.close_modal(cx)),
                        ),
                )
                .child(
                    Button::new("rollback-go")
                        .fit(Height::Form)
                        .danger()
                        .label("Go back")
                        .on_press(
                            "chat.rollback_confirm",
                            cx.listener(|ws, _, _, cx| ws.rollback(cx)),
                        ),
                ),
        )
}
