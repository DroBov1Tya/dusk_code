//! The open settings page in the address bar, as `?settings=<page>`, so a reload or a
//! shared link opens the same page. The rest of the query stays as it was.

use super::Page;
use crate::state::View;

const KEY: &str = "settings=";

/// The page's name in the address: its label, lower case, with dashes.
fn slug(page: Page) -> String {
    page.label().to_lowercase().replace(' ', "-")
}

/// The settings page the address names, if any.
pub fn view() -> Option<View> {
    let search = web_sys::window()?.location().search().ok()?;
    let named = search
        .trim_start_matches('?')
        .split('&')
        .find_map(|pair| pair.strip_prefix(KEY))?;
    let page = Page::ALL.into_iter().find(|page| slug(*page) == named)?;
    Some(View::Settings(page))
}

/// Puts the shown view in the address without reloading or adding a history entry.
pub fn write(view: &View) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let location = window.location();
    let (Ok(path), Ok(search)) = (location.pathname(), location.search()) else {
        return;
    };
    let mut pairs: Vec<String> = search
        .trim_start_matches('?')
        .split('&')
        .filter(|pair| !pair.is_empty() && !pair.starts_with(KEY))
        .map(str::to_owned)
        .collect();
    if let View::Settings(page) = view {
        pairs.push(format!("{KEY}{}", slug(*page)));
    }
    let query = match pairs.is_empty() {
        true => String::new(),
        false => format!("?{}", pairs.join("&")),
    };
    if query == search {
        return;
    }
    // The address is a convenience: a browser that refuses it still shows the page.
    if let Ok(history) = window.history() {
        let _ = history.replace_state_with_url(
            &wasm_bindgen::JsValue::NULL,
            "",
            Some(&format!("{path}{query}")),
        );
    }
}
