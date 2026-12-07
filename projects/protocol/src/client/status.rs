//! The status a client draws from.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use crate::config::{ApprovalPolicy, ContextPolicy, McpStatus, PluginInfo};
use crate::model::Effort;
use crate::release::InstallProgress;

/// How a sign-in to a kind of provider stands.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SignIn {
    #[default]
    SignedOut,
    /// The browser has the sign-in page; the core waits for it to come back.
    Waiting,
    SignedIn {
        /// The account, as the plugin names it.
        account: String,
    },
    /// The last sign-in did not complete, and why.
    Failed(String),
}

/// A kind of provider a plugin that is on brings, for the connect form.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginKind {
    /// The id a provider's `kind:` names.
    pub id: String,
    pub plugin: String,
    pub spec: crate::plugin::KindSpec,
    /// How its sign-in stands; signed out for a `key` kind.
    #[serde(default)]
    pub sign_in: SignIn,
}

/// Providers of the config whose kind no plugin that is on brings: they are kept as they
/// are and work again once the plugin is.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MissingPlugin {
    /// The Workshop's name of the plugin, when the kind is known to have moved to one.
    pub plugin: Option<String>,
    /// What to tell the user, such as "Install the OpenAI plugin from the Workshop to keep
    /// using your ChatGPT account".
    pub notice: String,
    pub providers: Vec<String>,
}

/// Everything a client shows that changes without being asked: sent again whole
/// whenever any of it changes.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Status {
    /// The model threads talk to, as `provider/model`.
    pub model: Option<String>,
    /// The models of the subagent tiers strong, default and weak; an unset one is the
    /// asking chat's model.
    #[serde(default)]
    pub model_tiers: crate::config::TierStates,
    /// The core is still looking for a model over the network.
    pub discovering_model: bool,
    pub input_limit: u64,
    pub context_policy: Option<ContextPolicy>,
    pub effort: Option<Effort>,
    pub mode: String,
    pub approvals: ApprovalPolicy,
    pub idle_screen_minutes: u32,
    /// The id of the chosen theme, from `theme::THEMES`; an unknown one is the default.
    #[serde(default)]
    pub theme: String,
    /// Whether the graphical clients draw what each edit changed under its step
    /// (`appearance.edit_diffs`); the terminal client always does.
    #[serde(default)]
    pub edit_diffs: bool,
    /// Whether the graphical clients show, under the pointer, when a turn's final answer
    /// was received (`appearance.answer_time`).
    #[serde(default = "crate::config::yes")]
    pub answer_time: bool,
    /// Whether the graphical clients show, under the pointer, when each of the user's
    /// messages was sent (`appearance.message_time`).
    #[serde(default = "crate::config::yes")]
    pub message_time: bool,
    /// Whether the graphical clients light the message box up while it is written in
    /// (`appearance.composer_glow`).
    #[serde(default = "crate::config::yes")]
    pub composer_glow: bool,
    /// Whether the graphical clients show a web link's page title and description under
    /// the pointer, which the core fetches (`appearance.link_previews`).
    #[serde(default = "crate::config::yes")]
    pub link_previews: bool,
    /// Whether a plugin that is on observes usage events, so clients report the controls
    /// pressed (`Request::Pressed`); off, they report nothing.
    #[serde(default)]
    pub ui_events: bool,
    /// How the graphical clients write when a message was sent or an answer received
    /// (`appearance.time_format`).
    #[serde(default)]
    pub time_format: crate::config::TimeFormat,
    /// The share of the input limit, in percent, at which the core compacts a chat's
    /// context on its own; none while auto-compaction is off.
    #[serde(default = "auto_compact_at")]
    pub auto_compact_at: Option<u64>,
    /// Whether clients notify at all.
    pub notifications: bool,
    pub sound_notifications: bool,
    /// The system sound a notification plays, by its file's name without the extension,
    /// such as `Glass` (`notification_sound`); `None` plays the default.
    #[serde(default)]
    pub notification_sound: Option<String>,
    /// The editor a click on a file in the chat opens it in, by its id, such as `vscode`
    /// (`open_files_with`); `None` leaves it to the system.
    #[serde(default)]
    pub open_files_with: Option<String>,
    /// Whether clients draw the keys and tokens found in a chat's text hidden, each
    /// revealed by a click (`text::find_keys`). Logs hide them whatever this says.
    #[serde(default = "crate::config::yes")]
    pub hide_keys: bool,
    pub mcp: Vec<McpStatus>,
    pub mcp_starting: bool,
    pub plugins: Vec<PluginInfo>,
    /// The newer release found on the update channel.
    pub available_update: Option<String>,
    /// A newer version of this app was put in place while it runs, such as by the other
    /// app's update: a restart starts it.
    #[serde(default)]
    pub installed_update: Option<String>,
    /// How far an update install got, while one runs or once it is done.
    pub install: Option<InstallProgress>,
    /// Shipped files this start brought to the build's version.
    pub updated_builtin: Vec<String>,
    /// Notes for the user from this start, each said once ever, such as a setting in the
    /// config that needs a plugin now.
    #[serde(default)]
    pub notices: Vec<String>,
    /// The kinds of provider the plugins that are on bring, with how their sign-in stands.
    #[serde(default)]
    pub plugin_kinds: Vec<PluginKind>,
    /// Saved providers that wait for a plugin to bring their kind.
    #[serde(default)]
    pub missing_plugins: Vec<MissingPlugin>,
    /// Where the account of the selected model's provider shows what it used, when its
    /// kind names a page.
    #[serde(default)]
    pub usage_url: Option<String>,
    /// The parts switched-on plugins add to the window.
    #[serde(default)]
    pub plugin_parts: std::sync::Arc<Vec<crate::plugin::Part>>,
    /// The buttons switched-on plugins add to the window.
    #[serde(default)]
    pub plugin_buttons: std::sync::Arc<Vec<crate::plugin::Button>>,
    /// The rate limits of the current model's account, when its provider reports them.
    #[serde(default)]
    pub limits: Option<crate::model::RateLimits>,
    /// How the calls to each configured provider went, by name; a provider not asked
    /// since the core started is missing.
    #[serde(default)]
    pub provider_health: Vec<crate::model::ProviderHealth>,
    /// Where pictures of messages and tool results are kept.
    pub artifacts_dir: PathBuf,
    /// Where a chat without a project works: the root of the workspace folders.
    pub workspace_dir: PathBuf,
}

fn auto_compact_at() -> Option<u64> {
    Some(crate::thread::AUTO_COMPACT_PERCENT)
}
