//! A notice in the system's notification area and a short sound, for a client that is
//! not in front when a chat finishes. Nothing here waits for the system: the helper
//! program is started and left to finish, and a missing one means no notice.

use std::process::{Command, Stdio};

const MAX_TITLE_CHARS: usize = 80;
const MAX_BODY_CHARS: usize = 200;
#[cfg(target_os = "macos")]
const SOUND: &str = "/System/Library/Sounds/Glass.aiff";

/// Posts a notice. The text may come from the model or a chat's title, so control
/// characters are dropped and the length is capped; it reaches the helper as arguments,
/// never as part of a script or a shell line.
pub fn show(title: &str, body: &str) {
    let (title, body) = (clean(title, MAX_TITLE_CHARS), clean(body, MAX_BODY_CHARS));
    #[cfg(target_os = "macos")]
    let command = {
        let mut command = Command::new("osascript");
        command
            .args([
                "-e",
                "on run argv",
                "-e",
                "display notification (item 2 of argv) with title (item 1 of argv)",
                "-e",
                "end run",
                "--",
            ])
            .args([title, body]);
        command
    };
    #[cfg(target_os = "linux")]
    let command = {
        let mut command = Command::new("notify-send");
        command.args(["--app-name=duskcode", "--", &title, &body]);
        command
    };
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    start(command);
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    let _ = (title, body);
}

/// The system's sounds a notification may play, by name, sorted and each once: on macOS
/// those of `/System/Library/Sounds` and `~/Library/Sounds`, on Linux the freedesktop
/// sound theme's. Empty where the system keeps none.
pub fn sounds() -> Vec<String> {
    let mut names: Vec<String> = sound_files().into_iter().map(|(name, _)| name).collect();
    names.sort_by_key(|name| name.to_lowercase());
    names.dedup();
    names
}

/// Plays the sound of this name from `sounds`, or the default for `None` or a name the
/// system no longer has. The default is Glass on macOS; elsewhere there is none.
pub fn sound(name: Option<&str>) {
    let file = name.and_then(|name| {
        sound_files()
            .into_iter()
            .find_map(|(found, path)| (found == name).then_some(path))
    });
    #[cfg(target_os = "macos")]
    {
        let mut command = Command::new("afplay");
        command.arg(file.unwrap_or_else(|| SOUND.into()));
        start(command);
    }
    // PulseAudio's player, which PipeWire answers too, reads the theme's .oga files.
    #[cfg(target_os = "linux")]
    if let Some(file) = file {
        let mut command = Command::new("paplay");
        command.arg(file);
        start(command);
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    let _ = file;
}

/// Each sound file of the folders the system keeps them in, by its name.
fn sound_files() -> Vec<(String, std::path::PathBuf)> {
    sound_dirs()
        .iter()
        .filter_map(|dir| std::fs::read_dir(dir).ok())
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| SOUND_KINDS.contains(&ext.to_ascii_lowercase().as_str()))
        })
        .filter_map(|path| Some((path.file_stem()?.to_str()?.to_owned(), path)))
        .collect()
}

const SOUND_KINDS: [&str; 6] = ["aiff", "aif", "caf", "wav", "oga", "ogg"];

fn sound_dirs() -> Vec<std::path::PathBuf> {
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
    #[cfg(target_os = "macos")]
    let dirs = [
        Some("/System/Library/Sounds".into()),
        home.map(|home| home.join("Library/Sounds")),
    ];
    #[cfg(not(target_os = "macos"))]
    let dirs = [
        Some("/usr/share/sounds/freedesktop/stereo".into()),
        home.map(|home| home.join(".local/share/sounds/freedesktop/stereo")),
    ];
    dirs.into_iter().flatten().collect()
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn start(mut command: Command) {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // The program may be missing; a notice is a courtesy, so that is not an error.
    if let Ok(mut child) = command.spawn() {
        // Reaped on a thread of its own, so a finished helper is not left a zombie.
        std::thread::spawn(move || {
            let _ = child.wait();
        });
    }
}

fn clean(text: &str, max: usize) -> String {
    let single: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    single
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(max)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::clean;

    #[test]
    fn text_for_a_notice_is_one_short_clean_line() {
        assert_eq!(clean("a\x1b[2J\nb\tc", 20), "a [2J b c");
        assert_eq!(clean(&"x".repeat(500), 80).len(), 80);
        assert_eq!(clean("  \n ", 10), "");
    }
}
