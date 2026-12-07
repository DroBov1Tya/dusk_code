//! The editors a file in a chat can be opened in: those of a known list that this machine
//! has, found as macOS app bundles in `/Applications` and `~/Applications`, as Linux
//! desktop entries, or as their command on `PATH`. Each opens a file at a line where its
//! command line can say one.

use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

/// How an editor's command is told the line to open at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Line {
    /// `-g file:line`, as VS Code and its kin take it.
    Goto,
    /// `file:line`, as Zed and Sublime Text take it.
    Suffix,
    /// `-l line file`, as Xcode's `xed` takes it.
    Xed,
    /// `--line line file`, as the JetBrains IDEs take it.
    JetBrains,
    /// No line: the file only.
    None,
}

/// An editor this app knows how to find and start.
pub struct Editor {
    /// The id kept in the config's `open_files_with`.
    pub id: &'static str,
    pub name: &'static str,
    /// Its macOS app bundles; the first found is used.
    apps: &'static [&'static str],
    /// Its command inside the bundle, which takes a line; empty opens the bundle as it is.
    bundled: &'static str,
    /// Its commands on `PATH`.
    commands: &'static [&'static str],
    /// Its Linux desktop entries.
    entries: &'static [&'static str],
    line: Line,
}

/// A JetBrains IDE: its command, in the bundle and on `PATH` as Toolbox writes it, is
/// named as its id.
const fn jetbrains(
    id: &'static str,
    name: &'static str,
    apps: &'static [&'static str],
    (bundled, commands): (&'static str, &'static [&'static str]),
    entries: &'static [&'static str],
) -> Editor {
    Editor {
        id,
        name,
        apps,
        bundled,
        commands,
        entries,
        line: Line::JetBrains,
    }
}

/// Every editor looked for, in the order the menu lists those found.
pub const KNOWN: &[Editor] = &[
    Editor {
        id: "vscode",
        name: "Visual Studio Code",
        apps: &["Visual Studio Code.app"],
        bundled: "Contents/Resources/app/bin/code",
        commands: &["code"],
        entries: &["code.desktop", "com.visualstudio.code.desktop"],
        line: Line::Goto,
    },
    Editor {
        id: "vscodium",
        name: "VSCodium",
        apps: &["VSCodium.app"],
        bundled: "Contents/Resources/app/bin/codium",
        commands: &["codium"],
        entries: &["codium.desktop", "com.vscodium.codium.desktop"],
        line: Line::Goto,
    },
    Editor {
        id: "cursor",
        name: "Cursor",
        apps: &["Cursor.app"],
        bundled: "Contents/Resources/app/bin/cursor",
        commands: &["cursor"],
        entries: &["cursor.desktop"],
        line: Line::Goto,
    },
    Editor {
        id: "zed",
        name: "Zed",
        apps: &["Zed.app"],
        bundled: "Contents/MacOS/cli",
        commands: &["zed", "zeditor"],
        entries: &["dev.zed.Zed.desktop", "zed.desktop"],
        line: Line::Suffix,
    },
    Editor {
        id: "xcode",
        name: "Xcode",
        apps: &["Xcode.app"],
        bundled: "Contents/Developer/usr/bin/xed",
        commands: &[],
        entries: &[],
        line: Line::Xed,
    },
    Editor {
        id: "sublime",
        name: "Sublime Text",
        apps: &["Sublime Text.app"],
        bundled: "Contents/SharedSupport/bin/subl",
        commands: &["subl"],
        entries: &["sublime_text.desktop", "com.sublimetext.three.desktop"],
        line: Line::Suffix,
    },
    Editor {
        id: "nova",
        name: "Nova",
        apps: &["Nova.app"],
        bundled: "",
        commands: &[],
        entries: &[],
        line: Line::None,
    },
    jetbrains(
        "idea",
        "IntelliJ IDEA",
        &[
            "IntelliJ IDEA.app",
            "IntelliJ IDEA Ultimate.app",
            "IntelliJ IDEA CE.app",
            "IntelliJ IDEA Community Edition.app",
        ],
        ("Contents/MacOS/idea", &["idea"]),
        &["jetbrains-idea.desktop", "jetbrains-idea-ce.desktop"],
    ),
    jetbrains(
        "pycharm",
        "PyCharm",
        &[
            "PyCharm.app",
            "PyCharm Professional Edition.app",
            "PyCharm CE.app",
            "PyCharm Community Edition.app",
        ],
        ("Contents/MacOS/pycharm", &["pycharm"]),
        &["jetbrains-pycharm.desktop", "jetbrains-pycharm-ce.desktop"],
    ),
    jetbrains(
        "webstorm",
        "WebStorm",
        &["WebStorm.app"],
        ("Contents/MacOS/webstorm", &["webstorm"]),
        &["jetbrains-webstorm.desktop"],
    ),
    jetbrains(
        "goland",
        "GoLand",
        &["GoLand.app"],
        ("Contents/MacOS/goland", &["goland"]),
        &["jetbrains-goland.desktop"],
    ),
    jetbrains(
        "clion",
        "CLion",
        &["CLion.app"],
        ("Contents/MacOS/clion", &["clion"]),
        &["jetbrains-clion.desktop"],
    ),
    jetbrains(
        "rustrover",
        "RustRover",
        &["RustRover.app"],
        ("Contents/MacOS/rustrover", &["rustrover"]),
        &["jetbrains-rustrover.desktop"],
    ),
    jetbrains(
        "rubymine",
        "RubyMine",
        &["RubyMine.app"],
        ("Contents/MacOS/rubymine", &["rubymine"]),
        &["jetbrains-rubymine.desktop"],
    ),
    jetbrains(
        "phpstorm",
        "PhpStorm",
        &["PhpStorm.app"],
        ("Contents/MacOS/phpstorm", &["phpstorm"]),
        &["jetbrains-phpstorm.desktop"],
    ),
    jetbrains(
        "rider",
        "Rider",
        &["Rider.app"],
        ("Contents/MacOS/rider", &["rider"]),
        &["jetbrains-rider.desktop"],
    ),
];

