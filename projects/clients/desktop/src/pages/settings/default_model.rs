//! What new chats start with, on the LLM page: the model, picked from the list the chat's
//! More models shows (hidden models left out, with its search), and the effort. A chat
//! keeps its own once it has one; the message box changes that.

use dusk_protocol::model::Effort;
use gpui_kit::{
    component::{
        button::Button,
        menu::{DropdownMenu, PopupMenuItem},
    },
    *,
};

use crate::{
    pages::chat::model_menu::{EFFORTS, all_models},
    ui::{
        controls::{Fit, Height},
        widgets,
    },
    workspace::{Picker, Workspace},
};

/// The model on a button; its list opens under it.
pub fn picker(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    let current = ws.status.model.clone().unwrap_or_default();
    let label = match current.as_str() {
        "" if ws.status.discovering_model => "Looking for a model...".to_owned(),
        "" => "No model chosen".to_owned(),
        name => name.to_owned(),
    };
    let open = ws.picker == Some(Picker::DefaultModel);
    let list = open.then(|| {
        let list = div()
            .absolute()
            .top(px(40.))
            .right_0()
            .occlude()
            .child(all_models(ws, &current, 420., 344., true, cx))
            .on_mouse_down_out(cx.listener(|ws, _, window, cx| {
                ws.picker = None;
                ws.picker_closed = Some(std::time::Instant::now());
                ws.leave_models_search(window, cx);
                cx.notify();
            }));
        widgets::on_top(widgets::appear("settings-models-open", list))
    });
    div()
        .relative()
        .flex()
        .justify_end()
        .child(
            Button::new("settings-model")
                .fit(Height::Form)
                .outline()
                .label(label)
                .dropdown_caret(true)
                .tooltip("Pick the model new chats start with")
                .on_click(cx.listener(|ws, _, window, cx| ws.toggle_default_models(window, cx))),
        )
        .children(list)
}

/// The effort new chats start with; default leaves it to the model.
pub fn effort(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    let current = ws.status.effort.map_or("default", Effort::name);
    let workspace = cx.weak_entity();
    let button = Button::new("settings-effort")
        .fit(Height::Form)
        .outline()
        .label(widgets::capitalize(current))
        .dropdown_caret(true)
        .tooltip("The effort new chats start with")
        .dropdown_menu(move |mut menu, _, _| {
            for level in EFFORTS {
                let workspace = workspace.clone();
                menu = menu.item(
                    PopupMenuItem::new(widgets::capitalize(level))
                        .checked(*level == current)
                        .on_click(move |_, _, cx| {
                            let _ = workspace.update(cx, |ws, cx| ws.choose_effort(level, cx));
                        }),
                );
            }
            menu
        });
    div().flex().justify_end().child(button)
}

impl Workspace {
    /// Opens the models list of Settings on the provider in use, its search empty and
    /// taking the keys, or closes it.
    pub(crate) fn toggle_default_models(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.toggle_picker(Picker::DefaultModel, cx);
        if self.picker != Some(Picker::DefaultModel) {
            return;
        }
        if let Some((provider, _)) = self.status.model.as_deref().and_then(|m| m.split_once('/')) {
            self.models_open.insert(provider.to_owned());
        }
        self.models_search.update(cx, |search, cx| {
            search.set_value("", window, cx);
            search.focus(window, cx);
        });
    }
}
