//! The app's icons: Phosphor's Regular weight in place of the kit's Lucide outlines, and
//! the same glyph in Phosphor's Fill weight for what is chosen or on.
//!
//! Phosphor draws every glyph with one stroke of 1.5 px on a 24 px grid, round caps and
//! joins, as the chat apps people know draw theirs; its fill weight has the same shapes
//! solid, which Lucide does not have. The files are in `assets/icons` with Phosphor's
//! license (MIT); the kit's paths keep their names, so a call site names an icon as before.

use std::borrow::Cow;

use gpui_kit::{component::Icon, *};

/// The moon as a crescent: quiet mode, filled while it is on.
pub const MOON: &str = "icons/dusk/moon.svg";

/// A speech bubble drawn in dashes: a temporary chat, kept only while the app runs.
pub const TEMPORARY: &str = "icons/dusk/temporary.svg";

/// Two arrows chasing each other round: ask again.
pub const REFRESH: &str = "icons/dusk/refresh.svg";

/// Plugins: the one button their parts wait behind, and the pin that keeps a part's icon
/// in its place.
pub const PUZZLE: &str = "icons/dusk/puzzle.svg";
pub const PIN: &str = "icons/dusk/pin.svg";

/// Git: a branch and a compare of two, for the branch and for the changes against the
/// last commit; the GitHub mark stays for GitHub itself. Blocks: what the app can be
/// extended with (agents, skills, MCP servers, plugins).
pub const GIT_BRANCH: &str = "icons/dusk/git-branch.svg";
pub const GIT_COMPARE: &str = "icons/dusk/git-compare.svg";
/// A new chat from one message of another.
pub const GIT_FORK: &str = "icons/dusk/git-fork.svg";
pub const BLOCKS: &str = "icons/dusk/blocks.svg";

/// A pull request as it stands: open, a draft, merged or closed.
pub const GIT_PULL: &str = "icons/dusk/git-pull-request.svg";
pub const GIT_PULL_DRAFT: &str = "icons/dusk/git-pull-request-draft.svg";
pub const GIT_PULL_CLOSED: &str = "icons/dusk/git-pull-request-closed.svg";
pub const GIT_MERGE: &str = "icons/dusk/git-merge.svg";

/// A check waiting to start, and one skipped.
pub const CHECK_QUEUED: &str = "icons/dusk/circle-dashed.svg";
pub const CHECK_SKIPPED: &str = "icons/dusk/circle-minus.svg";

/// The marks of the Workshop's tiers, the same shapes as the browser's: a filled shield
/// with its check cut out for Official, a seal with a check for Verified, people for
/// Community and a folder for Local. The browser draws them from `assets/icons.svg`.
pub const TIER_OFFICIAL: &str = "icons/dusk/tier-official.svg";
pub const TIER_VERIFIED: &str = "icons/dusk/tier-verified.svg";
pub const TIER_COMMUNITY: &str = "icons/dusk/tier-community.svg";
pub const TIER_LOCAL: &str = "icons/dusk/tier-local.svg";

/// The kinds of a Workshop listing in the place of a missing cover: the puzzle for a
/// plugin, layers for a pack, an open book for a skill, a robot for an agent, a plug for a
/// connector; and the
/// cloud struck out for a cover that could not be fetched while offline.
pub const KIND_PLUGIN: &str = "icons/dusk/kind-plugin.svg";
pub const KIND_PACK: &str = "icons/dusk/kind-pack.svg";
pub const KIND_SKILL: &str = "icons/dusk/kind-skill.svg";
pub const KIND_AGENT: &str = "icons/dusk/kind-agent.svg";
pub const KIND_CONNECTOR: &str = "icons/dusk/kind-connector.svg";
pub const CLOUD_OFF: &str = "icons/dusk/cloud-off.svg";

/// A funnel: the Workshop's filters, the same shape as the browser's.
pub const FILTER: &str = "icons/dusk/filter.svg";

/// Six dots: the handle a module is dragged by.
pub const GRIP: &str = "icons/dusk/grip-vertical.svg";

