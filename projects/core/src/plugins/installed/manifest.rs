//! `plugin.yml`, what a plugin says it brings. Unknown fields are refused, so a typo
//! shows up as an error instead of a part that silently does nothing.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Component, Path},
};

use anyhow::{Context, Result, ensure};
use dusk_protocol::plugin::{
    ButtonPlace, Client, MAX_TEXT, Network, Opens, Os, Permissions, Place, ProjectAccess, Provides,
    allows, runs_here,
};
use serde::Deserialize;

use super::super::{
    broker::Origin,
    interface::{self, Interface},
    ui::icon,
};
use super::fields;
pub use super::fields::SettingConfig;
use crate::config::{McpServerConfig, ProviderConfig};

pub const MANIFEST_FILE: &str = "plugin.yml";
const MAX_MANIFEST_BYTES: u64 = 64 * 1024;
const MAX_TITLE: usize = 60;

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    /// The same as the plugin's folder.
    pub name: String,
    #[serde(default)]
    pub version: String,
    /// What clients call the plugin, such as on its tab in Settings; its name when left out.
    pub title: Option<String>,
    /// The Dusk Code version it was written for.
    pub duskcode_version: Option<String>,
    #[serde(default)]
    pub description: String,
    /// The systems its programs are built for; all when empty.
    #[serde(default)]
    pub platforms: Vec<Os>,
    /// The clients it is for; all when empty, the desktop app alone for an interface.
    /// Names this build does not know are left out.
    #[serde(default, deserialize_with = "dusk_protocol::plugin::known_clients")]
    pub clients: Vec<Client>,
    /// Settings the user gives it under `plugins:` in the config, such as a token, and
    /// how its tab in Settings edits them; see [`super::fields`].
    #[serde(default)]
    pub settings: Vec<SettingConfig>,
    /// What it may do besides running in its own folder; its `keys` are settings that are
    /// secrets, typed in each session and never written to any file.
    #[serde(default)]
    pub permissions: Permissions,
    /// Providers on the protocols the core speaks, under names of their own.
    #[serde(default)]
    pub providers: BTreeMap<String, ProviderConfig>,
    /// MCP servers, the way to add tools; `./` in a command is the plugin's folder.
    #[serde(default)]
    pub mcp: BTreeMap<String, McpServerConfig>,
    #[serde(default)]
    pub hooks: Vec<HookConfig>,
    /// A program the core keeps running that brings the user in from elsewhere, such as
    /// a chat bot; it talks to the core over its stdin and stdout.
    pub platform: Option<Command>,
    /// A program that draws parts of the window with the host's widgets.
    pub ui: Option<Ui>,
    /// The contracts its program serves, such as pull requests and CI for some hosts.
    pub provides: Option<Provides>,
    /// A program that opens its own window as a whole desktop interface.
    pub interface: Option<Interface>,
    /// Buttons it adds to the window, each with one action.
    #[serde(default)]
    pub buttons: Vec<ButtonConfig>,
    /// A program of its own every confined command of the agent starts through, outside
    /// the plugin's sandbox (`tools::console::wrapper`); needs `wrap_commands`.
    pub command_wrapper: Option<Vec<String>>,
}

/// A button in one of the window's places and what a press of it does.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ButtonConfig {
    /// `[a-z0-9-]`, unique among the plugin's buttons.
    pub id: String,
    pub title: String,
    /// A longer line shown on hover.
    pub tooltip: Option<String>,
    /// An SVG file in the plugin's folder.
    pub icon: Option<String>,
    pub place: ButtonPlace,
    pub action: ButtonAction,
    /// Seconds a `run` action may take.
    #[serde(default = "default_press_timeout")]
    pub timeout: u64,
    /// Narrows the plugin's platforms; all of them when empty.
    #[serde(default)]
    pub platforms: Vec<Os>,
    /// The icon's text, once checked.
    #[serde(skip)]
    pub svg: Option<String>,
}

/// What a press does: exactly one of these.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ButtonAction {
    /// Runs a program of the plugin, confined like its others. `{project}`, `{thread}`
    /// and `{file}` in a word are replaced by the press's context.
    Run(Vec<String>),
    /// Opens one of the plugin's own parts.
    Open(String),
    /// Sends a text, such as a slash command, to the open chat.
    Prompt(String),
    /// Opens an `http` or `https` link in the user's browser.
    Url(String),
    /// Starts a program of the plugin that opens a window of its own and talks to the
    /// core as a client, as an interface does, beside the app's window. The words are
    /// filled as a `run`'s. Only the desktop app starts it.
    Window(Vec<String>),
}

