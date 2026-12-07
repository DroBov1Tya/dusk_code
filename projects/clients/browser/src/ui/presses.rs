//! Presses of the page's controls, told to the core by a stable id such as `composer.send`
//! (`dusk_protocol::client::is_control`), for the plugins that observe usage; the desktop
//! app gives the same control the same id. Only the id goes: never what the control holds
//! or acts on. Nothing is sent while no such plugin is on (`Status::ui_events`).
//!
//! A control takes its id as an attribute, `data-ui="composer.send"`; one listener on the
//! document reports a click on it or inside it.

use leptos::prelude::*;
use std::cell::Cell;
use wasm_bindgen::{JsCast, closure::Closure};

thread_local! {
    static LISTENING: Cell<bool> = const { Cell::new(false) };
}

/// Starts listening for presses, once for the page's life; the workspace calls it when it
/// is drawn, after the state is installed.
pub fn install() {
    if LISTENING.with(|listening| listening.replace(true)) {
        return;
    }
    let Some(document) = web_sys::window().and_then(|window| window.document()) else {
        return;
    };
    let listener = Closure::<dyn Fn(web_sys::Event)>::new(report);
    // Capture, so a control that stops its click from bubbling is still counted.
    let _ = document.add_event_listener_with_callback_and_bool(
        "click",
        listener.as_ref().unchecked_ref(),
        true,
    );
    listener.forget();
}

fn report(event: web_sys::Event) {
    // The state of a workspace that was left (signed out) is gone: then nothing is told.
    let observed = crate::state::state()
        .status
        .try_with_untracked(|status| status.as_ref().is_some_and(|status| status.ui_events))
        .unwrap_or(false);
    if !observed {
        return;
    }
    let Some(control) = event
        .target()
        .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
        .and_then(|target| target.closest("[data-ui]").ok().flatten())
        .and_then(|control| control.get_attribute("data-ui"))
        .filter(|id| dusk_protocol::client::is_control(id))
    else {
        return;
    };
    leptos::task::spawn_local(async move {
        // Telling is best effort: a press the core did not take is not the user's error.
        let _ = crate::api::pressed(control).await;
    });
}
