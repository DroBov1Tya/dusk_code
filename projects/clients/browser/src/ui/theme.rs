//! The look of the page: the theme the core names in its status, shared by every client.
//! The stylesheet holds the default's colours; another theme sets its own on the root.
//! The id last shown is kept in this browser's storage, so the page opens in it before the
//! core answers.

use dusk_protocol::theme::{self, Theme};
use wasm_bindgen::JsCast;
use web_sys::HtmlElement;

const KEY: &str = "duskcode-theme";

/// The id last shown here, or the default.
pub fn stored() -> String {
    let saved = web_sys::window()
        .and_then(|window| window.local_storage().ok().flatten())
        .and_then(|storage| storage.get_item(KEY).ok().flatten());
    theme::find(saved.as_deref().unwrap_or_default())
        .id
        .to_owned()
}

/// The stylesheet's variables and the colour of the theme each one takes.
fn variables(theme: &Theme) -> [(&'static str, &'static str); 13] {
    [
        ("--bg", theme.background),
        ("--panel", theme.panel),
        ("--surface", theme.surface),
        ("--raised", theme.raised),
        ("--fg", theme.foreground),
        ("--fg2", theme.secondary),
        ("--muted", theme.muted),
        ("--accent", theme.accent),
        ("--on-accent", theme.on_accent),
        ("--good", theme.success),
        ("--warn", theme.warning),
        ("--bad", theme.danger),
        ("--info", theme.info),
    ]
}

/// Shows the theme and remembers it; a browser without storage just forgets.
pub fn apply(id: &str) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let theme = theme::find(id);
    if let Some(root) = window
        .document()
        .and_then(|document| document.document_element())
        .and_then(|root| root.dyn_into::<HtmlElement>().ok())
    {
        let _ = root.set_attribute("data-theme", theme.id);
        let _ = root.set_attribute("data-mode", if theme.dark { "dark" } else { "light" });
        let style = root.style();
        let _ = style.set_property("color-scheme", if theme.dark { "dark" } else { "light" });
        for (name, value) in variables(theme) {
            // The default is the stylesheet's own, as it shipped.
            let _ = if theme.id == theme::DEFAULT {
                style.remove_property(name).map(drop)
            } else {
                style.set_property(name, value)
            };
        }
    }
    if let Ok(Some(storage)) = window.local_storage() {
        let _ = storage.set_item(KEY, theme.id);
    }
}