impl ButtonConfig {
    pub fn offered_here(&self) -> bool {
        runs_here(&self.platforms)
    }
}

/// The interface process and the parts it draws.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ui {
    pub command: Vec<String>,
    pub parts: Vec<PartConfig>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PartConfig {
    /// `[a-z0-9-]`, unique within the plugin.
    pub id: String,
    pub title: String,
    /// An SVG file in the plugin's folder.
    pub icon: Option<String>,
    pub place: Place,
    pub opens: Opens,
    /// Narrows the plugin's platforms; all of them when empty.
    #[serde(default)]
    pub platforms: Vec<Os>,
    /// The icon's text, once checked.
    #[serde(skip)]
    pub svg: Option<String>,
}

impl PartConfig {
    pub fn offered_here(&self) -> bool {
        runs_here(&self.platforms)
    }
}

/// A program run when `event` happens. It reads the event as JSON on stdin and may
/// answer on stdout; see [`super::super::hooks`].
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HookConfig {
    pub event: HookEvent,
    /// For tool events, the tools it is run for; every tool when left out.
    #[serde(default)]
    pub tools: Vec<String>,
    pub command: Vec<String>,
    /// Seconds it may take; a hook that takes longer counts as failed.
    #[serde(default = "default_timeout")]
    pub timeout: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HookEvent {
    TurnStart,
    UserMessage,
    BeforeTool,
    AfterTool,
    TurnEnd,
    /// Usage events, in batches; needs `observe_events`. See `hooks::Hooks::record`.
    Telemetry,
}

/// A command line: the program, then its arguments.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Command {
    pub command: Vec<String>,
}

fn default_timeout() -> u64 {
    10
}

fn default_press_timeout() -> u64 {
    30
}

impl Manifest {
    /// Reads `plugin.yml` in `folder`, whose name the plugin must carry.
    pub fn load(folder: &Path) -> Result<Self> {
        let file = folder.join(MANIFEST_FILE);
        let bytes = crate::init::files::read_regular(&file, MAX_MANIFEST_BYTES)
            .with_context(|| format!("cannot read {}", file.display()))?;
        let mut manifest: Self = serde_saphyr::from_slice(&bytes).context("invalid plugin.yml")?;
        let folder_name = folder.file_name().and_then(|name| name.to_str());
        ensure!(
            folder_name == Some(manifest.name.as_str()),
            "plugin.yml names {}, but its folder is {}",
            manifest.name,
            folder_name.unwrap_or("?")
        );
        ensure!(
            crate::init::paths::is_plain_folder_name(&manifest.name),
            "invalid plugin name {}",
            manifest.name
        );
        if let Some(wanted) = &manifest.interface {
            let others = interface::Others {
                provides: manifest.provides.is_some(),
                platform: manifest.platform.is_some(),
                ui: manifest.ui.is_some(),
            };
            interface::check(wanted, &manifest.clients, others)?;
        }
        check_provides(&manifest)?;
        check_wrapper(&manifest)?;
        let keys = manifest.secrets().collect();
        fields::check(&manifest.settings, &keys)?;
        check_permissions(&manifest.permissions, &manifest.settings)?;
        check_telemetry(&manifest)?;
        for hook in &manifest.hooks {
            ensure!(!hook.command.is_empty(), "a hook has no command");
            ensure!(
                (1..=600).contains(&hook.timeout),
                "a hook's timeout is 1 to 600 seconds"
            );
        }
        if let Some(platform) = &manifest.platform {
            ensure!(!platform.command.is_empty(), "the platform has no command");
        }
        if let Some(ui) = &mut manifest.ui {
            check_ui(ui, folder, &manifest.platforms)?;
        }
        check_buttons(&mut manifest, folder)?;
        // An action is pressed as a button is, by its key.
        if let Some(button) = manifest.buttons.iter().find(|button| {
            manifest
                .settings
                .iter()
                .any(|setting| !setting.holds_value() && setting.key() == button.id)
        }) {
            anyhow::bail!("the button {} is also the key of an action", button.id);
        }
        Ok(manifest)
    }

    fn runs(&self) -> impl Iterator<Item = &Vec<String>> {
        let buttons = self
            .buttons
            .iter()
            .filter_map(|button| match &button.action {
                ButtonAction::Run(command) | ButtonAction::Window(command) => Some(command),
                _ => None,
            });
        let actions = self.settings.iter().filter_map(|setting| match setting {
            SettingConfig::Field(field) => field.run.as_ref(),
            SettingConfig::Name(_) => None,
        });
        buttons.chain(actions)
    }

