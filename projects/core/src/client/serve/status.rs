//! The status a client draws from, and the installing of an update.

use super::Server;
use crate::runtime::Runtime;
use anyhow::Result;
use dusk_protocol::{
    client::{Response, Status},
    release::InstallProgress,
};
use std::{path::PathBuf, sync::Arc};
use tokio::sync::{oneshot, watch};

pub(super) fn read_status(runtime: &Runtime, install: Option<InstallProgress>) -> Status {
    let config = runtime.config().current();
    let model = runtime.model();
    let provider = model
        .as_ref()
        .and_then(|choice| config.providers().get(&choice.provider_name));
    Status {
        model: model.as_ref().map(|choice| choice.name()),
        model_tiers: runtime.model_tiers(),
        discovering_model: runtime.discovering_model(),
        input_limit: runtime.input_limit(),
        context_policy: runtime.context_policy(),
        effort: config.effort(),
        mode: config.mode().to_owned(),
        approvals: config.approvals(),
        idle_screen_minutes: config.appearance().idle_screen_minutes,
        theme: dusk_protocol::theme::find(&config.appearance().theme)
            .id
            .to_owned(),
        edit_diffs: config.appearance().edit_diffs,
        answer_time: config.appearance().answer_time,
        message_time: config.appearance().message_time,
        composer_glow: config.appearance().composer_glow,
        link_previews: config.appearance().link_previews,
        ui_events: runtime.hooks().observed(),
        time_format: config.appearance().time_format,
        auto_compact_at: config
            .limits()
            .auto_compact
            .then_some(config.limits().auto_compact_percent),
        notifications: config.notifications(),
        sound_notifications: config.sound_notifications(),
        notification_sound: config.notification_sound().map(str::to_owned),
        open_files_with: config.open_files_with().map(str::to_owned),
        hide_keys: config.hide_keys(),
        // Read before the statuses: a server that settles in between still shows.
        mcp_starting: runtime.mcp_starting(),
        mcp: runtime.mcp_statuses(),
        plugins: runtime.plugins(),
        available_update: runtime.available_update(),
        installed_update: runtime.installed_update(),
        install,
        updated_builtin: runtime.updated_builtin().to_vec(),
        notices: runtime.notices().to_vec(),
        plugin_kinds: runtime.plugin_kinds(),
        missing_plugins: runtime.missing_plugins(),
        plugin_parts: runtime.plugin_parts(),
        plugin_buttons: runtime.plugin_buttons().offered(),
        limits: provider.and_then(|settings| crate::providers::Account::of(settings).limits()),
        provider_health: runtime.provider_health(),
        usage_url: provider.and_then(|settings| match &settings.kind {
            crate::config::ProviderType::Plugin(id) => {
                crate::providers::plugged::kind(id)?.spec.usage_url
            }
            crate::config::ProviderType::Builtin(_) => None,
        }),
        artifacts_dir: runtime.paths().artifacts_dir(),
        workspace_dir: runtime.paths().workspace_root().to_path_buf(),
    }
}

/// What a client whose scope does not reach the settings gets in place of the status:
/// nothing of this machine, and it never changes.
pub fn blank_status() -> Status {
    Status {
        model: None,
        model_tiers: Default::default(),
        discovering_model: false,
        input_limit: 0,
        context_policy: None,
        effort: None,
        mode: String::new(),
        approvals: dusk_protocol::config::ApprovalPolicy::Ask,
        idle_screen_minutes: 0,
        theme: String::new(),
        edit_diffs: false,
        answer_time: true,
        message_time: true,
        composer_glow: true,
        link_previews: true,
        ui_events: false,
        time_format: Default::default(),
        auto_compact_at: None,
        notifications: false,
        sound_notifications: false,
        notification_sound: None,
        open_files_with: None,
        hide_keys: true,
        mcp: Vec::new(),
        mcp_starting: false,
        plugins: Vec::new(),
        available_update: None,
        installed_update: None,
        install: None,
        updated_builtin: Vec::new(),
        notices: Vec::new(),
        plugin_kinds: Vec::new(),
        missing_plugins: Vec::new(),
        usage_url: None,
        plugin_parts: Arc::default(),
        plugin_buttons: Arc::default(),
        limits: None,
        provider_health: Vec::new(),
        artifacts_dir: PathBuf::new(),
        workspace_dir: PathBuf::new(),
    }
}

impl Server {
    /// Installs a release in the background; the reply comes once it is done, and the
    /// status shows how far it got meanwhile.
    pub(super) fn install_update(
        &self,
        tag: String,
        view: super::ErrorView,
        reply: oneshot::Sender<Response>,
    ) {
        let runtime = Arc::clone(&self.runtime);
        let status = Arc::clone(&self.status);
        status.send_modify(|status| status.install = Some(InstallProgress::default()));
        tokio::spawn(async move {
            let (sender, mut progress) = watch::channel(InstallProgress::default());
            let install = runtime.install_update_with_progress(&tag, sender);
            tokio::pin!(install);
            let result: Result<dusk_protocol::release::Installed> = loop {
                tokio::select! {
                    result = &mut install => break result,
                    changed = progress.changed() => {
                        if changed.is_ok() {
                            let now = *progress.borrow_and_update();
                            status.send_modify(|status| status.install = Some(now));
                        }
                    }
                }
            };
            let now = *progress.borrow();
            status.send_modify(|status| status.install = result.is_ok().then_some(now));
            let response = match result {
                Ok(installed) => Response::Installed(installed),
                Err(error) => Response::Error(view.text(&error)),
            };
            let _ = reply.send(response);
        });
    }

    pub(super) fn refresh_status(&self) {
        let mut status = read_status(&self.runtime, None);
        self.status.send_if_modified(|old| {
            // The install task writes its own field; it is never read here.
            status.install = old.install;
            let changed = *old != status;
            if changed {
                *old = status;
            }
            changed
        });
    }
}