/// Two arrows apart: a small module opened into its full view.
pub const MAXIMIZE: &str = "icons/dusk/maximize.svg";

pub const HOME: &str = "icons/dusk/home.svg";
pub const LOCK: &str = "icons/dusk/lock.svg";
pub const POWER: &str = "icons/dusk/power.svg";

/// The settings pages of the Safety group and the store's sources.
pub const SHIELD: &str = "icons/dusk/shield.svg";
/// The Permissions page and its rows: a shield with a check, a display, a pointer.
pub const SHIELD_CHECK: &str = "icons/dusk/shield-check.svg";
pub const MONITOR: &str = "icons/dusk/monitor.svg";
pub const POINTER: &str = "icons/dusk/mouse-pointer.svg";
pub const KEY: &str = "icons/dusk/key-round.svg";
pub const GAUGE: &str = "icons/dusk/gauge.svg";
pub const STORE: &str = "icons/dusk/store.svg";

/// An eye open and struck out: a hidden key in a chat is shown, or hidden again.
pub const EYE: &str = "icons/dusk/eye.svg";
pub const EYE_OFF: &str = "icons/dusk/eye-off.svg";

/// A box with its lid: the archive, and putting a chat or a project in it.
pub const ARCHIVE: &str = "icons/dusk/archive.svg";
/// The box with an arrow out of it: restoring from the archive.
pub const RESTORE: &str = "icons/dusk/archive-restore.svg";

/// A pencil: editing what the row names, such as a project.
pub const PENCIL: &str = "icons/dusk/pencil.svg";

/// Arrows meeting at a line and leaving it: folding every project, and opening them all.
pub const FOLD_ALL: &str = "icons/dusk/fold-all.svg";
pub const UNFOLD_ALL: &str = "icons/dusk/unfold-all.svg";

/// The glyphs Phosphor has none of, drawn with its stroke on the same grid.
macro_rules! own {
    ($shapes:literal) => {
        concat!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">"#,
            $shapes,
            "</svg>"
        )
        .as_bytes()
    };
}

const TEMPORARY_SVG: &[u8] = own!(
    r#"<path d="M13.5 3.1c-.5 0-1-.1-1.5-.1s-1 .1-1.5.1" /><path d="M19.3 6.8a10.45 10.45 0 0 0-2.1-2.1" /><path d="M20.9 13.5c.1-.5.1-1 .1-1.5s-.1-1-.1-1.5" /><path d="M17.2 19.3a10.45 10.45 0 0 0 2.1-2.1" /><path d="M10.5 20.9c.5.1 1 .1 1.5.1s1-.1 1.5-.1" /><path d="M3.5 17.5 2 22l4.5-1.5" /><path d="M3.1 10.5c0 .5-.1 1-.1 1.5s.1 1 .1 1.5" /><path d="M6.8 4.7a10.45 10.45 0 0 0-2.1 2.1" />"#
);
const GIT_PULL_DRAFT_SVG: &[u8] = own!(
    r#"<circle cx="18" cy="18" r="2.5" /><circle cx="6" cy="6" r="2.5" /><path d="M18 6V5" /><path d="M18 11v-1" /><path d="M6 8.5V21" />"#
);
const GIT_PULL_CLOSED_SVG: &[u8] = own!(
    r#"<circle cx="6" cy="6" r="2.5" /><path d="M6 8.5V21" /><path d="m21 3-6 6" /><path d="m21 9-6-6" /><path d="M18 11.5V15.5" /><circle cx="18" cy="18" r="2.5" />"#
);

/// A file of `assets/icons`.
macro_rules! svg {
    ($file:literal) => {
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/assets/icons/",
            $file,
            ".svg"
        ))
        .as_slice()
    };
}

