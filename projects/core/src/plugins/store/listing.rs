//! What a client is shown: an entry of a checked list as a listing, the plugins found
//! here that no source installed, whether an update is offered, and the order, decided
//! here so every client shows the same.

use std::cmp::Reverse;

use chrono::{DateTime, FixedOffset};
use std::collections::{BTreeMap, BTreeSet};

use dusk_protocol::plugin::{
    Connector, ConnectorState, Kind, LOCAL_SOURCE, Listing, Order, PICKS, Picks, RepoStars, Runs,
    Tier,
};

use super::{
    index::{Badge, Entry, Server},
    record::Record,
    source::Fetched,
};
use crate::{
    init::paths::Paths,
    plugins::{catalog, manifest::Manifest},
};

/// What is set up here, for the state of a plugin's connectors.
#[derive(Debug, Default)]
pub struct Here {
    /// The MCP servers of the user's config, by name, with the command line or address
    /// each has; a plugin's of the same name is never used.
    pub yours: BTreeMap<String, String>,
    /// The plugins that are on.
    pub on: BTreeSet<String>,
    /// The names of the MCP servers the plugins in the plugins folder bring, on or off:
    /// a connector may never take one.
    pub plugin_servers: BTreeSet<String>,
}

impl Here {
    fn connectors(&self, plugin: &str, installed: bool, servers: &[Server]) -> Vec<Connector> {
        servers
            .iter()
            .map(|server| Connector {
                name: server.name.clone(),
                runs: match &server.url {
                    Some(url) => Runs::Url(url.clone()),
                    None => Runs::Command(server.line()),
                },
                state: if self.yours.contains_key(&server.name) {
                    ConnectorState::Yours
                } else if installed && self.on.contains(plugin) {
                    ConnectorState::Added
                } else {
                    ConnectorState::NotAdded
                },
            })
            .collect()
    }
}

impl Here {
    /// What every page of the store is listed against: `config`'s servers, the plugins
    /// switched on and the servers of every plugin here.
    pub fn of(config: &crate::config::Config, paths: &Paths, on: BTreeSet<String>) -> Self {
        Self {
            yours: config
                .mcp()
                .iter()
                .map(|(name, server)| (name.clone(), super::connector::target(server)))
                .collect(),
            on,
            plugin_servers: plugin_servers(paths),
        }
    }
}

/// The names of the MCP servers of every plugin in the plugins folder.
pub fn plugin_servers(paths: &Paths) -> BTreeSet<String> {
    catalog::plugin_folders(&catalog::folder(paths))
        .into_iter()
        .filter_map(|folder| Manifest::load(&folder).ok())
        .flat_map(|manifest| manifest.mcp.into_keys())
        .collect()
}

pub fn listing(
    paths: &Paths,
    record: &Record,
    here: &Here,
    source: &Fetched,
    entry: &Entry,
) -> Listing {
    if let Some(server) = entry
        .server
        .as_ref()
        .filter(|_| entry.kind == Kind::Connector)
    {
        return connector(paths, record, here, source, entry, server);
    }
    let installed = record
        .installed_from(paths, source, &entry.name)
        .map(|item| item.version.clone());
    let base = listing_of_kind(source, entry, tier(source, entry));
    Listing {
        connectors: here.connectors(&entry.name, installed.is_some(), &entry.mcp),
        programs: entry.programs.clone(),
        permissions: entry.consent(base.tier),
        update: installed
            .as_deref()
            .and_then(|installed| newer(&entry.version, installed)),
        installed,
        unfit: entry.unfit(),
        skills: entry.skills.clone(),
        origin: match source.tier {
            // The list's `source` is only its claim; the pinned repository is not.
            Tier::Unverified => entry.upstream.as_ref().map(|upstream| {
                format!(
                    "https://github.com/{}/tree/{}",
                    upstream.repo, upstream.commit
                )
            }),
            _ => entry.source.clone(),
        },
        upstream: entry.upstream.as_ref().map(super::upstream::Upstream::line),
        interface: entry
            .interface
            .as_ref()
            .map(|interface| interface.title.clone()),
        ..base
    }
}

