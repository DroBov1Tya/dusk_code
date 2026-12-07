//! What the providers page remembers: the connect form, what each check found, which
//! provider is being connected anew.

use std::collections::HashMap;

use dusk_protocol::config::ProviderType;
use gpui_kit::{
    component::input::{InputEvent, InputState},
    *,
};

use super::check::Check;
use crate::workspace::Workspace;

/// How long the address and key stay untouched before the form checks them.
const SETTLE: std::time::Duration = std::time::Duration::from_millis(600);

pub struct State {
    /// The kind chosen in the connect form; none while the kinds are listed.
    pub(super) kind: Option<ProviderType>,
    pub(super) name: Entity<InputState>,
    pub(super) url: Entity<InputState>,
    pub(super) key: Entity<InputState>,
    /// What the last check of the form found.
    pub(super) form_check: Option<Check>,
    /// The first model the last check of the form found, for the welcome to start with.
    pub(super) first_model: Option<String>,
    /// Counts the edits of the address and key: a check waits for the typing to stop.
    pub(super) typed: u64,
    /// The edit the last check of the form was made after.
    pub(super) checked: Option<u64>,
    /// The connection is being saved.
    pub(super) connecting: bool,
    /// The provider the form just connected, whose models it lists.
    pub(super) connected: Option<String>,
    /// What the last check of each saved provider found, by name.
    pub(super) checks: HashMap<String, Check>,
    /// The provider whose key is being entered anew.
    pub(super) reconnecting: Option<String>,
    pub(super) reconnect_key: Entity<InputState>,
    /// The sign-in page of the attempt under way, to copy into another browser.
    pub(super) sign_in_url: Option<String>,
    /// The provider whose models are unfolded, one at a time.
    pub(super) models_open: Option<String>,
    /// The search over the unfolded provider's models, when the list is long.
    pub models_filter: Entity<InputState>,
}

impl State {
    pub fn new(window: &mut Window, cx: &mut Context<Workspace>) -> Self {
        let field = |placeholder: &'static str, masked: bool, window: &mut Window, cx: &mut App| {
            cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder(placeholder)
                    .masked(masked)
            })
        };
        let url = field("http://127.0.0.1:11434/v1", false, window, cx);
        let key = field("Paste the key", true, window, cx);
        // The address and key are checked once the typing stops, and at once when the
        // box is left; Enter connects.
        for typed in [&url, &key] {
            cx.subscribe_in(
                typed,
                window,
                |ws, _, event: &InputEvent, window, cx| match event {
                    InputEvent::Change => ws.form_typed(cx),
                    InputEvent::Blur => ws.check_form(cx),
                    InputEvent::PressEnter { .. } => ws.connect_provider(window, cx),
                    InputEvent::Focus => {}
                },
            )
            .detach();
        }
        let name = field("Optional", false, window, cx);
        cx.subscribe_in(
            &name,
            window,
            |ws, _, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter { .. } => ws.connect_provider(window, cx),
                _ => cx.notify(),
            },
        )
        .detach();
        Self {
            kind: None,
            name,
            url,
            key,
            form_check: None,
            first_model: None,
            typed: 0,
            checked: None,
            connecting: false,
            connected: None,
            checks: HashMap::new(),
            reconnecting: None,
            reconnect_key: field(
                "New key; empty connects again with the saved one",
                true,
                window,
                cx,
            ),
            sign_in_url: None,
            models_open: None,
            models_filter: field("Find a model", false, window, cx),
        }
    }

    /// Whether a box of the connect form has the keyboard.
    pub fn typing(&self, window: &Window, cx: &App) -> bool {
        [&self.name, &self.url, &self.key]
            .iter()
            .any(|field| field.focus_handle(cx).is_focused(window))
    }

    /// Leaves the provider the form connected, so the form shows the kinds again.
    pub fn forget_connected(&mut self) {
        self.connected = None;
    }

    /// Unfolds a provider's models, as a click on its row does; for screenshots.
    #[cfg(feature = "screenshot")]
    pub fn open_models(&mut self, name: &str) {
        self.models_open = Some(name.to_owned());
    }
}

impl Workspace {
    /// An edit of the address or key: what was found is stale, and a check follows once
    /// the typing has stopped for a moment.
    fn form_typed(&mut self, cx: &mut Context<Self>) {
        let page = &mut self.providers_page;
        page.typed += 1;
        page.form_check = None;
        page.first_model = None;
        let typed = page.typed;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SETTLE).await;
            let _ = this.update(cx, |ws, cx| {
                if ws.providers_page.typed == typed {
                    ws.check_form(cx);
                }
            });
        })
        .detach();
        cx.notify();
    }
}
