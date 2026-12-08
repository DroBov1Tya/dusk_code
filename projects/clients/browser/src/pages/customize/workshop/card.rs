//! The parts a listing is drawn with: its tier's mark (an icon, a colour and a word,
//! never colour alone), the Verified seal beside a name, its kind, its facts, its cover
//! or placeholder, and the one slot that says its state. The browser installs nothing,
//! so the slot holds a state or says where installing happens. Listing text is drawn as
//! text nodes only.

use dusk_protocol::plugin::{Kind, Listing, Tier, category_label, category_words};
use leptos::prelude::*;

use super::{
    Shop,
    placeholder::{Picture, placeholder},
};
use crate::ui::{Icon, IconName};

/// Why the slot has no Install button, for a screen reader.
const IN_APP: &str = ": install it in the desktop app or the terminal";

/// Official and Verified look alike: both read as Verified, with the seal.
pub fn class(tier: Tier) -> &'static str {
    match tier {
        Tier::Official | Tier::Verified => "tier-verified",
        Tier::Community => "tier-community",
        Tier::Unverified => "tier-unverified",
        Tier::Local => "tier-local",
    }
}

pub fn icon(tier: Tier) -> IconName {
    match tier {
        Tier::Official | Tier::Verified => IconName::TierVerified,
        Tier::Community | Tier::Unverified => IconName::TierCommunity,
        Tier::Local => IconName::TierLocal,
    }
}

pub fn kind_word(kind: Kind) -> &'static str {
    match kind {
        Kind::Plugin => "Plugin",
        Kind::Skill => "Skill",
        Kind::Pack => "Pack",
        Kind::Agent => "Agent",
        Kind::Connector => "Connector",
    }
}

pub fn mark(tier: Tier) -> impl IntoView {
    view! { <span class=format!("tier {}", class(tier))><Icon name=icon(tier) />{tier.word()}</span> }
}

/// The seal beside a name of a Verified listing; nothing for another tier.
pub fn seal(tier: Tier) -> Option<impl IntoView> {
    tier.verified().then(|| {
        view! { <span class="seal" title="Verified"><Icon name=IconName::TierVerified /><span class="sr">"Verified"</span></span> }
    })
}

/// The tier's mark, the kind (with a pack's skill count), who made it, the version, its
/// license, categories and installs, and for a mirror the user added, its repository's
/// GitHub stars; for an Unverified one, first the source it comes from. A part the list does not give is left out. All plain text.
pub fn facts(listing: &Listing) -> AnyView {
    let kind = match (listing.kind, listing.skills.len()) {
        (Kind::Pack, count) if count > 0 => format!("Pack \u{b7} {count} skills"),
        (kind, _) => kind_word(kind).to_owned(),
    };
    let given = |text: String| (!text.is_empty()).then(|| view! { <span>{text}</span> });
    // An Unverified listing is known by its source; its author is only that source's claim.
    let unverified = listing.tier == Tier::Unverified;
    let author = (!listing.author.is_empty()).then(|| match unverified {
        true => format!("says by {}", listing.author),
        false => format!("by {}", listing.author),
    });
    let from = unverified.then(|| match &listing.from {
        Some(host) => format!("from {} ({host})", listing.source),
        None => format!("from {}", listing.source),
    });
    view! {
        <span class="facts">
            {mark(listing.tier)}
            {from.and_then(given)}
            <span>{kind}</span>
            {author.and_then(given)}
            <span>{format!("v{}", listing.version)}</span>
            {given(listing.license.clone())}
            {given(category_words(listing).into_iter().map(category_label).collect::<Vec<_>>().join(", "))}
            {listing.installs_label().map(|installs| view! { <span>{installs}</span> })}
            {listing.repo_stars.as_ref().map(|stars| view! { <span>{stars.label()}</span> })}
        </span>
    }
    .into_any()
}

/// What goes in a cover's frame: the picture, cropped to fill, or the placeholder.
pub fn art(kind: Kind, name: &str, picture: Picture) -> AnyView {
    match picture {
        Picture::Shown(url) => view! { <img src=url alt=format!("{name} cover") /> }.into_any(),
        other => placeholder(kind, name, &other),
    }
}

/// A listing's cover frame, redrawn alone when its picture arrives.
pub fn cover(shop: Shop, listing: &Listing) -> AnyView {
    let (kind, name) = (listing.kind, listing.name.clone());
    let sha = listing.cover.as_ref().map(|cover| cover.sha256.clone());
    view! { <div class="cover">{move || art(kind, &name, shop.picture(sha.as_deref()))}</div> }
        .into_any()
}

/// The footer's one slot: a state, or where installing happens. Never two things.
pub fn slot(listing: &Listing) -> AnyView {
    match (&listing.installed, &listing.update, &listing.unfit) {
        (Some(_), Some(version), _) => view! {
            <span class="slot-state waiting"><Icon name=IconName::ArrowUp />"Update waiting"
                <span class="sr">{format!(": {version}{IN_APP}")}</span></span>
        }
        .into_any(),
        (Some(_), None, _) => {
            // A connector is among the connectors, not installed: the words of its page.
            let word = match listing.kind {
                Kind::Connector => "Added",
                _ => "Installed",
            };
            view! { <span class="slot-state installed"><Icon name=IconName::Check />{word}</span> }
                .into_any()
        }
        (None, _, Some(_)) => view! { <span class="slot-note">"Cannot run here"</span> }.into_any(),
        (None, _, None) => {
            view! { <span class="slot-note">"In the app"<span class="sr">{IN_APP}</span></span> }
                .into_any()
        }
    }
}