    /// Whether a button of it opens a window of the plugin's own.
    pub fn opens_windows(&self) -> bool {
        self.buttons
            .iter()
            .any(|button| matches!(button.action, ButtonAction::Window(_)))
    }

    /// What the user agrees to for its windows, when a button opens one: what an
    /// interface's window is agreed to, since the program is attached the same way.
    pub fn window_consent(&self) -> Vec<String> {
        match self.opens_windows() && self.interface.is_none() {
            true => vec![
                "open windows of its own from its buttons, where it acts as you: it reads \
                 and writes your chats, settings, projects and Git"
                    .to_owned(),
                "reach any address on the internet from its windows: the system cannot hold \
                 a web view to the plugin's network rules"
                    .to_owned(),
            ],
            false => Vec::new(),
        }
    }

    /// The consent line of its buttons: the places it adds them to, each once.
    pub fn button_consent(&self) -> Option<String> {
        let places: BTreeSet<ButtonPlace> = self.buttons.iter().map(|b| b.place).collect();
        let names: Vec<&str> = places.into_iter().map(ButtonPlace::label).collect();
        (!names.is_empty()).then(|| format!("add buttons to: {}", names.join(", ")))
    }

    /// The names of its keys, the settings that are secrets.
    pub fn secrets(&self) -> impl Iterator<Item = &String> {
        self.permissions.keys.iter().map(|key| &key.name)
    }

    /// Whether it is built for this system.
    pub fn runs_here(&self) -> bool {
        runs_here(&self.platforms)
    }

    /// The command lines of its own programs, its platform, panel, contract, interface,
    /// hooks, command wrapper and buttons, sorted and each once, as the store lists them.
    pub fn programs(&self) -> Vec<String> {
        let lines = self
            .platform
            .iter()
            .map(|platform| &platform.command)
            .chain(self.ui.iter().map(|ui| &ui.command))
            .chain(self.provides.iter().map(|provides| &provides.command))
            .chain(self.interface.iter().map(|interface| &interface.command))
            .chain(self.hooks.iter().map(|hook| &hook.command))
            .chain(self.command_wrapper.iter())
            .chain(self.runs())
            .map(|command| command.join(" "));
        lines.collect::<BTreeSet<_>>().into_iter().collect()
    }

    /// Whether it runs programs of its own, which then run confined.
    pub fn runs_programs(&self) -> bool {
        !self.mcp.is_empty()
            || !self.hooks.is_empty()
            || self.platform.is_some()
            || self.ui.is_some()
            || self.provides.is_some()
            || self.interface.is_some()
            || self.runs().next().is_some()
    }
}

/// A wrapper is a program of the plugin's own and is agreed to as `wrap_commands`.
fn check_wrapper(manifest: &Manifest) -> Result<()> {
    let wraps = manifest.permissions.wrap_commands;
    match &manifest.command_wrapper {
        None => ensure!(
            !wraps,
            "permissions wrap_commands is only for a plugin with a command_wrapper"
        ),
        Some(wrapper) => {
            ensure!(wraps, "a command_wrapper needs permissions wrap_commands");
            ensure!(
                wrapper
                    .first()
                    .is_some_and(|program| program.starts_with("./")),
                "the command_wrapper is a program in the plugin's folder: ./ and its path"
            );
        }
    }
    Ok(())
}

const MAX_HOSTS: usize = 16;
const MAX_VERSIONS: usize = 4;

fn check_provides(manifest: &Manifest) -> Result<()> {
    ensure!(
        !manifest.permissions.keychain,
        "permissions keychain is no longer granted: a plugin never reads the keychain"
    );
    let Some(provides) = &manifest.provides else {
        ensure!(
            manifest.permissions.project == ProjectAccess::None,
            "permissions project is only for a plugin that provides a contract"
        );
        return Ok(());
    };
    ensure!(
        manifest.mcp.is_empty()
            && manifest.hooks.is_empty()
            && manifest.platform.is_none()
            && manifest.ui.is_none()
            && manifest.interface.is_none(),
        "a plugin that provides a contract cannot also have mcp, hooks, a platform, ui or an interface (yet)"
    );
    ensure!(
        manifest.buttons.is_empty(),
        "a plugin that provides a contract cannot also have buttons (yet)"
    );
    if let Some(name) = provides.unknown.keys().next() {
        anyhow::bail!("this duskcode does not know the contract `{name}`; update duskcode");
    }
    ensure!(
        !provides.command.is_empty() && provides.command.iter().all(|part| !part.is_empty()),
        "provides needs a command"
    );
    if let Some(forge) = &provides.forge {
        ensure!(
            (1..=MAX_VERSIONS).contains(&forge.versions.len()) && !forge.versions.contains(&0),
            "forge versions are 1 to {MAX_VERSIONS} positive numbers"
        );
        ensure!(
            (1..=MAX_HOSTS).contains(&forge.hosts.len()),
            "forge hosts are 1 to {MAX_HOSTS} names"
        );
        let mut seen = BTreeSet::new();
        for host in &forge.hosts {
            ensure!(
                is_forge_host(host),
                "not a host name for forge hosts: {host}"
            );
            ensure!(seen.insert(host), "the forge host {host} is named twice");
        }
    }
    if let Some(problem) = provides
        .provider
        .as_ref()
        .and_then(|provider| provider.problem())
    {
        anyhow::bail!("{problem}");
    }
    Ok(())
}

