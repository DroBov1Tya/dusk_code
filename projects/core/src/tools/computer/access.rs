//! Whether the system lets the screen tools work, for the permissions list: a picture of
//! the screen and input in other apps, read without asking, and the asking apart. On
//! macOS these are the Screen Recording and Accessibility permissions; on Linux, whether
//! the programs the tools run are installed.

use anyhow::{Context, Result};

use super::backend::{self, Desktop};

/// What the system says: `allowed` is none where it cannot tell, and `detail` is what a
/// person should know beside it, such as the program to install.
pub struct Ready {
    pub allowed: Option<bool>,
    #[cfg_attr(
        target_os = "macos",
        expect(dead_code, reason = "only Linux has a program to name")
    )]
    pub detail: Option<String>,
}

/// Whether a picture of the screen can be taken.
pub fn screen() -> Ready {
    #[cfg(target_os = "macos")]
    let (allowed, detail) = (Some(backend::screen_capture_allowed()), None);
    #[cfg(target_os = "linux")]
    let (allowed, detail) = backend::capture_ready();
    Ready { allowed, detail }
}

/// Whether clicks and keys can be sent to other apps.
pub fn input() -> Ready {
    #[cfg(target_os = "macos")]
    let (allowed, detail) = (Some(backend::input_allowed(false)), None);
    #[cfg(target_os = "linux")]
    let (allowed, detail) = backend::input_ready();
    Ready { allowed, detail }
}

/// Shows the system's own prompt for pictures of the screen, where it has one.
pub fn ask_screen() {
    #[cfg(target_os = "macos")]
    backend::request_screen_capture();
}

/// Shows the system's own prompt for input in other apps, where it has one.
pub fn ask_input() {
    #[cfg(target_os = "macos")]
    backend::input_allowed(true);
}

/// A PNG of the main display no larger than `max_edge` on its long side: the proof that
/// a screenshot works, small enough to show beside the row.
pub fn thumbnail(max_edge: u32) -> Result<Vec<u8>> {
    let rect = Desktop.display()?;
    let file = std::env::temp_dir().join(format!("duskcode-{}.png", uuid::Uuid::new_v4()));
    let taken = Desktop
        .capture(rect, &file)
        .and_then(|()| std::fs::read(&file).context("cannot read the screenshot"));
    let _ = std::fs::remove_file(&file);
    let image = image::load_from_memory(&taken?).context("invalid screenshot")?;
    let small = image.thumbnail(max_edge, max_edge);
    let mut png = std::io::Cursor::new(Vec::new());
    small
        .write_to(&mut png, image::ImageFormat::Png)
        .context("cannot encode the screenshot")?;
    Ok(png.into_inner())
}
