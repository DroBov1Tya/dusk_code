//! Keys while a menu over the model bar is open, and the page's own keys when none is:
//! Escape, the digits that pick a model, Up and Down on the review.

use gpui_kit::*;

use super::FIRST;
use crate::workspace::{Center, Picker, Workspace};

impl Workspace {
    /// The first models of the provider in use, as `provider/model`, each picked by its
    /// digit in the models' menu while that provider is unfolded there and nothing is
    /// searched.
    pub fn first_models(&self, cx: &App) -> Vec<String> {
        if !super::more::models_query(self, cx).is_empty() {
            return Vec::new();
        }
        let current = self.chat_model().unwrap_or_default();
        let provider = current.split('/').next().unwrap_or_default();
        let mine = self
            .providers
            .iter()
            .find(|p| p.name == provider)
            .or(self.providers.first());
        let Some(p) = mine else {
            return Vec::new();
        };
        if !self.models_open.contains(&p.name) {
            return Vec::new();
        }
        super::more::shown_models(p, &current)
            .into_iter()
            .take(FIRST)
            .map(|model| format!("{}/{}", p.name, model.id))
            .collect()
    }

    /// Gives the keys back to the composer when the models' search had them, so
    /// typing after a pick or an Escape lands in the message again; in Settings, where no
    /// composer shows, and over a window such as the scheduled task's, to the window.
    pub fn leave_models_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.models_search.focus_handle(cx).is_focused(window) {
            return;
        }
        match self.center {
            _ if self.modal.is_some() => window.focus(&self.focus, cx),
            Center::Settings => window.focus(&self.focus, cx),
            _ => self
                .composer
                .update(cx, |composer, cx| composer.focus(window, cx)),
        }
    }

    /// The same after a click closed the menu. The click focuses what it landed on only
    /// after this runs, so the keys go back once it settled: to the composer when it
    /// landed on nothing that takes them, such as the page around the menu.
    pub fn leave_models_search_after_click(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.models_search.focus_handle(cx).is_focused(window) {
            return;
        }
        cx.defer_in(window, |ws, window, cx| {
            let search = ws.models_search.focus_handle(cx);
            if search.is_focused(window) || ws.focus.is_focused(window) {
                ws.composer
                    .update(cx, |composer, cx| composer.focus(window, cx));
            }
        });
    }

    /// While a menu over the model bar is open, Escape closes it; over the models the
    /// digits 1-6 pick the first models of the provider in use, before the text box
    /// takes them.
    pub fn menu_keys(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        // Escape and the arrows are the shell's while it has the keyboard.
        if self.terminal_focused(window) {
            return;
        }
        let Some(picker) = self.picker else {
            self.page_keys(event, window, cx);
            return;
        };
        let keys = &event.keystroke;
        if keys.modifiers.modified() {
            return;
        }
        if keys.key == "escape" {
            cx.stop_propagation();
            // The first Escape empties the search, the next one closes the menu.
            if matches!(
                picker,
                Picker::Model | Picker::DefaultModel | Picker::Tier(_) | Picker::Schedule
            ) && !super::more::models_query(self, cx).is_empty()
            {
                self.models_search
                    .update(cx, |search, cx| search.set_value("", window, cx));
                cx.notify();
                return;
            }
            self.picker = None;
            self.effort_drag = None;
            // The slider gives the keys back as the search does.
            if self.effort_focus.is_focused(window)
                || self.model_input.focus_handle(cx).is_focused(window)
            {
                self.composer
                    .update(cx, |composer, cx| composer.focus(window, cx));
            }
            self.leave_models_search(window, cx);
            cx.notify();
            return;
        }
        let digit = keys
            .key
            .parse::<usize>()
            .ok()
            .filter(|d| (1..=FIRST).contains(d));
        // Digits typed into a box are text, not picks; the search takes them only once
        // something is typed there, which is also when the hints go away.
        if picker != Picker::Model
            || self.model_input.focus_handle(cx).is_focused(window)
            || !super::more::models_query(self, cx).is_empty()
        {
            return;
        }
        if let Some(name) = digit.and_then(|digit| self.first_models(cx).get(digit - 1).cloned()) {
            cx.stop_propagation();
            self.leave_models_search(window, cx);
            self.choose_model(name, cx);
        }
    }

    /// Keys of the page in the middle: on the review, Up and Down choose the file and
    /// Escape goes back to the chat; on the welcome, Left and Right turn the pages.
    /// Letters are left alone, so typing still reaches the boxes.
    fn page_keys(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let keys = &event.keystroke;
        if keys.modifiers.modified() {
            return;
        }
        match keys.key.as_str() {
            "escape" => {
                // Nothing open: Escape leaves the box for the window, from where Tab walks
                // the rows.
                if !self.close_top(window, cx) {
                    // In Settings, an Escape that leaves no box goes back to the chats.
                    let boxed = window.focused(cx).is_some_and(|focus| focus != self.focus);
                    if boxed {
                        window.focus(&self.focus, cx);
                    } else if self.center == Center::Settings {
                        self.leave_settings(cx);
                    } else if self.focus.is_focused(window) {
                        return;
                    } else {
                        window.focus(&self.focus, cx);
                    }
                }
            }
            // The welcome's pages turn sideways, unless a box has the arrows.
            "left" | "right"
                if crate::pages::welcome::shown(self)
                    && self.modal.is_none()
                    && !self.welcome.typing(window, cx) =>
            {
                self.welcome_turn(if keys.key == "right" { 1 } else { -1 }, window, cx)
            }
            "down" | "up" if self.center == Center::Review && self.modal.is_none() => {
                self.review.step(if keys.key == "down" { 1 } else { -1 })
            }
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }
}