/// A lowercase DNS name with a dot: no wildcard, IP literal, port or `localhost`.
pub(crate) fn is_forge_host(host: &str) -> bool {
    host.len() <= 253
        && host.contains('.')
        && host != "localhost"
        && !host.bytes().all(|b| b.is_ascii_digit() || b == b'.')
        && host
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'-')
        && host
            .split('.')
            .all(|label| !label.is_empty() && !label.starts_with('-') && !label.ends_with('-'))
}

/// A telemetry hook is agreed to as `observe_events`, and the permission is for one.
fn check_telemetry(manifest: &Manifest) -> Result<()> {
    let observes = manifest
        .hooks
        .iter()
        .any(|hook| hook.event == HookEvent::Telemetry);
    ensure!(
        observes == manifest.permissions.observe_events,
        "a telemetry hook goes with permissions observe_events, and only it"
    );
    Ok(())
}

fn check_permissions(permissions: &Permissions, settings: &[SettingConfig]) -> Result<()> {
    let mut origins = Vec::new();
    for place in &permissions.network {
        match place {
            Network::Origin(origin) => origins.push(Origin::parse(origin)?),
            Network::FromSetting { from_setting } => ensure!(
                settings.iter().any(|setting| setting.key() == from_setting
                    && setting.kind() == dusk_protocol::config::FieldKind::Url),
                "network from_setting names {from_setting}, which is not a url setting"
            ),
        }
    }
    for program in &permissions.exec {
        if let Some(connector) = dusk_protocol::plugin::connector_program(program) {
            ensure!(
                crate::init::paths::is_plain_folder_name(connector),
                "exec names a connector by its name, such as connector:pentacore: {program}"
            );
            continue;
        }
        ensure!(
            !program.is_empty() && !program.contains(['/', '\\']) && program != "..",
            "exec names a program, such as xcrun, not a path: {program}"
        );
    }
    for folder in permissions
        .read
        .iter()
        .chain(&permissions.write)
        .chain(&permissions.sockets)
    {
        let path = Path::new(folder.strip_prefix("~/").unwrap_or(folder));
        ensure!(
            (folder.starts_with("~/") || path.is_absolute())
                && !path.components().any(|part| part == Component::ParentDir),
            "read, write and sockets name a folder as /path or ~/path, without ..: {folder}"
        );
    }
    let mut names = BTreeSet::new();
    for key in &permissions.keys {
        ensure!(
            crate::init::paths::is_plain_folder_name(&key.name),
            "invalid key name {}",
            key.name
        );
        ensure!(
            names.insert(&key.name),
            "the key {} is named twice",
            key.name
        );
        ensure!(!key.origins.is_empty(), "the key {} goes nowhere", key.name);
        for origin in &key.origins {
            ensure!(
                origins.contains(&Origin::parse(origin)?),
                "the key {} goes to {origin}, which is not in network",
                key.name
            );
        }
    }
    Ok(())
}

fn check_ui(ui: &mut Ui, folder: &Path, platforms: &[Os]) -> Result<()> {
    ensure!(!ui.command.is_empty(), "the ui has no command");
    ensure!(!ui.parts.is_empty(), "the ui has no parts");
    let mut ids = BTreeSet::new();
    for part in &mut ui.parts {
        ensure!(
            is_part_id(&part.id),
            "a part's id is 1 to 40 of a-z, 0-9 and -: {}",
            part.id
        );
        ensure!(
            ids.insert(part.id.clone()),
            "the part {} is named twice",
            part.id
        );
        ensure!(
            !part.title.trim().is_empty() && part.title.chars().count() <= MAX_TITLE,
            "the part {} needs a title of up to {MAX_TITLE} characters",
            part.id
        );
        if let Some(os) = part.platforms.iter().find(|os| !allows(platforms, os)) {
            anyhow::bail!(
                "the part {} is for {}, which the plugin is not",
                part.id,
                os.name()
            );
        }
        if let Some(path) = &part.icon {
            let svg = icon::load(folder, path)
                .with_context(|| format!("the icon of part {}", part.id))?;
            part.svg = Some(svg);
        }
    }
    Ok(())
}