/// The listing of an entry this duskcode cannot offer: shown with what could be read of
/// it and why, never installed, and with no update for the version here.
pub fn incompatible(
    paths: &Paths,
    record: &Record,
    source: &Fetched,
    item: &super::index::Incompatible,
) -> Listing {
    let entry = &item.entry;
    let installed = match entry.kind {
        Kind::Connector => record
            .connectors
            .get(&entry.name)
            .filter(|added| added.is_from(source))
            .map(|added| added.version.clone()),
        _ => record
            .installed_from(paths, source, &entry.name)
            .map(|item| item.version.clone()),
    };
    Listing {
        installed,
        unfit: Some(item.why.text().to_owned()),
        incompatible: Some(item.why),
        origin: entry.source.clone(),
        ..listing_of_kind(source, entry, tier(source, entry))
    }
}

/// A connector's listing: added when the store added it from this source and the config
/// still has that server; a server of the user's under its name is theirs, and keeps the
/// listing from being added.
fn connector(
    paths: &Paths,
    record: &Record,
    here: &Here,
    source: &Fetched,
    entry: &Entry,
    server: &super::connector::Spec,
) -> Listing {
    let name = &entry.name;
    let config = server.config(paths, name);
    let target = config.target();
    let added = record
        .connectors
        .get(name)
        .filter(|added| added.is_from(source) && here.yours.get(name) == Some(&added.target));
    let installed = added.map(|added| added.version.clone());
    let state = match (added, here.yours.contains_key(name)) {
        (Some(_), _) => ConnectorState::Added,
        (None, true) => ConnectorState::Yours,
        (None, false) => ConnectorState::NotAdded,
    };
    let tier = tier(source, entry);
    let unfit = taken_name(here, &source.name, name).or_else(|| match state {
        ConnectorState::Yours => Some(format!(
            "a connector of yours is named {name}; rename or remove it to add this one"
        )),
        _ => server.unfit(name, tier, entry.badge),
    });
    let base = listing_of_kind(source, entry, tier);
    Listing {
        connectors: vec![Connector {
            name: name.clone(),
            runs: match &server.url {
                Some(url) => Runs::Url(url.clone()),
                None => Runs::Command(target),
            },
            state,
        }],
        permissions: entry.consent(tier),
        update: installed
            .as_deref()
            .and_then(|installed| newer(&entry.version, installed)),
        installed,
        unfit,
        server: Some(server.shown()),
        origin: entry.source.clone(),
        ..base
    }
}

/// Why a connector may not take `name`: a plugin here brings a server of that name, or,
/// from a source other than the official one, the name is close to a server already
/// set up, which it could pass for. A server of exactly that name is the listing's
/// state, not this: its own once added, or the user's. The Workshop shows it on the
/// listing, and the core asks it again when the connector is added.
pub fn taken_name(here: &Here, source: &str, name: &str) -> Option<String> {
    if here.plugin_servers.contains(name) {
        return Some(format!(
            "a plugin here brings an MCP server named {name}; a connector may not take it"
        ));
    }
    if source == dusk_protocol::plugin::OFFICIAL_SOURCE {
        return None;
    }
    let near = here
        .yours
        .keys()
        .filter(|other| other.as_str() != name)
        .chain(&here.plugin_servers)
        .find(|other| super::guard::close(name, other))?;
    Some(format!(
        "{name} is too close to the MCP server {near} set up here; this source may not take it"
    ))
}

