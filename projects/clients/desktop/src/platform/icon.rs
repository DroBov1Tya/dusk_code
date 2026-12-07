//! The app icon. A bare binary has none on macOS (only a bundle does), so the Dock
//! gets it at start from the picture built into the binary. On Linux the window's
//! app ID ties it to the installed `duskcode.desktop` and its icon; on X11 the window
//! also carries the picture itself, for a desktop without the entry.

use std::sync::Arc;

/// The window's app ID; the desktop entry is named after it.
pub const APP_ID: &str = dusk_core::app::desktop_entry::APP_ID;

/// The window's own icon on Linux (X11 shows it; Wayland takes the entry's).
pub fn window_icon() -> Option<Arc<image::RgbaImage>> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    static ICON: &[u8] = include_bytes!("../../assets/window-icon.png");
    match image::load_from_memory(ICON) {
        Ok(picture) => Some(Arc::new(picture.into_rgba8())),
        Err(error) => {
            tracing::warn!("the built-in window icon is not a picture: {error}");
            None
        }
    }
}

#[cfg(target_os = "macos")]
pub fn set_dock_icon() {
    use objc2::{AnyThread, MainThreadMarker};
    use objc2_app_kit::{NSApplication, NSImage};
    use objc2_foundation::NSData;

    static ICON: &[u8] = include_bytes!("../../assets/icon-mac.png");
    let Some(main_thread) = MainThreadMarker::new() else {
        tracing::warn!("the dock icon is set off the main thread; skipped");
        return;
    };
    let data = NSData::with_bytes(ICON);
    let Some(image) = NSImage::initWithData(NSImage::alloc(), &data) else {
        tracing::warn!("the built-in icon is not a picture AppKit reads");
        return;
    };
    let app = NSApplication::sharedApplication(main_thread);
    // SAFETY: called on the main thread with a valid, non-nil image.
    unsafe { app.setApplicationIconImage(Some(&image)) };
}

#[cfg(not(target_os = "macos"))]
pub fn set_dock_icon() {}
