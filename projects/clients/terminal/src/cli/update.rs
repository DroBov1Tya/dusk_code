//! `duskcode --update`: brings this client, and the desktop app when it is installed, to
//! the newest version, in plain lines. It starts no core and opens neither the config nor
//! the database, so it works when a start fails because another app is newer; and such a
//! start says so here, before the screen is taken.

use anyhow::Result;
use dusk_core::app::{self, Paths};
use dusk_protocol::release::{InstallProgress, InstallStage, UpdateInfo};
use tokio::sync::watch;

/// Runs the update, or with `check` only says what it would do. Returns the exit code:
/// 0 when everything is current afterwards, 1 when something could not be updated.
pub async fn run(check: bool) -> Result<i32> {
    let paths = Paths::from_home()?;
    let channel = app::configured_channel(&paths);
    println!(
        "Looking for the newest Dusk Code on the {} channel",
        channel.name()
    );
    let info = app::check_update(channel).await?;
    for line in plan(&info) {
        println!("{line}");
    }
    if check || !info.to_install() {
        return Ok(0);
    }
    let (progress, mut stages) = watch::channel(InstallProgress::default());
    let install = app::install_update_with_progress(&info.latest, progress);
    tokio::pin!(install);
    let mut said = None;
    let installed = loop {
        tokio::select! {
            result = &mut install => break result?,
            changed = stages.changed() => {
                if changed.is_err() {
                    break install.await?;
                }
                let stage = stages.borrow_and_update().stage;
                if said != Some(stage) {
                    said = Some(stage);
                    if let Some(line) = stage_line(stage) {
                        println!("{line}");
                    }
                }
            }
        }
    };
    println!("Updated:");
    for line in &installed.lines {
        println!("  {line}");
    }
    for left in &installed.left {
        eprintln!("{left}");
    }
    if installed.left.is_empty() {
        println!("Start duskcode again to use {}.", info.latest);
        return Ok(0);
    }
    Ok(1)
}

/// What the release on offer means for each app, and what `--update` would do.
pub fn plan(info: &UpdateInfo) -> Vec<String> {
    let latest = match info.prerelease {
        true => format!("{} (pre-release)", info.latest),
        false => info.latest.clone(),
    };
    let mut lines = vec![format!("Newest: {latest}")];
    lines.extend(info.app_lines().into_iter().map(|line| format!("  {line}")));
    if info.newer && !info.ready {
        lines.push(format!(
            "{} is tagged, but its build for this machine is not on GitHub yet; try again in a few minutes.",
            info.latest
        ));
    } else if info.to_install() {
        lines.push(format!("`duskcode --update` installs {}.", info.latest));
    } else {
        lines.push("Nothing to update.".to_owned());
    }
    lines
}

fn stage_line(stage: InstallStage) -> Option<&'static str> {
    match stage {
        InstallStage::Preparing => None,
        InstallStage::Downloading => Some("Downloading"),
        InstallStage::Verifying => Some("Checking the download"),
        InstallStage::Installing => Some("Installing"),
        InstallStage::Complete => None,
    }
}

/// A start that failed because another app of this machine is newer ends here, with
/// what happened and `duskcode --update` as the way out, instead of the raw error.
pub fn exit_if_mismatch(error: &anyhow::Error) {
    if let Some(mismatch) = app::find_mismatch(error) {
        eprintln!("{}", mismatch.message());
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dusk_protocol::release::{App, AppVersion, Channel};

    fn info(latest: &str, apps: &[(App, &str)]) -> UpdateInfo {
        UpdateInfo {
            current: format!("v{}", app::VERSION),
            channel: Channel::Stable,
            latest: latest.to_owned(),
            prerelease: false,
            commits_behind: None,
            newer: true,
            ready: true,
            apps: apps
                .iter()
                .map(|(app, version)| AppVersion {
                    app: *app,
                    current: Some((*version).to_owned()),
                    blocked: None,
                })
                .collect(),
        }
    }

    #[test]
    fn check_names_each_app_and_what_would_happen() {
        let both = info(
            "v0.79.0",
            &[(App::Terminal, "v0.78.1"), (App::Desktop, "v0.78.1")],
        );
        assert_eq!(
            plan(&both),
            [
                "Newest: v0.79.0",
                "  Terminal 0.78.1 \u{2192} 0.79.0",
                "  Desktop 0.78.1 \u{2192} 0.79.0",
                "`duskcode --update` installs v0.79.0."
            ]
        );
        // This client is current; the desktop app alone is behind and still updated.
        let mut desktop_behind = info(
            "v0.79.0",
            &[(App::Terminal, "v0.79.0"), (App::Desktop, "v0.78.1")],
        );
        desktop_behind.newer = false;
        assert_eq!(
            plan(&desktop_behind)[1..],
            [
                "  Terminal 0.79.0, up to date",
                "  Desktop 0.78.1 \u{2192} 0.79.0",
                "`duskcode --update` installs v0.79.0."
            ]
        );
        let mut current = info("v0.79.0", &[(App::Terminal, "v0.79.0")]);
        current.newer = false;
        assert_eq!(plan(&current).last().unwrap(), "Nothing to update.");
    }
}
