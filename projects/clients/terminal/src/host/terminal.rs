//! Taking the terminal over and giving it back. Mouse reporting is on for scrolling and folding;
//! most terminals still select text with Shift held. Where the terminal speaks the kitty
//! keyboard protocol, keys come with all their modifiers, so Shift+Enter is not Enter.
//! A terminal inside an editor answers no query, so none is asked there.

use std::{
    env,
    io::{Write, stdout},
    sync::OnceLock,
};

use anyhow::Result;
use crossterm::{
    event::{
        DisableBracketedPaste, DisableFocusChange, DisableMouseCapture, EnableBracketedPaste,
        EnableFocusChange, EnableMouseCapture, KeyboardEnhancementFlags,
        PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags,
    },
    execute,
    terminal::{SetTitle, supports_keyboard_enhancement},
};
use ratatui::DefaultTerminal;

pub fn enter() -> Result<DefaultTerminal> {
    let terminal = ratatui::init();
    // Asked before anything reads stdin; the query restores the raw mode it found.
    super::graphics::detect();
    execute!(
        stdout(),
        EnableMouseCapture,
        EnableBracketedPaste,
        EnableFocusChange
    )?;
    // Each query waits 2 s for an answer an editor's terminal never gives.
    if !embedded() && supports_keyboard_enhancement().unwrap_or(false) {
        execute!(
            stdout(),
            PushKeyboardEnhancementFlags(KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES)
        )?;
    }
    Ok(terminal)
}

pub fn leave() {
    // Restoring a terminal that is already gone has nothing left to report.
    let _ = execute!(
        stdout(),
        PopKeyboardEnhancementFlags,
        DisableMouseCapture,
        DisableBracketedPaste,
        DisableFocusChange
    );
    ratatui::restore();
}

/// Whether the terminal is one an editor embeds, by the variables each sets in it.
pub fn embedded() -> bool {
    static EMBEDDED: OnceLock<bool> = OnceLock::new();
    *EMBEDDED.get_or_init(|| embedded_in(|name| env::var(name).ok()))
}

/// `embedded` over the variables `var` reads: Neovim's `NVIM` (its server address), Vim's
/// `VIM_TERMINAL` (not `VIM`, which a `:!` shell gets as well), VS Code's and Zed's
/// `TERM_PROGRAM`, Zed's `ZED_TERM`, JetBrains' `TERMINAL_EMULATOR` and Emacs' `INSIDE_EMACS`.
fn embedded_in(var: impl Fn(&str) -> Option<String>) -> bool {
    let set = |name| var(name).is_some_and(|value| !value.is_empty());
    set("NVIM")
        || set("VIM_TERMINAL")
        || set("ZED_TERM")
        || set("INSIDE_EMACS")
        || var("TERM_PROGRAM").is_some_and(|value| value == "vscode" || value == "zed")
        || var("TERMINAL_EMULATOR").is_some_and(|value| value.starts_with("JetBrains"))
}

/// Names the terminal tab. The text may come from the model, so control characters are
/// dropped and cannot reach the terminal as sequences.
pub fn set_title(text: &str) {
    let clean: String = text.chars().filter(|c| !c.is_control()).collect();
    // A title that cannot be set leaves the tab as it was.
    let _ = execute!(stdout(), SetTitle(clean));
}

/// Requests the terminal's bell. Its profile decides whether this produces sound.
pub fn bell() {
    write_status(b"\x07");
}

/// Fixed states only: untrusted transcript text never becomes a terminal payload.
#[derive(Clone, Copy, PartialEq, Eq)]
enum SessionStatus {
    Working,
    Idle,
}

/// iTerm2 Session Status (OSC 21337) and native progress (OSC 9;4).
/// Other terminals retain the title fallback.
/// The guard clears only fields owned here, including when the event loop exits early.
pub struct TerminalStatus {
    enabled: bool,
    shown: Option<SessionStatus>,
}

impl TerminalStatus {
    pub fn new() -> Self {
        let enabled = env::var("TERM_PROGRAM").is_ok_and(|value| value == "iTerm.app")
            || env::var("ITERM_SESSION_ID").is_ok_and(|value| !value.is_empty());
        Self {
            enabled,
            shown: None,
        }
    }

    pub fn update(&mut self, working: bool) {
        let status = if working {
            SessionStatus::Working
        } else {
            SessionStatus::Idle
        };
        if !self.enabled || self.shown == Some(status) {
            return;
        }
        let payload = match status {
            SessionStatus::Working => {
                b"\x1b]21337;status=Working;indicator=#ffb454\x07\x1b]9;4;3\x07".as_slice()
            }
            SessionStatus::Idle => {
                b"\x1b]21337;status=Idle;indicator=#5ed6c2\x07\x1b]9;4;0\x07".as_slice()
            }
        };
        if write_status(payload) {
            self.shown = Some(status);
        }
    }
}

impl Drop for TerminalStatus {
    fn drop(&mut self) {
        if self.enabled && self.shown.is_some() {
            write_status(b"\x1b]21337;status=;indicator=\x07\x1b]9;4;0\x07");
        }
    }
}

fn write_status(payload: &[u8]) -> bool {
    let mut output = stdout().lock();
    output
        .write_all(payload)
        .and_then(|()| output.flush())
        .is_ok()
}

#[cfg(test)]
mod tests {
    use super::embedded_in;

    fn with(pairs: &[(&str, &str)]) -> bool {
        embedded_in(|name| {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value).to_owned())
        })
    }

    #[test]
    fn each_editor_is_recognised() {
        for pairs in [
            [("NVIM", "/run/user/1000/nvim.123.0")],
            [("VIM_TERMINAL", "901")],
            [("TERM_PROGRAM", "vscode")],
            [("TERM_PROGRAM", "zed")],
            [("ZED_TERM", "true")],
            [("TERMINAL_EMULATOR", "JetBrains-JediTerm")],
            [("INSIDE_EMACS", "29.1,vterm")],
        ] {
            assert!(with(&pairs), "{pairs:?}");
        }
    }

    #[test]
    fn a_plain_terminal_is_not_embedded() {
        assert!(!with(&[]));
        assert!(!with(&[("TERM_PROGRAM", "iTerm.app")]));
        assert!(!with(&[("TERM_PROGRAM", "Apple_Terminal")]));
        // A shell started by `:!` in Vim gets VIM, but no terminal of Vim's.
        assert!(!with(&[("VIM", "/usr/share/vim")]));
        // Set but empty, as a shell that cleared it leaves it.
        assert!(!with(&[("NVIM", "")]));
    }
}
