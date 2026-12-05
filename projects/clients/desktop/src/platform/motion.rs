//! Refresh the desktop's motion preference on startup and when the window comes forward.

use crate::ui::theme;
use gpui_kit::*;

#[cfg(target_os = "macos")]
pub fn refresh(cx: &mut App) {
    theme::system_motion(
        objc2_app_kit::NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion(),
        cx,
    );
}

#[cfg(target_os = "linux")]
pub fn refresh(cx: &mut App) {
    #[derive(Default)]
    struct Reading(bool);
    impl Global for Reading {}
    let reading = cx.default_global::<Reading>();
    if reading.0 {
        return;
    }
    reading.0 = true;
    let query = cx.background_executor().spawn(linux_preference());
    cx.spawn(async move |cx| {
        let reduced = query.await;
        cx.update(|cx| {
            cx.global_mut::<Reading>().0 = false;
            theme::system_motion(reduced, cx);
        });
    })
    .detach();
}

#[cfg(target_os = "linux")]
async fn linux_preference() -> bool {
    use ashpd::desktop::settings::{ReducedMotion, Settings};
    if let Ok(settings) = Settings::new().await {
        if let Ok(preference) = settings.reduced_motion().await {
            return preference == ReducedMotion::ReducedMotion;
        }
        if let Ok(enabled) = settings
            .read::<bool>("org.gnome.desktop.interface", "enable-animations")
            .await
        {
            return !enabled;
        }
    }
    // GNOME sessions without a portal can still expose this setting through GSettings.
    std::process::Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "enable-animations"])
        .output()
        .is_ok_and(|output| output.status.success() && output.stdout.trim_ascii() == b"false")
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub fn refresh(cx: &mut App) {
    theme::system_motion(false, cx);
}
