//! One update for both apps. The terminal client and the desktop app share the config and
//! the database, so an update of one that leaves the other older can stop the older one
//! from starting. An install of a release therefore brings every installed app that is
//! older to it, the running one first; when the other one cannot be updated, the running
//! one is still updated and the answer says which app stays old and how to update it.

use std::{future::Future, path::PathBuf};

use anyhow::{Result, bail};
use dusk_protocol::release::{InstallProgress, InstallStage, Installed};
use tokio::sync::watch;

use super::super::apps::Found;

/// Installs `tag` over each app in `found` that is older, with `install`, in order. A
/// failure of the first (the running app) fails the whole and nothing else is tried;
/// a failure of another is said in `left`. `progress` shows each install in turn and
/// reaches `Complete` only after the last one.
pub async fn install_all<F, Fut>(
    tag: &str,
    found: Vec<Found>,
    progress: watch::Sender<InstallProgress>,
    mut install: F,
) -> Result<Installed>
where
    F: FnMut(Found, watch::Sender<InstallProgress>) -> Fut,
    Fut: Future<Output = Result<PathBuf>>,
{
    let mut installed = Installed::default();
    let due: Vec<bool> = found
        .iter()
        .map(|app| app.to_version().behind(tag))
        .collect();
    let last = due.iter().rposition(|due| *due);
    for (index, app) in found.into_iter().enumerate() {
        let version = app.to_version();
        let line = version.line(tag);
        if !due[index] {
            installed.lines.push(line);
            continue;
        }
        let shown = version
            .current
            .as_deref()
            .map_or("on an older version".to_owned(), |tag| {
                format!("on {}", tag.trim_start_matches('v'))
            });
        if let Some(why) = &app.blocked {
            if index == 0 {
                bail!("{why}");
            }
            installed.lines.push(line);
            installed
                .left
                .push(format!("The {} is still {shown}: {why}.", app.app.called()));
            continue;
        }
        let called = app.app.called();
        let by_hand = app.by_hand();
        let result = forward(
            install(app, progress.clone()),
            &progress,
            last == Some(index),
        )
        .await;
        match result {
            Ok(_) => installed.lines.push(line),
            Err(error) if index == 0 => return Err(error),
            Err(error) => {
                installed.lines.push(format!(
                    "{} {}, not updated",
                    version.app.name(),
                    version
                        .current
                        .as_deref()
                        .unwrap_or("(version unknown)")
                        .trim_start_matches('v')
                ));
                installed.left.push(format!(
                    "The {called} is still {shown}: {error:#}. To update it, {by_hand}."
                ));
            }
        }
    }
    progress.send_modify(|value| value.stage = InstallStage::Complete);
    Ok(installed)
}