const MAX_TOOLTIP: usize = 200;
const MAX_URL: usize = 2000;

fn check_buttons(manifest: &mut Manifest, folder: &Path) -> Result<()> {
    let parts: BTreeSet<&str> = manifest
        .ui
        .iter()
        .flat_map(|ui| ui.parts.iter().map(|part| part.id.as_str()))
        .collect();
    let mut ids = BTreeSet::new();
    for button in &mut manifest.buttons {
        let id = &button.id;
        ensure!(
            is_part_id(id),
            "a button's id is 1 to 40 of a-z, 0-9 and -: {id}"
        );
        ensure!(ids.insert(id.clone()), "the button {id} is named twice");
        ensure!(
            is_line(&button.title, MAX_TITLE),
            "the button {id} needs a title of one line, up to {MAX_TITLE} characters"
        );
        if let Some(tooltip) = &button.tooltip {
            ensure!(
                is_line(tooltip, MAX_TOOLTIP),
                "the tooltip of button {id} is one line of up to {MAX_TOOLTIP} characters"
            );
        }
        if let Some(os) = button
            .platforms
            .iter()
            .find(|os| !allows(&manifest.platforms, os))
        {
            anyhow::bail!(
                "the button {id} is for {}, which the plugin is not",
                os.name()
            );
        }
        match &button.action {
            ButtonAction::Run(command) => {
                ensure!(
                    !command.is_empty() && command.iter().all(|word| !word.is_empty()),
                    "the button {id} runs a command with no empty word"
                );
                ensure!(
                    (1..=600).contains(&button.timeout),
                    "the timeout of button {id} is 1 to 600 seconds"
                );
            }
            ButtonAction::Window(command) => ensure!(
                !command.is_empty() && command.iter().all(|word| !word.is_empty()),
                "the button {id} opens a window with a command with no empty word"
            ),
            ButtonAction::Open(part) => ensure!(
                parts.contains(part.as_str()),
                "the button {id} opens {part}, which is not a part of the plugin's ui"
            ),
            ButtonAction::Prompt(text) => ensure!(
                !text.trim().is_empty()
                    && text.chars().count() <= MAX_TEXT
                    && !text.chars().any(|c| c.is_control() && c != '\n'),
                "the prompt of button {id} is text of up to {MAX_TEXT} characters"
            ),
            ButtonAction::Url(url) => ensure!(
                is_web_link(url),
                "the button {id} opens an http or https link of up to {MAX_URL} characters"
            ),
        }
        if let Some(path) = &button.icon {
            let svg =
                icon::load(folder, path).with_context(|| format!("the icon of button {id}"))?;
            button.svg = Some(svg);
        }
    }
    Ok(())
}

/// One line of 1 to `most` characters that draws: no control characters.
fn is_line(text: &str, most: usize) -> bool {
    !text.trim().is_empty() && text.chars().count() <= most && !text.chars().any(char::is_control)
}

/// An `http` or `https` address with a host, and nothing a browser would not take as one.
fn is_web_link(url: &str) -> bool {
    url.len() <= MAX_URL
        && !url.chars().any(|c| c.is_control() || c.is_whitespace())
        && reqwest::Url::parse(url)
            .is_ok_and(|parsed| matches!(parsed.scheme(), "http" | "https") && parsed.has_host())
}

