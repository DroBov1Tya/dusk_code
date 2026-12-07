//! The window shown when the core does not start. A start that failed because another
//! app of this machine is newer says so, with an Update now button that brings this app
//! and the other one to the newest version without the core, as `duskcode --update`
//! does; any other failure shows its error and Quit.

use crate::ui::Reported;
use std::sync::Arc;

use dusk_core::app;
use dusk_protocol::release::{InstallProgress, InstallStage, Installed};
use gpui_kit::{
    component::{
        ActiveTheme, IconName,
        button::{Button, ButtonVariants},
    },
    *,
};
use tokio::sync::watch;

use crate::ui::{Type, widgets};

enum Step {
    Idle,
    /// The stage of the running update, as words.
    Updating(&'static str),
    Done(Installed),
    Failed(String),
}

pub struct StartFailed {
    message: String,
    /// The failure is a version mismatch: an update is the way out.
    mismatch: bool,
    runtime: Arc<tokio::runtime::Runtime>,
    step: Step,
}

impl StartFailed {
    pub fn new(error: &anyhow::Error, runtime: Arc<tokio::runtime::Runtime>) -> Self {
        let (message, mismatch) = match app::find_mismatch(error) {
            Some(mismatch) => (mismatch.message(), true),
            None => (format!("{error:#}"), false),
        };
        Self {
            message,
            mismatch,
            runtime,
            step: Step::Idle,
        }
    }

    fn update(&mut self, cx: &mut Context<Self>) {
        self.step = Step::Updating("Looking for the newest version...");
        cx.notify();
        let (progress, mut stages) = watch::channel(InstallProgress::default());
        // The same check and install as `duskcode --update`: no core, no config parse.
        let task = self.runtime.spawn(async move {
            let paths = app::Paths::from_home()?;
            let info = app::check_update(app::configured_channel(&paths)).await?;
            if !info.to_install() {
                anyhow::ensure!(
                    !info.newer,
                    "{} is tagged, but its build is not on GitHub yet; try again in a few minutes",
                    info.latest
                );
                anyhow::bail!(
                    "this app is already the newest version on its channel ({}); the other app \
                     is newer than the newest release, so it has to be updated or reinstalled \
                     to the same version",
                    info.latest
                );
            }
            app::install_update_with_progress(&info.latest, progress).await
        });
        cx.spawn(async move |view, cx| {
            let stage_words = async {
                while stages.changed().await.is_ok() {
                    let words = match stages.borrow_and_update().stage {
                        InstallStage::Preparing => "Preparing...",
                        InstallStage::Downloading => "Downloading...",
                        InstallStage::Verifying => "Checking the download...",
                        InstallStage::Installing | InstallStage::Complete => "Installing...",
                    };
                    let shown = view.update(cx, |view, cx| {
                        view.step = Step::Updating(words);
                        cx.notify();
                    });
                    if shown.is_err() {
                        break;
                    }
                }
            };
            // The words follow until the update drops its progress, then the result shows.
            let (result, ()) = tokio::join!(task, stage_words);
            let result =
                result.unwrap_or_else(|error| Err(anyhow::anyhow!("the update stopped: {error}")));
            let _ = view.update(cx, |view, cx| {
                view.step = match result {
                    Ok(installed) => Step::Done(installed),
                    Err(error) => Step::Failed(format!("{error:#}")),
                };
                cx.notify();
            });
        })
        .detach();
    }
}

impl Render for StartFailed {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (background, foreground, muted) =
            (theme.background, theme.foreground, theme.muted_foreground);
        let lines = |text: &str| {
            div()
                .flex()
                .flex_col()
                .gap_2()
                .children(text.lines().map(|line| div().body().child(line.to_owned())))
        };
        let title = if self.mismatch {
            "Dusk Code could not start: another app on this Mac is newer"
        } else {
            "Dusk Code could not start"
        };
        let mut body = div()
            .size_full()
            .bg(background)
            .text_color(foreground)
            .p_8()
            .flex()
            .flex_col()
            .gap_6()
            .child(widgets::heading(title, cx))
            .child(lines(&self.message));
        let quit = Button::new("start-quit")
            .label("Quit")
            .on_press("start.quit", cx.listener(|_, _, _, cx| cx.quit()));
        let buttons = div().flex().gap_3();
        body = match &self.step {
            Step::Idle if self.mismatch => body.child(
                buttons
                    .child(
                        Button::new("start-update")
                            .primary()
                            .icon(IconName::ArrowDown)
                            .label("Update now")
                            .on_press(
                                "start.update",
                                cx.listener(|view, _, _, cx| view.update(cx)),
                            ),
                    )
                    .child(quit),
            ),
            Step::Idle => body.child(buttons.child(quit)),
            Step::Updating(words) => body.child(widgets::muted(*words, cx).px_0()),
            Step::Done(installed) => {
                let mut done = lines(&installed.lines.join("\n"));
                if !installed.left.is_empty() {
                    done = done.child(
                        div()
                            .text_color(muted)
                            .child(lines(&installed.left.join("\n"))),
                    );
                }
                body.child(done).child(
                    buttons
                        .child(
                            Button::new("start-restart")
                                .primary()
                                .icon(IconName::RefreshCw)
                                .label("Restart")
                                .on_press("start.restart", cx.listener(|_, _, _, cx| cx.restart())),
                        )
                        .child(quit),
                )
            }
            Step::Failed(error) => body
                .child(lines(&format!("Not updated: {error}")))
                .child(buttons.child(quit)),
        };
        body
    }
}

/// Shows `error` in a window of its own until it is closed.
pub fn show(
    error: anyhow::Error,
    runtime: Arc<tokio::runtime::Runtime>,
    look_file: std::path::PathBuf,
) {
    tracing::error!("the core did not start: {error:#}");
    gpui_kit::application()
        .with_assets(crate::ui::icons::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            crate::platform::icon::set_dock_icon();
            crate::platform::appimage::restart_from_image(cx);
            crate::ui::theme::init(look_file, cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::centered(size(px(720.), px(480.)), cx)),
                titlebar: Some(TitlebarOptions {
                    title: Some("duskcode".into()),
                    ..Default::default()
                }),
                app_id: Some(crate::platform::icon::APP_ID.to_owned()),
                icon: crate::platform::icon::window_icon(),
                ..Default::default()
            };
            let view = StartFailed::new(&error, runtime);
            if let Err(error) = gpui_kit::open_window(options, cx, |_, cx| cx.new(|_| view)) {
                tracing::error!("cannot open the window: {error:#}");
                cx.quit();
            }
            cx.on_window_closed(|cx, _| cx.quit()).detach();
        });
}
