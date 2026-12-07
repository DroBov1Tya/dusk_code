//! Two pages about the program itself: its updates, and what this window's process uses.

use crate::ui::Reported;
use dusk_protocol::{
    client::{Answer, Command},
    release::InstallStage,
    thread::short_size,
};
use gpui_kit::{
    component::{
        ActiveTheme, Disableable, IconName,
        button::{Button, ButtonVariants},
    },
    *,
};

use super::super::{SettingsPage, line, list};
use crate::{
    ui::{
        Type, controls,
        controls::{Fit, Height},
        widgets,
    },
    workspace::Workspace,
};

const RELEASES: &str = "https://github.com/DroBov1Tya/dusk_code/releases/tag/";

pub fn render(ws: &Workspace, page: SettingsPage, cx: &mut Context<Workspace>) -> Div {
    let muted = cx.theme().muted_foreground;
    let body = div().flex().flex_col().gap_6();
    if page == SettingsPage::Usage {
        let Some(report) = &ws.system else {
            return body.child(widgets::muted("Measuring...", cx).px_0());
        };
        let mut tiles = div().flex().flex_row().flex_wrap().gap_3();
        if let (Some(own), Some(total)) = (report.process, report.total()) {
            // Each tile names the window's own share and what the programs it started add.
            let parts = |own: String, children: Option<String>| match (&report.children, children) {
                (Some(started), Some(theirs)) => format!(
                    "Window and core {own}, {} {theirs}",
                    widgets::count(started.count as usize, "program")
                ),
                _ => "Window and core, nothing else running".to_owned(),
            };
            let cpu = |percent: f32| format!("{percent:.1}%");
            let theirs = report.children.map(|children| children.usage);
            tiles = tiles
                .child(controls::stat(
                    "Memory",
                    short_size(total.resident_bytes),
                    &parts(
                        short_size(own.resident_bytes),
                        theirs.map(|usage| short_size(usage.resident_bytes)),
                    ),
                    cx,
                ))
                .child(controls::stat(
                    "CPU",
                    cpu(total.cpu_percent),
                    &parts(
                        cpu(own.cpu_percent),
                        theirs.map(|usage| cpu(usage.cpu_percent)),
                    ),
                    cx,
                ));
        }
        tiles = tiles.child(controls::stat(
            "Chats",
            report.threads.to_string(),
            &widgets::count(report.messages as usize, "message"),
            cx,
        ));
        let disk = list(
            [
                line("Database", "Chats and their records", cx)
                    .child(figure(short_size(report.database_bytes + report.wal_bytes))),
                line("Pictures", "Kept for image cards", cx)
                    .child(figure(short_size(report.artifacts_bytes))),
                line("Logs", "Written on this machine only", cx)
                    .child(figure(short_size(report.logs_bytes))),
            ],
            cx,
        );
        return body
            .child(tiles)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(widgets::caption("On disk", cx).px_0().pt_0())
                    .child(disk),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        Button::new("usage-refresh")
                            .fit(Height::Form)
                            .outline()
                            .icon(IconName::RefreshCw)
                            .label("Measure again")
                            .on_press(
                                "settings.usage_refresh",
                                cx.listener(|ws, _, _, cx| ws.load_page(SettingsPage::Usage, cx)),
                            ),
                    )
                    .child(
                        Button::new("usage-reveal")
                            .fit(Height::Form)
                            .outline()
                            .icon(IconName::Folder)
                            .label("Show in Finder")
                            .tooltip("The folder with the database, pictures and logs")
                            .on_press(
                                "settings.usage_reveal",
                                cx.listener(|ws, _, _, cx| ws.reveal_data(cx)),
                            ),
                    )
                    .child(
                        Button::new("usage-clear-logs")
                            .fit(Height::Form)
                            .ghost()
                            .icon(IconName::Delete)
                            .label("Clear logs")
                            .tooltip("Empties the log files; chats and pictures stay")
                            .disabled(report.logs_bytes == 0)
                            .on_press(
                                "settings.clear_logs",
                                cx.listener(|ws, _, _, cx| ws.clear_logs(cx)),
                            ),
                    ),
            );
    }
    let Some(update) = &ws.update else {
        return body.child(widgets::muted("Asking GitHub...", cx).px_0());
    };
    let ahead = match (update.newer, update.commits_behind) {
        (false, _) => "Nothing newer on this channel".to_owned(),
        (true, Some(count)) => format!(
            "{} ahead of this one",
            widgets::count(count as usize, "commit")
        ),
        (true, None) => "Newer than this one".to_owned(),
    };
    let checked =
        ws.update_checked
            .map_or_else(String::new, |at| match at.elapsed().as_secs() / 60 {
                0 => "Checked just now".to_owned(),
                minutes => format!("Checked {} ago", widgets::count(minutes as usize, "minute")),
            });
    let dev = update.channel == dusk_protocol::release::Channel::Dev;
    let tag = update.latest.clone();
    let notes = format!("{RELEASES}{tag}");
    let mut body = body.child(list(
        [
            line(
                "This version",
                &format!("{:?} channel", update.channel).to_lowercase(),
                cx,
            )
            .child(figure(update.current.clone())),
            line("Latest", &ahead, cx).child(figure(update.latest.clone())),
            line("Last check", &checked, cx).child(
                Button::new("update-check")
                    .fit(Height::Form)
                    .outline()
                    .icon(IconName::RefreshCw)
                    .label("Check again")
                    .on_press(
                        "settings.update_check",
                        cx.listener(|ws, _, _, cx| ws.load_page(SettingsPage::Updates, cx)),
                    ),
            ),
            super::super::setting(ws, dusk_protocol::config::SettingRow::DevBuilds, cx).child(
                gpui_kit::component::switch::Switch::new("update-dev")
                    .checked(dev)
                    .on_click(cx.listener(|ws, on: &bool, _, cx| {
                        crate::ui::reported::report("settings.update_channel", cx);
                        ws.set_channel(*on, cx)
                    })),
            ),
            line("Changelog", "What the latest release brings", cx).child(
                Button::new("changelog")
                    .fit(Height::Form)
                    .outline()
                    .icon(IconName::ExternalLink)
                    .label("Open")
                    .on_press(
                        "settings.changelog",
                        cx.listener(move |_, _, _, cx| cx.open_url(&notes)),
                    ),
            ),
        ]
        .into_iter()
        .chain(applications_list(cx)),
        cx,
    ));
    // The terminal client shares the config and the database: an install brings it along.
    if update.apps.len() > 1 {
        body = body.child(
            div().flex().flex_col().gap_1().px_1().children(
                update
                    .app_lines()
                    .into_iter()
                    .map(|line| div().small().text_color(muted).child(line)),
            ),
        );
    }
    if let Some(tag) = ws.update_ready.clone() {
        body = body.child(
            div().flex().items_center().gap_3().child(
                Button::new("update-restart")
                    .fit(Height::Form)
                    .primary()
                    .icon(IconName::RefreshCw)
                    .label(format!("Restart into {tag}"))
                    .on_press(
                        "settings.update_restart",
                        cx.listener(|_, _, _, cx| cx.restart()),
                    ),
            ),
        );
    } else if let Some(progress) = &ws.status.install {
        let stage = match progress.stage {
            InstallStage::Preparing => "Preparing",
            InstallStage::Downloading => "Downloading",
            InstallStage::Verifying => "Checking the download",
            InstallStage::Installing => "Installing",
            InstallStage::Complete => "Installed; restart to use it",
        };
        body = body.child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .px_1()
                .child(crate::ui::spinner(cx))
                .child(div().small().text_color(muted).child(stage)),
        );
    } else if update.to_install() && dusk_core::app::running_bundle().is_some() {
        // The app replaces itself: the release's app (its AppImage on Linux) is checked
        // against its digest, on macOS its signature too, put in place beside this one,
        // and taken on the next start.
        let install = tag.clone();
        body = body.child(
            div().flex().child(
                Button::new("update-install")
                    .fit(Height::Form)
                    .primary()
                    .icon(IconName::ArrowDown)
                    .label(format!("Install {tag}"))
                    .disabled(!update.ready)
                    .tooltip(if update.ready {
                        "Downloads it and puts it in place; restart to use it"
                    } else {
                        "Its build is not ready yet"
                    })
                    .on_press(
                        "settings.update_install",
                        cx.listener(move |ws, _, _, cx| ws.install_update_now(install.clone(), cx)),
                    ),
            ),
        );
    } else if update.newer {
        // Not run from the app bundle, as in development: the release page has the app.
        let page = format!("{RELEASES}{tag}");
        let mut row = div().flex().items_center().gap_3().child(
            Button::new("update-download")
                .fit(Height::Form)
                .primary()
                .icon(IconName::ExternalLink)
                .label(format!("Get {tag}"))
                .on_press(
                    "settings.update_download",
                    cx.listener(move |_, _, _, cx| cx.open_url(&page)),
                ),
        );
        if cfg!(target_os = "linux") {
            row = row.child(
                div()
                    .small()
                    .text_color(muted)
                    .child("Updates install from the AppImage; this build is not run as one."),
            );
        }
        body = body.child(row);
    } else {
        body = body.child(widgets::muted("This is the newest version.", cx).px_1());
    }
    body
}