/// The fields every listing of a list's entry shows the same way.
fn listing_of_kind(source: &Fetched, entry: &Entry, tier: Tier) -> Listing {
    Listing {
        name: entry.name.clone(),
        version: entry.version.clone(),
        description: entry.description.clone(),
        platforms: entry.platforms.clone(),
        clients: entry.clients.clone(),
        homepage: entry.homepage.clone(),
        tier,
        source: source.name.clone(),
        kind: entry.kind,
        category: entry.category.clone(),
        tags: entry.tags.clone(),
        cover: entry
            .cover
            .as_ref()
            .map(|cover| dusk_protocol::plugin::Cover {
                path: cover.path.clone(),
                sha256: cover.sha256.clone(),
                size: cover.size,
            }),
        screenshots: entry
            .screenshots
            .iter()
            .map(|screenshot| dusk_protocol::plugin::ScreenshotRef {
                caption: screenshot.caption.clone(),
            })
            .collect(),
        repo_stars: repo_stars(source.tier, entry),
        installs: entry.installs,
        created: entry.created.clone(),
        updated: entry.updated.clone(),
        author: entry.author.clone().unwrap_or_default(),
        license: entry.license.clone().unwrap_or_default(),
        categories: entry.categories.clone(),
        from: (source.tier == Tier::Unverified)
            .then(|| {
                reqwest::Url::parse(&source.url)
                    .ok()?
                    .host_str()
                    .map(str::to_owned)
            })
            .flatten(),
        ..Listing::default()
    }
}

/// The names an Unverified listing may not take, or come close to: every name an
/// Official or Verified listing offers, everything installed here from another source,
/// the built-in skills and their pack, and the folders under `skills/` and `agents/`
/// that are not this source's own.
pub fn taken(
    paths: &Paths,
    record: &Record,
    fetched: &[Fetched],
    source: &str,
) -> BTreeSet<String> {
    let mut names: BTreeSet<String> = fetched
        .iter()
        .flat_map(|item| {
            item.index
                .entries()
                .filter(move |entry| matches!(tier(item, entry), Tier::Official | Tier::Verified))
                .map(|entry| entry.name.clone())
        })
        .collect();
    let own: BTreeSet<&str> = record
        .installed
        .iter()
        .filter(|(_, item)| item.source == source)
        .map(|(_, item)| item.folder.as_str())
        .collect();
    names.extend(
        record
            .installed
            .iter()
            .chain(&record.connectors)
            .filter(|(_, item)| item.source != source)
            .map(|(name, _)| name.clone()),
    );
    // The official list's names as last read stay taken while it cannot be read now.
    names.extend(record.official_names.iter().cloned());
    names.insert(crate::catalog::skills::BUILTIN_PACK.to_owned());
    names.extend(crate::catalog::agents::builtin_names());
    let builtin = crate::catalog::skills::builtin_dir();
    for (part, root) in [
        ("skills", builtin.clone()),
        ("skills", Some(paths.skills_dir())),
        ("agents", Some(paths.agents_dir())),
    ] {
        let Some(entries) = root.and_then(|root| std::fs::read_dir(root).ok()) else {
            continue;
        };
        for item in entries.flatten() {
            let Some(name) = item.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            if !name.starts_with('.') && !own.contains(format!("{part}/{name}").as_str()) {
                names.insert(name);
            }
        }
    }
    names
}

/// Why a listing of a source other than the official one may not be installed under its
/// name: an agent named as, or close to, an agent duskcode brings would replace it.
pub fn reserved(source: &str, entry_kind: Kind, name: &str) -> Option<String> {
    if source == dusk_protocol::plugin::OFFICIAL_SOURCE || entry_kind != Kind::Agent {
        return None;
    }
    let builtin = crate::catalog::agents::builtin_names();
    let found = builtin
        .iter()
        .find(|other| super::guard::close(name, other))?;
    Some(format!(
        "{name} is, or is close to, the built-in agent {found}; only duskcode's own list may \
         bring an agent of that name"
    ))
}