fn is_part_id(id: &str) -> bool {
    (1..=40).contains(&id.len())
        && id
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn load(yaml: &str, files: &[(&str, &str)]) -> Result<Manifest> {
        let root = crate::testing::temp_dir("manifest");
        let folder = root.join("p");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(MANIFEST_FILE), format!("name: p\n{yaml}")).unwrap();
        for (name, text) in files {
            std::fs::write(folder.join(name), text).unwrap();
        }
        Manifest::load(&folder)
    }

    const ICON: &str = r#"<svg viewBox="0 0 1 1"><path d="M0 0h1v1z"/></svg>"#;

    fn ui(part: &str) -> String {
        format!("ui:\n  command: [./ui]\n  parts:\n{part}")
    }

    #[test]
    fn a_ui_part_loads_with_its_icon() {
        let part = "    - {id: sim-1, title: Simulator, icon: icon.svg, place: header, opens: right_panel, platforms: [macos]}\n";
        let manifest = load(&ui(part), &[("icon.svg", ICON)]).unwrap();
        let part = &manifest.ui.unwrap().parts[0];
        assert_eq!(part.svg.as_deref(), Some(ICON));
        assert_eq!(part.platforms, [Os::Macos]);
    }

    #[test]
    fn a_wrong_part_or_icon_refuses_the_manifest() {
        let part = |text: &str| ui(&format!("    - {{{text}, place: header, opens: window}}\n"));
        for (yaml, why) in [
            (part("id: Big, title: T"), "id"),
            (part("id: '', title: T"), "id"),
            (part(&format!("id: {}, title: T", "a".repeat(41))), "id"),
            (part("id: a, title: ' '"), "title"),
            (part("id: a, title: T, icon: ../icon.svg"), "icon outside"),
            (part("id: a, title: T, icon: bad.svg"), "icon with a script"),
            (part("id: a, title: T, icon: none.svg"), "missing icon"),
            (part("id: a, title: T, color: red"), "unknown field"),
            (part("id: a, title: T, platforms: [beos]"), "platform"),
            (
                format!(
                    "platforms: [linux]\n{}",
                    part("id: a, title: T, platforms: [macos]")
                ),
                "part outside the plugin's platforms",
            ),
            (
                ui(
                    "    - {id: a, title: T, place: header, opens: window}\n    - {id: a, title: U, place: rail, opens: window}\n",
                ),
                "same id",
            ),
            ("ui:\n  command: []\n  parts: []\n".to_owned(), "no command"),
        ] {
            let files = [("icon.svg", ICON), ("bad.svg", "<svg><script/></svg>")];
            assert!(load(&yaml, &files).is_err(), "{why}");
        }
    }

    /// A command wrapper is a program of its own, agreed to as `wrap_commands`, and the
    /// store lists it among the programs. It runs outside the sandbox, so it does not
    /// make the plugin one whose programs run confined.
    #[test]
    fn a_command_wrapper_goes_with_its_permission() {
        let wraps = "permissions: {wrap_commands: true}\ncommand_wrapper: [./bin/sandbox]\n";
        let manifest = load(wraps, &[]).unwrap();
        assert_eq!(manifest.programs(), ["./bin/sandbox"]);
        assert!(!manifest.runs_programs());
        assert!(
            manifest.permissions.lines()[0].contains("outside its sandbox"),
            "{:?}",
            manifest.permissions.lines()
        );
        for refused in [
            "command_wrapper: [./bin/sandbox]\n",
            "permissions: {wrap_commands: true}\n",
            "permissions: {wrap_commands: true}\ncommand_wrapper: [/usr/bin/env]\n",
            "permissions: {wrap_commands: true}\ncommand_wrapper: []\n",
        ] {
            assert!(load(refused, &[]).is_err(), "{refused}");
        }
    }

    #[test]
    fn buttons_load_with_their_actions() {
        let yaml = format!(
            "{}buttons:\n  \
             - {{id: run, title: Run, icon: icon.svg, place: composer, action: {{run: [./go, '{{project}}']}}, timeout: 60}}\n  \
             - {{id: panel, title: Panel, tooltip: Open it, place: header, action: {{open: sim}}}}\n  \
             - {{id: ask, title: Ask, place: chat_menu, action: {{prompt: /review}}}}\n  \
             - {{id: docs, title: Docs, place: rail, action: {{url: 'https://example.com/docs'}}}}\n",
            ui("    - {id: sim, title: Simulator, place: header, opens: window}\n")
        );
        let manifest = load(&yaml, &[("icon.svg", ICON)]).unwrap();
        let buttons = &manifest.buttons;
        assert_eq!(
            buttons[0].action,
            ButtonAction::Run(vec!["./go".into(), "{project}".into()])
        );
        assert_eq!(buttons[0].svg.as_deref(), Some(ICON));
        assert_eq!((buttons[0].timeout, buttons[1].timeout), (60, 30));
        assert_eq!(buttons[2].action, ButtonAction::Prompt("/review".into()));
        assert!(manifest.programs().contains(&"./go {project}".to_owned()));
        assert_eq!(
            manifest.button_consent().as_deref(),
            Some("add buttons to: the header, the rail, the message box, the chat's menu")
        );
        // A button that runs a program makes the plugin one that runs programs.
        let only =
            "buttons:\n  - {id: a, title: A, place: rail, action: {url: 'https://example.com'}}\n";
        assert!(!load(only, &[]).unwrap().runs_programs());
        let runs = "buttons:\n  - {id: a, title: A, place: rail, action: {run: [./a]}}\n";
        assert!(load(runs, &[]).unwrap().runs_programs());
    }

    #[test]
    fn a_window_button_is_a_program_agreed_to_as_a_window() {
        let yaml = "buttons:\n  - {id: graph, title: Graph, place: rail, \
                    action: {window: [./bin/graph, '{project}']}}\n";
        let manifest = load(yaml, &[]).unwrap();
        assert_eq!(
            manifest.buttons[0].action,
            ButtonAction::Window(vec!["./bin/graph".into(), "{project}".into()])
        );
        assert!(manifest.opens_windows() && manifest.runs_programs());
        assert_eq!(manifest.programs(), ["./bin/graph {project}"]);
        let consent = manifest.window_consent();
        assert_eq!(consent.len(), 2);
        assert!(consent[0].starts_with("open windows of its own"));
        let none = "buttons:\n  - {id: a, title: A, place: rail, action: {window: []}}\n";
        assert!(load(none, &[]).is_err());
    }

    #[test]
    fn a_wrong_button_refuses_the_manifest() {
        let button = |text: &str| format!("buttons:\n  - {{{text}}}\n");
        let ok = "id: a, title: A, place: rail";
        for (yaml, why) in [
            (button(ok), "no action"),
            (
                button(&format!("{ok}, action: {{run: []}}")),
                "empty command",
            ),
            (
                button(&format!("{ok}, action: {{run: [./a, '']}}")),
                "empty word",
            ),
            (
                button(&format!("{ok}, action: {{run: [./a]}}, timeout: 0")),
                "timeout",
            ),
            (
                button(&format!("{ok}, action: {{open: none}}")),
                "no such part",
            ),
            (
                button(&format!("{ok}, action: {{prompt: ' '}}")),
                "empty prompt",
            ),
            (
                button(&format!("{ok}, action: {{url: 'file:///etc/passwd'}}")),
                "file link",
            ),
            (
                button(&format!("{ok}, action: {{url: 'javascript:alert(1)'}}")),
                "script link",
            ),
            (
                button(&format!("{ok}, action: {{url: 'https://a.test/ b'}}")),
                "space in link",
            ),
            (
                button(&format!(
                    "{ok}, action: {{url: 'https://a.test', run: [./a]}}"
                )),
                "two actions",
            ),
            (
                button(&format!("{ok}, action: {{shell: ls}}")),
                "unknown action",
            ),
            (
                button("id: A, title: A, place: rail, action: {prompt: hi}"),
                "id",
            ),
            (
                button("id: a, title: \"A\\nB\", place: rail, action: {prompt: hi}"),
                "title",
            ),
            (
                button("id: a, title: A, place: sidebar, action: {prompt: hi}"),
                "place",
            ),
            (
                button(&format!("{ok}, action: {{prompt: hi}}, icon: ../icon.svg")),
                "icon outside",
            ),
            (
                button(&format!("{ok}, action: {{prompt: hi}}, color: red")),
                "unknown field",
            ),
            (
                format!(
                    "buttons:\n  - {{{ok}, action: {{prompt: hi}}}}\n  - {{{ok}, action: {{prompt: ho}}}}\n"
                ),
                "same id",
            ),
            (
                format!(
                    "provides:\n  command: [./p]\n  forge: {{versions: [1], hosts: [github.com]}}\n{}",
                    button(&format!("{ok}, action: {{prompt: hi}}"))
                ),
                "a contract plugin",
            ),
        ] {
            assert!(load(&yaml, &[("icon.svg", ICON)]).is_err(), "{why}");
        }
    }

    #[test]
    fn a_plugin_that_provides_cannot_widen() {
        // `load` already writes `name: p`.
        let base = "version: 1.0.0\ndescription: d\n";
        let forge =
            "provides:\n  command: [./bin/p]\n  forge: {versions: [1], hosts: [github.com]}\n";
        assert!(
            load(&format!("{base}{forge}"), &[])
                .unwrap()
                .programs()
                .contains(&"./bin/p".to_owned())
        );
        for (extra, error) in [
            ("mcp:\n  x: {command: ./x}\n", "cannot also have mcp"),
            (
                "hooks:\n  - {event: turn_end, command: [./h]}\n",
                "cannot also have mcp",
            ),
            ("platform: {command: [./b]}\n", "cannot also have mcp"),
            ("permissions: {keychain: true}\n", "no longer granted"),
            (
                "ui:\n  command: [./u]\n  parts: []\n",
                "cannot also have mcp",
            ),
        ] {
            let e = load(&format!("{base}{forge}{extra}"), &[])
                .err()
                .expect("refused");
            assert!(format!("{e:#}").contains(error), "{e:#}");
        }
        for (yaml, error) in [
            ("permissions: {project: read}\n", "provides"),
            ("permissions: {keychain: true}\n", "no longer granted"),
            (
                "provides:\n  command: [./p]\n  speech: {}\n",
                "does not know the contract `speech`; update duskcode",
            ),
            (
                "provides:\n  forge: {versions: [1], hosts: [github.com]}\n",
                "command",
            ),
            (
                "provides:\n  command: [./p]\n  forge: {versions: [], hosts: [github.com]}\n",
                "versions",
            ),
        ] {
            let e = load(&format!("{base}{yaml}"), &[]).err().expect("refused");
            assert!(format!("{e:#}").contains(error), "{yaml}: {e:#}");
        }
        for host in [
            "*.github.com",
            "GitHub.com",
            "localhost",
            "10.0.0.1",
            "github.com:443",
            "github",
            "[::1]",
        ] {
            let yaml = format!(
                "{base}provides:\n  command: [./p]\n  forge: {{versions: [1], hosts: ['{host}']}}\n"
            );
            assert!(load(&yaml, &[]).is_err(), "{host}");
        }
    }

    #[test]
    fn platforms_and_clients_are_read() {
        let manifest = load("platforms: [macos, windows]\nclients: [gui, web]\n", &[]).unwrap();
        assert_eq!(manifest.platforms, [Os::Macos, Os::Windows]);
        assert_eq!(manifest.clients, [Client::Gui, Client::Web]);
        let newer = load("clients: [tui, phone]\n", &[]).unwrap();
        assert_eq!(newer.clients, [Client::Tui]);
        assert!(load("platforms: macos\n", &[]).is_err());
    }

    #[test]
    fn permissions_are_checked() {
        let good = "permissions:\n  network: [https://api.example.com]\n  \
                    keys: [{name: token, origins: [https://api.example.com]}]\n";
        assert!(load(good, &[]).is_ok());
        let connector = "permissions:\n  exec: [connector:pentacore]\n  write: [~/.pentacore]\n";
        assert!(load(connector, &[]).is_ok());
        for bad in [
            "permissions:\n  network: [http://api.example.com]\n",
            "permissions:\n  network: [https://api.example.com/path]\n",
            "permissions:\n  network: [https://a.example.com]\n  keys: [{name: token, origins: [https://b.example.com]}]\n",
            "permissions:\n  network: [https://a.example.com]\n  keys: [{name: token, origins: []}]\n",
            "permissions:\n  exec: [/bin/sh]\n",
            "permissions:\n  read: [relative/folder]\n",
            "permissions:\n  read: [~/../etc]\n",
            "permissions:\n  write: [relative/folder]\n",
            "permissions:\n  write: [~/../etc]\n",
            "permissions:\n  exec: [connector:../x]\n",
            "permissions:\n  sockets: [relative]\n",
            "permissions:\n  sockets: [~/../x]\n",
            "secrets: [token]\n",
            "settings: [token]\npermissions:\n  network: [https://a.example.com]\n  keys: [{name: token, origins: [https://a.example.com]}]\n",
        ] {
            assert!(load(bad, &[]).is_err(), "{bad}");
        }
    }

    #[test]
    fn usage_events_and_a_typed_address_are_asked_for_by_name() {
        let telemetry = "settings:\n  - {key: collector_url, kind: url}\n\
                         hooks:\n  - {event: telemetry, command: [./t]}\n\
                         permissions:\n  observe_events: true\n  network: [{from_setting: collector_url}]\n";
        let manifest = load(telemetry, &[]).unwrap();
        assert_eq!(manifest.hooks[0].event, HookEvent::Telemetry);
        for bad in [
            // The hook goes with the permission, and the permission with the hook.
            "hooks:\n  - {event: telemetry, command: [./t]}\n",
            "permissions:\n  observe_events: true\n",
            // The address comes from a url setting the manifest describes.
            "permissions:\n  network: [{from_setting: collector_url}]\n",
            "settings:\n  - {key: collector_url, kind: text}\npermissions:\n  network: [{from_setting: collector_url}]\n",
            // An action is pressed by its key, which no button may take.
            "settings:\n  - {key: send, kind: action, run: [./s]}\nbuttons:\n  - {id: send, title: Send, place: header, action: {url: \"https://example.com\"}}\n",
        ] {
            assert!(load(bad, &[]).is_err(), "{bad}");
        }
    }

    #[test]
    fn shipped_plugins_load() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/plugins");
        for entry in std::fs::read_dir(root).unwrap() {
            let folder = entry.unwrap().path();
            if !folder.is_dir() {
                continue;
            }
            Manifest::load(&folder)
                .unwrap_or_else(|error| panic!("{}: {error:#}", folder.display()));
        }
    }
}