/// The row that takes the AppImage off the applications list on Linux, or puts it back.
fn applications_list(cx: &mut Context<Workspace>) -> Option<Div> {
    if !dusk_core::app::desktop_entry::offered() {
        return None;
    }
    let listed = dusk_core::app::Paths::from_home()
        .is_ok_and(|paths| dusk_core::app::desktop_entry::listed(&paths));
    let (label, hint) = match listed {
        true => (
            "Remove from applications",
            "Duskcode is in the desktop's app menu",
        ),
        false => (
            "Add to applications",
            "Duskcode is not in the desktop's app menu",
        ),
    };
    Some(
        line("Applications list", hint, cx).child(
            Button::new("applications-list")
                .fit(Height::Form)
                .outline()
                .label(label)
                .on_press(
                    "settings.applications_list",
                    cx.listener(move |ws, _, _, cx| ws.set_listed(!listed, cx)),
                ),
        ),
    )
}

/// A measured value at a row's right end, in the medium weight so it reads as the answer.
fn figure(text: String) -> Div {
    div().body().font_weight(FontWeight::MEDIUM).child(text)
}

impl Workspace {
    /// Asks the core for what a settings page shows.
    pub fn load_page(&mut self, page: SettingsPage, cx: &mut Context<Self>) {
        match page {
            SettingsPage::Usage => self.core.call(
                cx,
                |client| async move { client.system_report().await },
                |ws, result, cx| match result {
                    Ok(report) => {
                        ws.system = Some(report);
                        cx.notify();
                    }
                    Err(error) => ws.fail(error, cx),
                },
            ),
            SettingsPage::Updates => self.core.call(
                cx,
                |client| async move { client.command(Command::Update { channel: None }).await },
                |ws, result, cx| match result {
                    Ok(Answer::Update(info)) => {
                        ws.update = Some(info);
                        ws.update_checked = Some(std::time::Instant::now());
                        cx.notify();
                    }
                    Ok(_) => {}
                    Err(error) => ws.fail(error, cx),
                },
            ),
            SettingsPage::AboutMe => self.load_about_me(cx),
            SettingsPage::Models => self.load_models(cx),
            SettingsPage::Voice => {
                if self.voice.is_none() {
                    self.load_voice(cx);
                }
                self.load_voice_models(cx);
            }
            SettingsPage::Secrets => self.load_secrets(cx),
            SettingsPage::Permissions => self.watch_permissions(cx),
            SettingsPage::StoreSources => self.load_repositories(cx),
            _ => {}
        }
    }

