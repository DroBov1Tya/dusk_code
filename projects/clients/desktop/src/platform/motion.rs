//! Whether the person asked the system for less motion. gpui keeps a flag that makes
//! every animation draw its resting state, but nothing fills it from the system, so the
//! look does (`ui::theme::apply`), with the Appearance switch. It is read when the look is
//! applied: a change in the system's settings is seen at the next start or change of look.

/// The system's "reduce motion" setting; `false` where there is no way to ask.
#[cfg(target_os = "macos")]
pub fn reduced() -> bool {
    objc2_app_kit::NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

#[cfg(not(target_os = "macos"))]
pub fn reduced() -> bool {
    false
}
