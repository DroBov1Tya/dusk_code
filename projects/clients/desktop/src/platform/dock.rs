//! Whether the app has an icon in the Dock and a menu bar. While a plugin's interface
//! stands in place of the app's window it has neither: the plugin's window is the one the
//! user sees, and two icons for one app would read as two apps.

#[cfg(target_os = "macos")]
pub fn show(shown: bool) {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};

    let Some(main_thread) = MainThreadMarker::new() else {
        tracing::warn!("the Dock icon is changed off the main thread; skipped");
        return;
    };
    let policy = match shown {
        true => NSApplicationActivationPolicy::Regular,
        false => NSApplicationActivationPolicy::Accessory,
    };
    if !NSApplication::sharedApplication(main_thread).setActivationPolicy(policy) {
        tracing::warn!("the system kept the Dock icon as it was");
    }
}

#[cfg(not(target_os = "macos"))]
pub fn show(_: bool) {}
