//! The app run as an AppImage on Linux. Its program is in a copy of the image mounted
//! while it runs, which goes when it ends, so a restart starts the image file instead;
//! and it keeps its entry in the applications list up to date (see
//! `dusk_core::app::desktop_entry`).

use dusk_core::app::{Paths, desktop_entry, running_bundle};
use gpui_kit::App;

/// Makes the restart after an update, or any other, start the image file.
pub fn restart_from_image(cx: &mut App) {
    if cfg!(target_os = "linux")
        && let Some(image) = running_bundle()
    {
        cx.set_restart_path(image);
    }
}

/// Puts the app in the applications list, or brings its entry up to date, off the main
/// thread: it copies the icons out of the image.
pub fn list_at_start(paths: &Paths) {
    if !desktop_entry::offered() {
        return;
    }
    let paths = paths.clone();
    std::thread::spawn(move || {
        if let Err(error) = desktop_entry::at_start(&paths) {
            tracing::warn!("cannot put the app in the applications list: {error:#}");
        }
    });
}