/// Marks a listing of another source than the official one that would take a built-in
/// agent's name as unfit.
pub fn guard_agents(listings: &mut [Listing]) {
    for listing in listings.iter_mut() {
        if let Some(why) = reserved(&listing.source, listing.kind, &listing.name) {
            listing.unfit = Some(why);
        }
    }
}

/// Marks an Unverified listing whose name is, or is close to, one of `taken` as unfit:
/// it may never pass for a trusted or installed one.
pub fn guard_names(listings: &mut [Listing], taken: &BTreeMap<String, BTreeSet<String>>) {
    for listing in listings
        .iter_mut()
        .filter(|listing| listing.tier == Tier::Unverified)
    {
        let Some(names) = taken.get(&listing.source) else {
            continue;
        };
        if let Some(why) = super::guard::shadow(&listing.name, names.iter().map(String::as_str)) {
            listing.unfit = Some(why);
        }
    }
}

/// Who the Official mark is for: the maintainers of the official Workshop, as its
/// publisher (`scripts/repo.py`) names them. "Duskcode" is the canonical name; the
/// lowercase one stays for lists signed before it.
const OWNERS: [&str; 3] = ["Duskcode", "duskcode", "DroBov1Tya"];

/// The names in an author line, such as "Duskcode, fuad00": several authors share the
/// one line separated by commas, so a duskcode that reads one name still reads the list
/// and shows them all.
pub fn authors(line: &str) -> impl Iterator<Item = &str> {
    line.split(',').map(str::trim)
}

/// Whether the first name of `author` is one of the official Workshop's maintainers: the
/// work is theirs, whoever else made it with them.
pub(super) fn by_owner(author: &str) -> bool {
    authors(author)
        .next()
        .is_some_and(|first| OWNERS.contains(&first))
}

/// How far `entry` is trusted: its source's tier, lowered to Verified for an entry of the
/// official list that somebody else made. Only the official list's badge and author are
/// read, and only to lower: a mirror's list cannot raise its own trust by what it says.
pub fn tier(source: &Fetched, entry: &Entry) -> Tier {
    let not_ours = entry.badge == Some(Badge::Verified)
        || entry
            .author
            .as_deref()
            .is_some_and(|author| !by_owner(author));
    if source.tier == Tier::Official && not_ours {
        Tier::Verified
    } else {
        source.tier
    }
}

/// The stars a listing may show: only a mirror the user added, and only with the GitHub
/// repository its `homepage` names, since the count is that repository's. The official
/// list's and a verified mirror's counts were the store's or a vendor's whole
/// repository's, so they are dropped whatever a list says.
fn repo_stars(tier: Tier, entry: &Entry) -> Option<RepoStars> {
    if tier != Tier::Community || entry.stars == 0 {
        return None;
    }
    Some(RepoStars {
        repo: github_repo(entry.homepage.as_deref()?)?,
        stars: entry.stars,
    })
}

/// `owner/name` of a `https://github.com/owner/name[/...]` page; nothing for any other
/// page or for a name GitHub would not allow, so the text shown stays a plain name.
fn github_repo(page: &str) -> Option<String> {
    let rest = page.strip_prefix("https://")?;
    let (host, path) = rest.split_once('/')?;
    if !host.eq_ignore_ascii_case("github.com") {
        return None;
    }
    let path = path.split(['?', '#']).next()?;
    let mut parts = path.split('/');
    let owner = parts.next()?;
    let name = parts.next()?;
    let name = name.strip_suffix(".git").unwrap_or(name);
    let owner_ok = (1..=39).contains(&owner.len())
        && owner
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-');
    let name_ok = (1..=100).contains(&name.len())
        && !name.starts_with('.')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'));
    (owner_ok && name_ok).then(|| format!("{owner}/{name}"))
}

/// Marks every listing whose name another source offers too.
pub fn mark_clashes(listings: &mut [Listing]) {
    let mut sources = std::collections::BTreeMap::<String, usize>::new();
    for listing in listings.iter() {
        *sources.entry(listing.name.clone()).or_default() += 1;
    }
    for listing in listings {
        listing.clash = sources[&listing.name] > 1;
    }
}