/// How a found editor is started.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Launch {
    /// Its own command, which takes a line.
    Command(PathBuf),
    /// A macOS bundle with no such command, opened by the system with the file.
    App(PathBuf),
}

/// The known editor of this id, found or not.
pub fn known(id: &str) -> Option<&'static Editor> {
    KNOWN.iter().find(|editor| editor.id == id)
}

/// The known editors this machine has, each with how to start it, in the list's order.
pub fn found() -> Vec<(&'static Editor, Launch)> {
    KNOWN
        .iter()
        .filter_map(|editor| Some((editor, editor.find()?)))
        .collect()
}

impl Editor {
    /// How to start this editor here: its bundle first, then its command on `PATH`, then
    /// on Linux the program its desktop entry runs.
    pub fn find(&self) -> Option<Launch> {
        let home = std::env::var_os("HOME").map(PathBuf::from);
        if cfg!(target_os = "macos") {
            let folders = [
                Some(PathBuf::from("/Applications")),
                home.as_ref().map(|home| home.join("Applications")),
            ];
            let bundle = self.apps.iter().find_map(|app| {
                folders
                    .iter()
                    .flatten()
                    .map(|folder| folder.join(app))
                    .find(|bundle| bundle.is_dir())
            });
            if let Some(bundle) = bundle {
                let command = bundle.join(self.bundled);
                return Some(match !self.bundled.is_empty() && command.is_file() {
                    true => Launch::Command(command),
                    false => Launch::App(bundle),
                });
            }
        }
        if let Some(command) = self.commands.iter().find_map(|name| on_path(name)) {
            return Some(Launch::Command(command));
        }
        if cfg!(target_os = "linux") {
            return self
                .entries
                .iter()
                .find_map(|entry| entry_program(entry, home.as_deref()))
                .map(Launch::Command);
        }
        None
    }

    /// The arguments that open `file`, at `line` where the editor takes one.
    fn arguments(&self, file: &Path, line: Option<u32>) -> Vec<String> {
        let file = file.display().to_string();
        match (self.line, line) {
            (Line::Goto, Some(line)) => vec!["-g".into(), format!("{file}:{line}")],
            (Line::Suffix, Some(line)) => vec![format!("{file}:{line}")],
            (Line::Xed, Some(line)) => vec!["-l".into(), line.to_string(), file],
            (Line::JetBrains, Some(line)) => vec!["--line".into(), line.to_string(), file],
            _ => vec![file],
        }
    }

