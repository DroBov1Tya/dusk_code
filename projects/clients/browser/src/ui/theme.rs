//! The look of the page: the theme the core names in its status, shared by every client.
//! The stylesheet holds the default's colours; another theme sets its own on the root.
//! The id last shown is kept in this browser's storage, so the page opens in it before the
//! core answers.

use dusk_protocol::theme::{self, Theme};
use wasm_bindgen::JsCast;
use web_sys::HtmlElement;

const KEY: &str = "duskcode-theme";

fn saved() -> Option<String> {
    web_sys::window()
        .and_then(|window| window.local_storage().ok().flatten())
        .and_then(|storage| storage.get_item(KEY).ok().flatten())
}

/// The id last shown here, or the default; builds before the shared catalogue kept the
/// palette's name, which still finds its theme.
pub fn stored() -> String {
    let saved = saved().unwrap_or_default();
    let id = theme::legacy(&saved).unwrap_or(&saved);
    theme::find(id).id.to_owned()
}

/// A theme this browser chose by its old name, before the core kept the choice: the one
/// to give the core once, unless it is the default. Read it before the first `apply`,
/// which keeps the id instead.
pub fn legacy() -> Option<&'static str> {
    theme::legacy(&saved()?).filter(|id| *id != theme::DEFAULT)
}

/// The stylesheet's variables and the colour of the theme each one takes; a theme without
/// an identity of its own names its agents in its accent.
fn variables(theme: &Theme) -> [(&'static str, &'static str); 14] {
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
        ("--identity", theme.identity.unwrap_or(theme.accent)),
        ("--good", theme.success),
        ("--warn", theme.warning),
        ("--bad", theme.danger),
        ("--info", theme.info),
    ]
}

/// The variables of the three colours the name "Dusk" is painted across.
const SUNSET: [&str; 3] = ["--sunset-1", "--sunset-2", "--sunset-3"];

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
        // The name's sunset: the default's is the stylesheet's own; a light theme darkens it.
        for (name, color) in SUNSET.into_iter().zip(theme.sunset(SUNSET.len())) {
            let _ = if theme.id == theme::DEFAULT {
                style.remove_property(name).map(drop)
            } else {
                style.set_property(name, &color.hex())
            };
        }
        // The dividers: the stylesheet's mix of the text colour melts into the page of a
        // theme whose page and columns are close, so another theme takes the catalogue's.
        let _ = if theme.id == theme::DEFAULT {
            style.remove_property("--line").map(drop)
        } else {
            style.set_property("--line", &theme.hairline())
        };
    }
    if let Ok(Some(storage)) = window.local_storage() {
        let _ = storage.set_item(KEY, theme.id);
    }
}