/// The plugins in the plugins folder that no source installed: shipped with duskcode or
/// put there by the user. Shown, never updated or removed by the store.
pub fn local(paths: &Paths, record: &Record, here: &Here) -> Vec<Listing> {
    catalog::plugin_folders(&catalog::folder(paths))
        .into_iter()
        .filter_map(|folder| {
            let name = folder.file_name()?.to_str()?.to_owned();
            if record.installed.contains_key(&name) {
                return None;
            }
            let manifest = Manifest::load(&folder)
                .inspect_err(|error| tracing::debug!("plugin {name} not listed: {error:#}"))
                .ok()?;
            let programs = manifest.programs();
            let servers = super::servers(&manifest);
            let connectors = here.connectors(&name, true, &servers);
            let mut permissions = super::index::brings(&programs, &servers);
            if let Some(interface) = &manifest.interface {
                permissions.extend(crate::plugins::interface::consent(&interface.needs));
            }
            permissions.extend(manifest.permissions.lines());
            permissions.extend(manifest.button_consent());
            Some(Listing {
                name,
                connectors,
                programs,
                description: manifest.description,
                platforms: manifest.platforms,
                clients: manifest.clients,
                permissions,
                installed: Some(manifest.version.clone()),
                version: manifest.version,
                tier: Tier::Local,
                source: LOCAL_SOURCE.to_owned(),
                kind: Kind::Plugin,
                interface: manifest.interface.map(|interface| interface.title),
                ..Listing::default()
            })
        })
        .collect()
}

/// `available`, when it is a strictly greater semantic version than `installed`. A
/// version that is not one offers no update rather than a guess; build metadata does
/// not count, as semver says.
pub fn newer(available: &str, installed: &str) -> Option<String> {
    let parse = |text: &str| {
        let mut version = semver::Version::parse(text).ok()?;
        version.build = semver::BuildMetadata::EMPTY;
        Some(version)
    };
    (parse(available)? > parse(installed)?).then(|| available.to_owned())
}

/// Sorts by `order`; ties, and listings without the date or count sorted on, keep the
/// trust order: Official, Verified, Community, Unverified, Local, then by name.
pub fn sort(listings: &mut [Listing], order: Order) {
    let trust = |listing: &Listing| (listing.tier, listing.name.clone(), listing.source.clone());
    match order {
        Order::Trust => listings.sort_by_key(trust),
        Order::Newest => listings.sort_by_key(|item| (Reverse(date(&item.created)), trust(item))),
        Order::Updated => listings.sort_by_key(|item| (Reverse(date(&item.updated)), trust(item))),
        Order::Installs => listings.sort_by_key(|item| (Reverse(item.installs), trust(item))),
    }
}

/// The shelves of `listings`: the first few by date, each an index into `listings`, so
/// a client shows them without sorting anything itself. None ranks by stars: a mirror
/// writes its own count.
pub fn picks(listings: &[Listing]) -> Picks {
    let top = |order: Order, has: fn(&Listing) -> bool| -> Vec<usize> {
        let mut sorted: Vec<Listing> = listings.iter().filter(|item| has(item)).cloned().collect();
        sort(&mut sorted, order);
        sorted
            .iter()
            .take(PICKS)
            .filter_map(|item| {
                listings
                    .iter()
                    .position(|other| other.source == item.source && other.name == item.name)
            })
            .collect()
    };
    Picks {
        newest: top(Order::Newest, |item| date(&item.created).is_some()),
        updated: top(Order::Updated, |item| date(&item.updated).is_some()),
    }
}

/// None sorts after every date once reversed.
fn date(text: &Option<String>) -> Option<DateTime<FixedOffset>> {
    text.as_deref()
        .and_then(|text| DateTime::parse_from_rfc3339(text).ok())
}
