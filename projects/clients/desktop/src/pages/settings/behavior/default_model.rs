//! What new chats start with, on the LLM page: the model, picked from the list the chat's
//! own menu shows (hidden models left out, with its search), and the effort. A chat
//! keeps its own once it has one; the message box changes that. The subagent tiers pick
//! theirs from the same list (`models_list`).

use crate::ui::Reported;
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
                .on_press(
                    "settings.default_model",
                    cx.listener(|ws, _, window, cx| ws.toggle_default_models(window, cx)),
                ),
        )
        .children(models_list(ws, Picker::DefaultModel, &current, None, cx))
}

/// The models list of Settings under the button that opened it, when `picker` is the one
/// open: the list of the chat's own menu, with its search, picking `current` for
/// `picker` (new chats, or a subagent tier). `top` is a row above the providers.
pub fn models_list(
    ws: &Workspace,
    picker: Picker,
    current: &str,
    top: Option<AnyElement>,
    cx: &mut Context<Workspace>,
) -> Option<impl IntoElement + use<>> {
    if ws.picker != Some(picker) {
        return None;
    }
    let list = div()
        .occlude()
        .child(all_models(ws, current, top, 420., 344., cx))
        .on_mouse_down_out(cx.listener(|ws, _, window, cx| {
            ws.picker = None;
            ws.picker_closed = Some(std::time::Instant::now());
            ws.leave_models_search(window, cx);
            cx.notify();
        }));
    // Under the button; a button low on the page (the tiers) opens it above instead,
    // since the list flips about the button's top corner, not past the window's foot.
    let placed = anchored()
        .anchor(Anchor::TopRight)
        .offset(point(px(0.), px(40.)))
        .child(widgets::appear("settings-models-open", list));
    Some(widgets::on_top(
        div().absolute().top_0().right_0().child(placed),
    ))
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
                            crate::ui::reported::report("settings.default_effort", cx);
                            let _ = workspace.update(cx, |ws, cx| ws.choose_effort(level, cx));
                        }),
                );
            }
            menu
        });
    div().flex().justify_end().child(button)
}

impl Workspace {
    /// Opens the models list of Settings for new chats, or closes it.
    pub(crate) fn toggle_default_models(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let current = self.status.model.clone();
        self.toggle_models_list(Picker::DefaultModel, current.as_deref(), window, cx);
    }

    /// Opens the models list of Settings for `picker` on the provider of `current`, its
    /// search empty and taking the keys, or closes it.
    pub(crate) fn toggle_models_list(
        &mut self,
        picker: Picker,
        current: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.toggle_picker(picker, cx);
        if self.picker != Some(picker) {
            return;
        }
        if let Some((provider, _)) = current.and_then(|m| m.split_once('/')) {
            self.models_open.insert(provider.to_owned());
        }
        self.models_search.update(cx, |search, cx| {
            search.set_value("", window, cx);
            search.focus(window, cx);
        });
    }
}