    /// Switches the update channel and asks again what is newest on it.
    fn set_channel(&mut self, dev: bool, cx: &mut Context<Self>) {
        let channel = if dev { "dev" } else { "stable" }.to_owned();
        self.core.call(
            cx,
            move |client| async move {
                client
                    .command(Command::Update {
                        channel: Some(channel),
                    })
                    .await
            },
            |ws, result, cx| match result {
                Ok(Answer::Update(info)) => {
                    ws.update = Some(info);
                    ws.update_checked = Some(std::time::Instant::now());
                    cx.notify();
                }
                Ok(_) => {}
                Err(error) => ws.fail(error, cx),
            },
        );
    }

    /// Puts the app in the applications list or takes it off, off the main thread.
    fn set_listed(&mut self, listed: bool, cx: &mut Context<Self>) {
        let done = cx.background_spawn(async move {
            let paths = dusk_core::app::Paths::from_home()?;
            match listed {
                true => dusk_core::app::desktop_entry::add(&paths),
                false => dusk_core::app::desktop_entry::remove(&paths),
            }
        });
        cx.spawn(async move |ws, cx| {
            let result = done.await;
            let _ = ws.update(cx, |ws, cx| match result {
                Ok(()) => cx.notify(),
                Err(error) => ws.fail(error, cx),
            });
        })
        .detach();
    }

