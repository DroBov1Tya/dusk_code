//! The Workshop: the plugins its sources offer, what a client asks of it, what narrows its
//! list, which listings each shelf of Customize shows, the cards of listings the agent puts
//! in a chat and the gradient a plugin without a cover is drawn on.

mod browse;
mod cover_art;
mod filter;
mod scope;
mod store;
mod suggestion;

pub use browse::{
    Category, Filed, KindTab, Section, Sort, TAXONOMY, category_label, category_words, primary,
    rail, source_label,
};
pub use cover_art::{CoverArt, Hsl, cover_art};
pub use filter::{StoreFilter, categories};
pub use scope::Scope;
pub use store::{
    Auth, CATEGORIES, Connector, ConnectorState, Contents, Cover, FilePreview, FileRef,
    Incompatibility, Kind, LOCAL_SOURCE, Listing, OFFICIAL_SOURCE, Order, PICKS, PREVIEW_BYTES,
    Picks, Probe, RepoStars, Review, RunBy, Runs, ScreenshotRef, ServerSpec, SourceFailure,
    SourceRow, StoreList, StoreRequest, Tier, UpdateReport,
};
pub use suggestion::{
    MAX_LABEL_CHARS, MAX_SUGGESTED, SEARCH_WORKSHOP_TOOL, SUGGEST_TOOL, Suggested, Suggestion,
    listing_id,
};
