//! The first screen of a clean install, a setup assistant: while the core has no provider,
//! the chat page shows six pages in order, turned sideways, one decision each: hello, a
//! model to connect, how much freedom the agent has, what it may use, the permissions of
//! the system that those need, and ready. Every page can be passed with Next and the whole
//! of it with Skip setup. Once shown it stays until Start or Skip setup, even after a
//! provider connects on the way; finishing is kept in the window's preferences, so it
//! never comes back by itself. People who already have a provider never see it; the
//! Permissions page of the settings runs it again.
//! - `view`: the frame, the dots and buttons, the first and last pages;
//! - `form`: the Model page, the connect form of the Model settings page;
//! - `freedom`: the freedom page, a preset for the group of safety settings;
//! - `access`: the approval modes one by one, for its Customize and the settings;
//! - `tools`: the page of what the agent may use, and its switches;
//! - `swipe`: a sideways trackpad swipe, from the scroll events.
//!
//! The permissions page is the list of `settings::permissions`.

pub mod access;
mod form;
mod freedom;
mod swipe;
mod tools;
mod view;

pub use view::render;

use dusk_protocol::client::{Answer, Command};
use gpui_kit::*;

use crate::workspace::{Center, Workspace};

/// The pages in the order they are turned.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Hello,
    Model,
    Freedom,
    Tools,
    Permissions,
    Ready,
}

impl Page {
    pub const ALL: [Page; 6] = [
        Page::Hello,
        Page::Model,
        Page::Freedom,
        Page::Tools,
        Page::Permissions,
        Page::Ready,
    ];

    fn index(self) -> usize {
        Self::ALL.iter().position(|page| *page == self).unwrap_or(0)
    }

    /// The page `step` places away, if there is one.
    fn turned(self, step: isize) -> Option<Page> {
        let index = self.index().checked_add_signed(step)?;
        Self::ALL.get(index).copied()
    }
}

pub struct Welcome {
    /// The page in view; none when the welcome is not shown.
    pub page: Option<Page>,
    /// Which way the last turn went, so the new page slides in from that side.
    toward: isize,
    /// The provider connected here and the model it starts with, for the Model page.
    joined: Option<(String, Option<String>)>,
    /// A connection went through: once the welcome is finished, a new chat opens.
    connected: bool,
    swipe: swipe::Swipe,
    /// The freedom page shows its settings one by one.
    customize: bool,
}

impl Welcome {
    pub fn new() -> Self {
        Self {
            page: None,
            toward: 0,
            joined: None,
            connected: false,
            swipe: swipe::Swipe::default(),
            customize: false,
        }
    }
}

/// Whether the chat page shows the welcome in its place.
pub fn shown(ws: &Workspace) -> bool {
    ws.welcome.page.is_some() && ws.center == Center::Chat
}

/// Before each frame: once the welcome is finished, a connection made in it opens a new
/// chat, which needs the window.
pub fn settle(ws: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
    if ws.welcome.page.is_none() && std::mem::take(&mut ws.welcome.connected) {
        let project = ws.project_for_new_chat(cx);
        ws.new_chat(project.as_deref(), window, cx);
    }
}

impl Workspace {
    /// Asks the core for its providers once at start; none, on a welcome never finished,
    /// means a first run.
    pub fn ask_welcome(&mut self, cx: &mut Context<Self>) {
        if crate::ui::theme::prefs(cx).welcome_done {
            return;
        }
        self.core.call(
            cx,
            |client| async move { client.command(Command::Provider { name: None }).await },
            |ws, result, cx| match result {
                Ok(Answer::Providers { providers, .. }) if providers.is_empty() => {
                    ws.welcome.page = Some(Page::Hello);
                    // The freedom and tools pages read the settings.
                    ws.load_settings(cx);
                    cx.notify();
                }
                Ok(_) => {}
                Err(error) => tracing::warn!("cannot list the providers: {error:#}"),
            },
        );
    }

    /// Shows `page`, sliding in from the side it lies on.
    pub fn welcome_go(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        let Some(from) = self.welcome.page else {
            return;
        };
        if from == page {
            return;
        }
        self.welcome.toward = if page.index() > from.index() { 1 } else { -1 };
        self.welcome.page = Some(page);
        // The list reads itself from the moment it is in view.
        if page == Page::Permissions {
            self.watch_permissions(cx);
        }
        // A box left behind would keep the arrows; the window takes them back.
        if self.welcome_typing(window, cx) {
            window.focus(&self.focus, cx);
        }
        cx.notify();
    }

    /// Whether a box of the Model page's form has the keyboard, so the arrows stay the
    /// box's.
    pub fn welcome_typing(&self, window: &Window, cx: &App) -> bool {
        self.providers_page.typing(window, cx)
    }

    /// Runs the setup again from its first page, for someone who skipped it or wants
    /// another look; what it finds is what the settings hold now.
    pub fn welcome_again(&mut self, cx: &mut Context<Self>) {
        self.drop_modal();
        self.welcome.toward = 0;
        self.welcome.page = Some(Page::Hello);
        self.center = Center::Chat;
        self.load_settings(cx);
        cx.notify();
    }

    /// The next page (`1`) or the one before (`-1`); past the last page is Start.
    pub fn welcome_turn(&mut self, step: isize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(page) = self.welcome.page else {
            return;
        };
        match page.turned(step) {
            Some(next) => self.welcome_go(next, window, cx),
            None if step > 0 => self.welcome_finish(cx),
            None => {}
        }
    }

    /// Start, Skip setup and Escape outside the form's boxes: the welcome is done for good.
    pub fn welcome_finish(&mut self, cx: &mut Context<Self>) {
        if self.welcome.page.take().is_none() {
            return;
        }
        crate::ui::theme::change(cx, |prefs| prefs.welcome_done = true);
        cx.notify();
    }

    /// Escape while the welcome shows: in a box of the form it only leaves the box, so
    /// leaving one never ends the welcome for good; else it finishes the welcome. True
    /// when it did either.
    pub fn welcome_escape(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !shown(self) {
            return false;
        }
        if self.welcome_typing(window, cx) {
            window.focus(&self.focus, cx);
            cx.notify();
            return true;
        }
        self.welcome_finish(cx);
        true
    }

    /// A provider connected on the Model page: new chats start on its first model, and
    /// a new chat opens once the welcome is finished.
    pub fn welcome_connected(
        &mut self,
        name: String,
        first: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.welcome.connected = true;
        if let Some(model) = &first {
            self.choose_model(format!("{name}/{model}"), cx);
        }
        self.welcome.joined = Some((name, first));
        cx.notify();
    }
}

#[cfg(feature = "screenshot")]
impl Workspace {
    /// For pictures: the Custom kind chosen and the address as if typed.
    pub fn welcome_address(&mut self, address: &str, window: &mut Window, cx: &mut Context<Self>) {
        let custom = dusk_protocol::config::ProviderKind::OpenAiCompatible.into();
        self.fill_connect_form(custom, address, window, cx);
    }

    /// For pictures: the freedom page with its settings unfolded.
    pub fn welcome_customize(&mut self) {
        self.welcome.customize = true;
    }

    /// For pictures: the Model page as after a connection to `name`.
    pub fn welcome_joined(&mut self, name: &str) {
        let model = Some("llama-3.1-8b-instruct".to_owned());
        self.welcome.joined = Some((name.to_owned(), model));
    }
}