    /// Opens the folder the records and logs are kept in.
    fn reveal_data(&mut self, cx: &mut Context<Self>) {
        match dusk_core::app::Paths::from_home() {
            Ok(paths) => cx.reveal_path(paths.config_root()),
            Err(error) => self.fail(error, cx),
        }
    }

    fn clear_logs(&mut self, cx: &mut Context<Self>) {
        self.core.call(
            cx,
            |client| async move { client.settings().clear_logs().await },
            |ws, result, cx| match result {
                Ok(freed) => {
                    ws.toast(format!("Cleared {} of logs", short_size(freed)), cx);
                    ws.load_page(SettingsPage::Usage, cx);
                }
                Err(error) => ws.fail(error, cx),
            },
        );
    }
}

impl Workspace {
    /// Installs the release now, on the user's word; the rail and this page then offer
    /// the restart into it.
    fn install_update_now(&mut self, tag: String, cx: &mut Context<Self>) {
        self.update_tried = Some(tag.clone());
        let asked = tag.clone();
        // With this app current, the install brings only the terminal client along.
        let restart = self.update.as_ref().is_none_or(|update| update.newer);
        self.core.call(
            cx,
            move |client| async move { client.install_update(&asked).await },
            move |ws, result, cx| {
                match result {
                    Ok(installed) => ws.installed(installed, restart.then_some(tag), true, cx),
                    Err(error) => ws.fail(error, cx),
                }
                cx.notify();
            },
        );
    }

    /// Says what an install did, or after one in the background only what it left old;
    /// `restart` is the version this app restarts into.
    fn installed(
        &mut self,
        installed: dusk_protocol::release::Installed,
        restart: Option<String>,
        asked: bool,
        cx: &mut Context<Self>,
    ) {
        if restart.is_some() {
            self.update_ready = restart;
        }
        if !asked && installed.left.is_empty() {
            return;
        }
        let mut said = if asked { installed.lines } else { Vec::new() };
        said.extend(installed.left);
        self.toast(said.join("\n"), cx);
    }

    /// Fetches the release the core found, once, when the app can replace itself: the new
    /// copy waits in place and a button in the sidebar restarts into it.
    pub fn fetch_update(&mut self, cx: &mut Context<Self>) {
        // The terminal client's update replaced this app while it runs: offer the restart.
        if self.update_ready.is_none()
            && let Some(tag) = self.status.installed_update.clone()
        {
            self.update_ready = Some(tag);
        }
        let Some(tag) = self.status.available_update.clone() else {
            return;
        };
        if self.status.install.is_some()
            || self.update_tried.as_deref() == Some(tag.as_str())
            || dusk_core::app::running_bundle().is_none()
        {
            return;
        }
        self.update_tried = Some(tag.clone());
        let asked = tag.clone();
        self.core.call(
            cx,
            move |client| async move { client.install_update(&asked).await },
            move |ws, result, cx| {
                match result {
                    Ok(installed) => ws.installed(installed, Some(tag), false, cx),
                    Err(error) => tracing::warn!("background update failed: {error:#}"),
                }
                cx.notify();
            },
        );
    }
}