    /// Opens `file` in this editor, started as `launch` says, and leaves it running.
    pub fn open(&self, launch: &Launch, file: &Path, line: Option<u32>) -> std::io::Result<()> {
        let mut command = match launch {
            Launch::Command(program) => {
                let mut command = Command::new(program);
                command.args(self.arguments(file, line));
                command
            }
            Launch::App(bundle) => {
                let mut command = Command::new("open");
                command.arg("-a").arg(bundle).arg(file);
                command
            }
        };
        let mut child = command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        // Reaped on a thread of its own, so a launcher that returns is not left a zombie.
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    }
}

/// The program of this name on `PATH`.
fn on_path(name: &str) -> Option<PathBuf> {
    let paths = std::env::var_os("PATH")?;
    std::env::split_paths(&paths)
        .map(|dir| dir.join(name))
        .find(|candidate| executable(candidate))
}

#[cfg(unix)]
fn executable(file: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(file)
        .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn executable(file: &Path) -> bool {
    file.is_file()
}

/// The program a desktop entry of this name runs, from the folders such entries are
/// kept in, the user's first.
fn entry_program(entry: &str, home: Option<&Path>) -> Option<PathBuf> {
    let folders = [
        home.map(|home| home.join(".local/share/applications")),
        Some(PathBuf::from("/usr/share/applications")),
        Some(PathBuf::from("/usr/local/share/applications")),
        Some(PathBuf::from("/var/lib/flatpak/exports/share/applications")),
        Some(PathBuf::from("/var/lib/snapd/desktop/applications")),
    ];
    folders
        .into_iter()
        .flatten()
        .find_map(|folder| std::fs::read_to_string(folder.join(entry)).ok())
        .and_then(|text| exec_program(&text))
}

/// The program of a desktop entry's first `Exec=` line, absolute or found on `PATH`. A
/// launcher that needs more than its program, such as `flatpak run`, is not used.
fn exec_program(entry: &str) -> Option<PathBuf> {
    let exec = entry.lines().find_map(|line| line.strip_prefix("Exec="))?;
    let program = exec.split_whitespace().next()?.trim_matches('"');
    let program = Path::new(program);
    if program.is_absolute() {
        return (executable(program)
            && !matches!(program.file_name()?.to_str()?, "flatpak" | "snap" | "env"))
        .then(|| program.to_path_buf());
    }
    match program.to_str()? {
        "flatpak" | "snap" | "env" => None,
        name => on_path(name),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_editor_is_told_the_line_its_own_way() {
        let file = Path::new("/p/src/a.rs");
        let args = |id: &str, line| known(id).unwrap().arguments(file, line);
        assert_eq!(args("vscode", Some(7)), ["-g", "/p/src/a.rs:7"]);
        assert_eq!(args("zed", Some(7)), ["/p/src/a.rs:7"]);
        assert_eq!(args("xcode", Some(7)), ["-l", "7", "/p/src/a.rs"]);
        assert_eq!(args("rustrover", Some(7)), ["--line", "7", "/p/src/a.rs"]);
        assert_eq!(args("nova", Some(7)), ["/p/src/a.rs"]);
        assert_eq!(args("vscode", None), ["/p/src/a.rs"]);
    }

    #[test]
    fn ids_are_unique() {
        let mut ids: Vec<_> = KNOWN.iter().map(|editor| editor.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), KNOWN.len());
    }

    #[test]
    fn a_desktop_entry_names_its_program_unless_a_wrapper_runs_it() {
        assert_eq!(
            exec_program("[Desktop Entry]\nExec=flatpak run com.x %F\n"),
            None
        );
        assert_eq!(exec_program("[Desktop Entry]\nName=X\n"), None);
        assert_eq!(
            exec_program("Exec=/bin/sh %F\n"),
            Some(PathBuf::from("/bin/sh"))
        );
    }
}