/// Runs one install, holding back its `Complete` unless it is the last, so the stage
/// does not say done while another app is still to come.
async fn forward<Fut>(
    install: Fut,
    progress: &watch::Sender<InstallProgress>,
    last: bool,
) -> Fut::Output
where
    Fut: Future,
{
    if last {
        return install.await;
    }
    let mut watched = progress.subscribe();
    tokio::pin!(install);
    loop {
        tokio::select! {
            result = &mut install => return result,
            changed = watched.changed() => {
                if changed.is_err() {
                    return install.await;
                }
                let complete = watched.borrow_and_update().stage == InstallStage::Complete;
                if complete {
                    progress.send_modify(|value| value.stage = InstallStage::Installing);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dusk_protocol::release::App;
    use parking_lot::Mutex;
    use std::sync::Arc;

    fn found(app: App, version: &str, blocked: Option<&str>) -> Found {
        Found {
            app,
            path: PathBuf::from(format!("/apps/{}", app.name())),
            version: Some(version.to_owned()),
            blocked: blocked.map(str::to_owned),
        }
    }

    /// Installs that succeed, except over the apps named in `failing`.
    async fn run(found: Vec<Found>, failing: &[App]) -> (Result<Installed>, Vec<App>) {
        let tried = Arc::new(Mutex::new(Vec::new()));
        let (progress, _) = watch::channel(InstallProgress::default());
        let failing = failing.to_vec();
        let seen = Arc::clone(&tried);
        let result = install_all("v0.79.0", found, progress, move |app, progress| {
            seen.lock().push(app.app);
            let fails = failing.contains(&app.app);
            async move {
                if fails {
                    anyhow::bail!("cannot replace the binary: Permission denied");
                }
                progress.send_modify(|value| value.stage = InstallStage::Complete);
                Ok(app.path)
            }
        })
        .await;
        let tried = tried.lock().clone();
        (result, tried)
    }

    #[tokio::test]
    async fn both_apps_are_updated_together() {
        let apps = vec![
            found(App::Terminal, "v0.78.1", None),
            found(App::Desktop, "v0.78.1", None),
        ];
        let (result, tried) = run(apps, &[]).await;
        let installed = result.unwrap();
        assert_eq!(tried, [App::Terminal, App::Desktop]);
        assert_eq!(
            installed.lines,
            [
                "Terminal 0.78.1 \u{2192} 0.79.0",
                "Desktop 0.78.1 \u{2192} 0.79.0"
            ]
        );
        assert!(installed.left.is_empty());
    }

    #[tokio::test]
    async fn without_the_other_app_only_this_one_is_updated() {
        let (result, tried) = run(vec![found(App::Terminal, "v0.78.1", None)], &[]).await;
        assert_eq!(tried, [App::Terminal]);
        assert_eq!(result.unwrap().lines, ["Terminal 0.78.1 \u{2192} 0.79.0"]);
    }

    #[tokio::test]
    async fn the_other_app_that_fails_is_named_with_the_way_out() {
        let apps = vec![
            found(App::Desktop, "v0.78.1", None),
            found(App::Terminal, "v0.78.1", None),
        ];
        let (result, _) = run(apps, &[App::Terminal]).await;
        let installed = result.unwrap();
        assert_eq!(
            installed.lines,
            [
                "Desktop 0.78.1 \u{2192} 0.79.0",
                "Terminal 0.78.1, not updated"
            ]
        );
        assert_eq!(
            installed.left,
            [
                "The terminal client is still on 0.78.1: cannot replace the binary: Permission \
              denied. To update it, run `duskcode --update`, or install.sh again."
            ]
        );
    }

    #[tokio::test]
    async fn a_failure_of_the_running_app_stops_before_the_other() {
        let apps = vec![
            found(App::Terminal, "v0.78.1", None),
            found(App::Desktop, "v0.78.1", None),
        ];
        let (result, tried) = run(apps, &[App::Terminal]).await;
        assert!(result.is_err());
        assert_eq!(tried, [App::Terminal]);
    }

    #[tokio::test]
    async fn a_current_app_is_skipped_and_a_blocked_one_is_left() {
        let apps = vec![
            found(App::Terminal, "v0.79.0", None),
            found(App::Desktop, "v0.78.1", Some("run install.sh")),
        ];
        let (result, tried) = run(apps, &[]).await;
        let installed = result.unwrap();
        assert!(tried.is_empty());
        assert_eq!(installed.lines[0], "Terminal 0.79.0, up to date");
        assert_eq!(
            installed.left,
            ["The desktop app is still on 0.78.1: run install.sh."]
        );
    }

    /// Both apps where the installers put them: the terminal client is replaced from a
    /// checked archive, the desktop app by its own updater (here a stand-in), and a
    /// machine without the desktop app updates the terminal client alone.
    #[cfg(unix)]
    #[tokio::test]
    async fn the_apps_in_their_folders_are_updated() {
        use super::super::super::{apps, update};
        use std::fs;
        let dir = crate::testing::temp_dir("update_both");
        let binary = dir.join("share/duskcode/bin/duskcode");
        apps::tests::fake_terminal(&binary, "0.78.1");
        let bundle = dir.join("Applications/Duskcode.app");
        apps::tests::fake_bundle(&bundle, "0.78.1");
        let name = format!("duskcode-{}", update::terminal_target());
        fs::create_dir_all(dir.join("work")).unwrap();
        let archive = update::tests::fake_archive(&dir.join("work"), &name, "999.0.0");
        let digest = dusk_protocol::text::sha256_hex(&archive);
        let install = |app: Found, progress: watch::Sender<InstallProgress>| {
            let (archive, digest, name) = (archive.clone(), digest.clone(), name.clone());
            async move {
                match app.app {
                    App::Terminal => {
                        update::put_terminal(
                            &archive, &digest, &name, &app.path, "v999.0.0", &progress,
                        )?;
                    }
                    App::Desktop => apps::tests::fake_bundle(&app.path, "999.0.0"),
                }
                Ok(app.path)
            }
        };
        let places = apps::Places {
            terminal: vec![binary.clone()],
            desktop: vec![dir.join("elsewhere/Duskcode.app"), bundle.clone()],
        };
        // As the desktop app runs it: itself first, then the terminal client it found.
        let found = vec![
            apps::find(&places, App::Desktop).unwrap(),
            apps::find(&places, App::Terminal).unwrap(),
        ];
        let (progress, _) = watch::channel(InstallProgress::default());
        let installed = install_all("v999.0.0", found, progress, install)
            .await
            .unwrap();
        assert_eq!(
            installed.lines,
            [
                "Desktop 0.78.1 \u{2192} 999.0.0",
                "Terminal 0.78.1 \u{2192} 999.0.0"
            ]
        );
        assert!(installed.left.is_empty());
        assert_eq!(apps::terminal_version(&binary).as_deref(), Some("v999.0.0"));
        assert_eq!(apps::bundle_version(&bundle).as_deref(), Some("v999.0.0"));

        apps::tests::fake_terminal(&binary, "0.78.1");
        let alone = apps::Places {
            terminal: vec![binary.clone()],
            desktop: vec![dir.join("elsewhere/Duskcode.app")],
        };
        assert_eq!(apps::find(&alone, App::Desktop), None);
        let found = vec![apps::find(&alone, App::Terminal).unwrap()];
        let (progress, _) = watch::channel(InstallProgress::default());
        let installed = install_all("v999.0.0", found, progress, install)
            .await
            .unwrap();
        assert_eq!(installed.lines, ["Terminal 0.78.1 \u{2192} 999.0.0"]);
        assert_eq!(apps::terminal_version(&binary).as_deref(), Some("v999.0.0"));
    }
}