/// Each path the app or the kit asks for, without `icons/` and `.svg`, with its outline
/// and its filled form. The names on the left are Lucide's, the kit's own.
#[rustfmt::skip]
const TABLE: &[(&str, &[u8], &[u8])] = &[
    ("a-large-small", svg!("regular/text-aa"), svg!("fill/text-aa")),
    ("arrow-down", svg!("regular/arrow-down"), svg!("fill/arrow-down")),
    ("arrow-left", svg!("regular/arrow-left"), svg!("fill/arrow-left")),
    ("arrow-right", svg!("regular/arrow-right"), svg!("fill/arrow-right")),
    ("arrow-up", svg!("regular/arrow-up"), svg!("fill/arrow-up")),
    ("asterisk", svg!("regular/asterisk"), svg!("fill/asterisk")),
    ("ban", svg!("regular/prohibit"), svg!("fill/prohibit")),
    ("battery-charging", svg!("regular/battery-charging"), svg!("fill/battery-charging")),
    ("battery-full", svg!("regular/battery-full"), svg!("fill/battery-full")),
    ("battery-low", svg!("regular/battery-low"), svg!("fill/battery-low")),
    ("battery-medium", svg!("regular/battery-medium"), svg!("fill/battery-medium")),
    ("battery-warning", svg!("regular/battery-warning"), svg!("fill/battery-warning")),
    ("battery", svg!("regular/battery-empty"), svg!("fill/battery-empty")),
    ("bell", svg!("regular/bell"), svg!("fill/bell")),
    ("book-open", svg!("regular/book-open"), svg!("fill/book-open")),
    ("bot", svg!("regular/robot"), svg!("fill/robot")),
    ("building-2", svg!("regular/buildings"), svg!("fill/buildings")),
    ("calendar", svg!("regular/calendar-blank"), svg!("fill/calendar-blank")),
    ("case-sensitive", svg!("regular/text-aa"), svg!("fill/text-aa")),
    ("chart-pie", svg!("regular/chart-pie-slice"), svg!("fill/chart-pie-slice")),
    ("check", svg!("regular/check"), svg!("fill/check")),
    ("chevron-down", svg!("regular/caret-down"), svg!("fill/caret-down")),
    ("chevron-left", svg!("regular/caret-left"), svg!("fill/caret-left")),
    ("chevron-right", svg!("regular/caret-right"), svg!("fill/caret-right")),
    ("chevron-up", svg!("regular/caret-up"), svg!("fill/caret-up")),
    ("chevrons-up-down", svg!("regular/caret-up-down"), svg!("fill/caret-up-down")),
    ("circle-alert", svg!("regular/warning-circle"), svg!("fill/warning-circle")),
    ("circle-check", svg!("regular/check-circle"), svg!("fill/check-circle")),
    ("circle-user", svg!("regular/user-circle"), svg!("fill/user-circle")),
    ("circle-x", svg!("regular/x-circle"), svg!("fill/x-circle")),
    ("close", svg!("regular/x"), svg!("fill/x")),
    ("copy", svg!("regular/copy"), svg!("fill/copy")),
    ("cpu", svg!("regular/cpu"), svg!("fill/cpu")),
    ("dash", svg!("regular/minus"), svg!("fill/minus")),
    ("delete", svg!("regular/trash"), svg!("fill/trash")),
    ("ellipsis-vertical", svg!("regular/dots-three-vertical"), svg!("fill/dots-three-vertical")),
    ("ellipsis", svg!("regular/dots-three"), svg!("fill/dots-three")),
    ("external-link", svg!("regular/arrow-square-out"), svg!("fill/arrow-square-out")),
    ("eye-off", svg!("regular/eye-slash"), svg!("fill/eye-slash")),
    ("eye", svg!("regular/eye"), svg!("fill/eye")),
    ("file-text", svg!("regular/file-text"), svg!("fill/file-text")),
    ("file", svg!("regular/file"), svg!("fill/file")),
    ("folder-closed", svg!("regular/folder"), svg!("fill/folder")),
    ("folder-open", svg!("regular/folder-open"), svg!("fill/folder-open")),
    ("folder", svg!("regular/folder"), svg!("fill/folder")),
    ("frame", svg!("regular/frame-corners"), svg!("fill/frame-corners")),
    ("gallery-vertical-end", svg!("regular/cards"), svg!("fill/cards")),
    ("github", svg!("regular/github-logo"), svg!("fill/github-logo")),
    ("globe", svg!("regular/globe"), svg!("fill/globe")),
    ("hard-drive", svg!("regular/hard-drive"), svg!("fill/hard-drive")),
    ("heart-off", svg!("regular/heart-break"), svg!("fill/heart-break")),
    ("heart", svg!("regular/heart"), svg!("fill/heart")),
    ("inbox", svg!("regular/tray"), svg!("fill/tray")),
    ("info", svg!("regular/info"), svg!("fill/info")),
    ("inspector", svg!("regular/cursor"), svg!("fill/cursor")),
    ("layout-dashboard", svg!("regular/squares-four"), svg!("fill/squares-four")),
    ("loader-circle", svg!("regular/circle-notch"), svg!("fill/circle-notch")),
    ("loader", svg!("regular/spinner"), svg!("fill/spinner")),
    ("map", svg!("regular/map-trifold"), svg!("fill/map-trifold")),
    ("maximize", svg!("regular/corners-out"), svg!("fill/corners-out")),
    ("memory-stick", svg!("regular/memory"), svg!("fill/memory")),
    ("menu", svg!("regular/list"), svg!("fill/list")),
    ("mic", svg!("regular/microphone"), svg!("fill/microphone")),
    ("minimize", svg!("regular/corners-in"), svg!("fill/corners-in")),
    ("minus", svg!("regular/minus"), svg!("fill/minus")),
    ("moon", svg!("regular/moon"), svg!("fill/moon")),
    ("network", svg!("regular/tree-structure"), svg!("fill/tree-structure")),
    ("palette", svg!("regular/palette"), svg!("fill/palette")),
    ("panel-bottom-open", svg!("regular/square-half-bottom"), svg!("fill/square-half-bottom")),
    ("panel-bottom", svg!("regular/square-half-bottom"), svg!("fill/square-half-bottom")),
    ("panel-left-close", svg!("regular/sidebar-simple"), svg!("fill/sidebar-simple")),
    ("panel-left-open", svg!("regular/sidebar-simple"), svg!("fill/sidebar-simple")),
    ("panel-left", svg!("regular/sidebar-simple"), svg!("fill/sidebar-simple")),
    ("panel-right-close", svg!("regular/sidebar-simple-right"), svg!("fill/sidebar-simple-right")),
    ("panel-right-open", svg!("regular/sidebar-simple-right"), svg!("fill/sidebar-simple-right")),
    ("panel-right", svg!("regular/sidebar-simple-right"), svg!("fill/sidebar-simple-right")),
    ("pause", svg!("regular/pause"), svg!("fill/pause")),
    ("play", svg!("regular/play"), svg!("fill/play")),
    ("plus", svg!("regular/plus"), svg!("fill/plus")),
    ("redo-2", svg!("regular/arrow-u-up-right"), svg!("fill/arrow-u-up-right")),
    ("redo", svg!("regular/arrow-clockwise"), svg!("fill/arrow-clockwise")),
    ("refresh-cw", svg!("regular/arrows-clockwise"), svg!("fill/arrows-clockwise")),
    ("replace", svg!("regular/swap"), svg!("fill/swap")),
    ("rotate-cw", svg!("regular/arrow-clockwise"), svg!("fill/arrow-clockwise")),
    ("search", svg!("regular/magnifying-glass"), svg!("fill/magnifying-glass")),
    ("settings-2", svg!("regular/sliders-horizontal"), svg!("fill/sliders-horizontal")),
    ("settings", svg!("regular/gear-six"), svg!("fill/gear-six")),
    ("sort-ascending", svg!("regular/sort-ascending"), svg!("fill/sort-ascending")),
    ("sort-descending", svg!("regular/sort-descending"), svg!("fill/sort-descending")),
    ("square-terminal", svg!("regular/terminal-window"), svg!("fill/terminal-window")),
    ("square", svg!("regular/square"), svg!("fill/square")),
    ("star-fill", svg!("fill/star"), svg!("fill/star")),
    ("star-off", svg!("regular/star"), svg!("fill/star")),
    ("star", svg!("regular/star"), svg!("fill/star")),
    ("sun", svg!("regular/sun"), svg!("fill/sun")),
    ("thumbs-down", svg!("regular/thumbs-down"), svg!("fill/thumbs-down")),
    ("thumbs-up", svg!("regular/thumbs-up"), svg!("fill/thumbs-up")),
    ("triangle-alert", svg!("regular/warning"), svg!("fill/warning")),
    ("undo-2", svg!("regular/arrow-u-up-left"), svg!("fill/arrow-u-up-left")),
    ("undo", svg!("regular/arrow-counter-clockwise"), svg!("fill/arrow-counter-clockwise")),
    ("user", svg!("regular/user"), svg!("fill/user")),
    ("window-close", svg!("regular/x"), svg!("fill/x")),
    ("window-maximize", svg!("regular/square"), svg!("fill/square")),
    ("window-minimize", svg!("regular/minus"), svg!("fill/minus")),
    ("window-restore", svg!("regular/copy-simple"), svg!("fill/copy-simple")),
    // The makers' marks of `ui::brand`: one form each.
    ("brand/anthropic", svg!("brand/anthropic"), svg!("brand/anthropic")),
    ("brand/deepseek", svg!("brand/deepseek"), svg!("brand/deepseek")),
    ("brand/google", svg!("brand/google"), svg!("brand/google")),
    ("brand/groq", svg!("brand/groq"), svg!("brand/groq")),
    ("brand/lmstudio", svg!("brand/lmstudio"), svg!("brand/lmstudio")),
    ("brand/meta", svg!("brand/meta"), svg!("brand/meta")),
    ("brand/mistral", svg!("brand/mistral"), svg!("brand/mistral")),
    ("brand/moonshot", svg!("brand/moonshot"), svg!("brand/moonshot")),
    ("brand/ollama", svg!("brand/ollama"), svg!("brand/ollama")),
    ("brand/openai", svg!("brand/openai"), svg!("brand/openai")),
    ("brand/openrouter", svg!("brand/openrouter"), svg!("brand/openrouter")),
    ("brand/qwen", svg!("brand/qwen"), svg!("brand/qwen")),
    ("brand/xai", svg!("brand/xai"), svg!("brand/xai")),
    ("brand/zai", svg!("brand/zai"), svg!("brand/zai")),
    ("dusk/moon", svg!("regular/moon"), svg!("fill/moon")),
    ("dusk/refresh", svg!("regular/arrows-clockwise"), svg!("fill/arrows-clockwise")),
    ("dusk/puzzle", svg!("regular/puzzle-piece"), svg!("fill/puzzle-piece")),
    ("dusk/pin", svg!("regular/push-pin"), svg!("fill/push-pin")),
    ("dusk/git-branch", svg!("regular/git-branch"), svg!("fill/git-branch")),
    ("dusk/git-compare", svg!("regular/git-diff"), svg!("fill/git-diff")),
    ("dusk/git-fork", svg!("regular/git-fork"), svg!("fill/git-fork")),
    ("dusk/blocks", svg!("regular/cube"), svg!("fill/cube")),
    ("dusk/git-pull-request", svg!("regular/git-pull-request"), svg!("fill/git-pull-request")),
    ("dusk/git-merge", svg!("regular/git-merge"), svg!("fill/git-merge")),
    ("dusk/circle-dashed", svg!("regular/circle-dashed"), svg!("fill/circle-dashed")),
    ("dusk/circle-minus", svg!("regular/minus-circle"), svg!("fill/minus-circle")),
    ("dusk/tier-official", svg!("fill/shield-check"), svg!("fill/shield-check")),
    ("dusk/tier-verified", svg!("regular/seal-check"), svg!("fill/seal-check")),
    ("dusk/tier-community", svg!("regular/users"), svg!("fill/users")),
    ("dusk/tier-local", svg!("regular/folder"), svg!("fill/folder")),
    ("dusk/kind-plugin", svg!("light/puzzle-piece"), svg!("fill/puzzle-piece")),
    ("dusk/kind-pack", svg!("light/stack"), svg!("fill/stack")),
    ("dusk/kind-skill", svg!("light/book-open"), svg!("fill/book-open")),
    ("dusk/kind-agent", svg!("light/robot"), svg!("fill/robot")),
    ("dusk/kind-connector", svg!("light/plug"), svg!("fill/plug")),
    ("dusk/cloud-off", svg!("regular/cloud-slash"), svg!("fill/cloud-slash")),
    ("dusk/filter", svg!("regular/funnel"), svg!("fill/funnel")),
    ("dusk/grip-vertical", svg!("regular/dots-six-vertical"), svg!("fill/dots-six-vertical")),
    ("dusk/maximize", svg!("regular/arrows-out-simple"), svg!("fill/arrows-out-simple")),
    ("dusk/home", svg!("regular/house"), svg!("fill/house")),
    ("dusk/lock", svg!("regular/lock"), svg!("fill/lock")),
    ("dusk/power", svg!("regular/power"), svg!("fill/power")),
    ("dusk/shield", svg!("regular/shield"), svg!("fill/shield")),
    ("dusk/shield-check", svg!("regular/shield-check"), svg!("fill/shield-check")),
    ("dusk/monitor", svg!("regular/monitor"), svg!("fill/monitor")),
    ("dusk/mouse-pointer", svg!("regular/cursor"), svg!("fill/cursor")),
    ("dusk/key-round", svg!("regular/key"), svg!("fill/key")),
    ("dusk/gauge", svg!("regular/gauge"), svg!("fill/gauge")),
    ("dusk/store", svg!("regular/storefront"), svg!("fill/storefront")),
    ("dusk/eye", svg!("regular/eye"), svg!("fill/eye")),
    ("dusk/eye-off", svg!("regular/eye-slash"), svg!("fill/eye-slash")),
    ("dusk/archive", svg!("regular/archive"), svg!("fill/archive")),
    ("dusk/archive-restore", svg!("regular/box-arrow-up"), svg!("fill/box-arrow-up")),
    ("dusk/pencil", svg!("regular/pencil"), svg!("fill/pencil")),
    ("dusk/fold-all", svg!("regular/arrows-in-line-vertical"), svg!("fill/arrows-in-line-vertical")),
    ("dusk/unfold-all", svg!("regular/arrows-out-line-vertical"), svg!("fill/arrows-out-line-vertical")),
    ("dusk/temporary", TEMPORARY_SVG, svg!("fill/chat-circle")),
    ("dusk/git-pull-request-draft", GIT_PULL_DRAFT_SVG, GIT_PULL_DRAFT_SVG),
    ("dusk/git-pull-request-closed", GIT_PULL_CLOSED_SVG, GIT_PULL_CLOSED_SVG),
];

/// Where the filled form of the icon at `path` is served.
const FILL: &str = "icons/fill/";

/// The icon at `path`, filled while `on`: a chosen place, an open panel, a switch that is on.
pub fn filled(path: impl Into<SharedString>, on: bool) -> Icon {
    let path = path.into();
    let path = match path.strip_prefix("icons/") {
        Some(rest) if on => format!("{FILL}{rest}").into(),
        _ => path,
    };
    Icon::default().path(path)
}

/// The kit's icons, with ours answered first.
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let (stem, fill) = match path.strip_prefix(FILL) {
            Some(rest) => (rest, true),
            None => (path.strip_prefix("icons/").unwrap_or(path), false),
        };
        let stem = stem.strip_suffix(".svg").unwrap_or(stem);
        if let Some((_, outline, solid)) = TABLE.iter().find(|(name, _, _)| *name == stem) {
            return Ok(Some(Cow::Borrowed(if fill { solid } else { outline })));
        }
        // A glyph with no filled form here is drawn as its outline.
        let path = if fill {
            format!("icons/{stem}.svg")
        } else {
            path.to_owned()
        };
        gpui_kit::assets::Assets.load(&path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        gpui_kit::assets::Assets.list(path)
    }
}
