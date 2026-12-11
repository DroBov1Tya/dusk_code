//! Plugins that bring their own interface: what a plugin may do, where its parts sit in
//! the window, the views it draws with the host's widgets and the messages it trades
//! with the core. A plugin is a separate process; nothing here lets it reach the core's
//! secrets.
//!
//! - `contract`: what a plugin that serves a whole domain says to the core, and back;
//! - `compat`: the systems and clients a plugin runs on;
//! - `permission`: what a plugin asks to be allowed, and nothing more is;
//! - `interface`: where a plugin's parts show, the views they draw and the messages
//!   between the core and the plugin's process;
//! - `workshop`: the plugins the store offers, what a client asks of it, the filter and
//!   shelves of its list, the agent's cards of listings and the cover art.

mod compat;
pub mod contract;
mod interface;
mod permission;
mod workshop;

pub use compat::{Client, Os, allows, known_clients, runs_here, supports};
pub use contract::{ForgeProvides, KindAuth, KindSpec, ProviderProvides, Provides};
pub use interface::{
    Button, ButtonIcon, ButtonPlace, FromPlugin, ListItem, MAX_CONTEXT, MAX_FRAME, MAX_LINE,
    MAX_NODES, MAX_TEXT, Opens, Part, Place, PressContext, Pressed, RowLayout, Size, ToPlugin,
    Tone, TouchPhase, UiEvent, Widget, check_view,
};
pub use permission::{KeyUse, Network, Permissions, ProjectAccess, connector_program};
pub use workshop::{
    Auth, CATEGORIES, Category, Connector, ConnectorState, Contents, Cover, CoverArt, FilePreview,
    FileRef, Filed, Hsl, Incompatibility, Kind, KindTab, LOCAL_SOURCE, Listing, MAX_LABEL_CHARS,
    MAX_SUGGESTED, OFFICIAL_SOURCE, Order, PICKS, PREVIEW_BYTES, Picks, Probe, RepoStars, Review,
    RunBy, Runs, SEARCH_WORKSHOP_TOOL, SUGGEST_TOOL, Scope, ScreenshotRef, Section, ServerSpec,
    Sort, SourceFailure, SourceRow, StoreFilter, StoreList, StoreRequest, Suggested, Suggestion,
    TAXONOMY, Tier, UpdateReport, category_label, category_words, cover_art, listing_id, primary,
    rail, source_label,
};
