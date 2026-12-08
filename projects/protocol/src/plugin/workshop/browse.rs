//! How every client lays the Workshop out: its categories, the kind tabs over it, the
//! sections of its landing page and the orders of a category or a search. None of it is
//! on the wire: the list carries each listing's `category` and `categories` as words, and
//! a word this build does not know is shown as it is, filed under Other, never refused.

use std::cmp::Reverse;

use super::{CATEGORIES, Kind, Listing, OFFICIAL_SOURCE, Scope, Tier};

/// One of the Workshop's categories: what a listing is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Category {
    /// The word in the list's `category`.
    pub slug: &'static str,
    pub label: &'static str,
    /// One line on what it holds.
    pub about: &'static str,
}

/// The Workshop's categories, in the order a client shows them. Each listing names one
/// as its `category`; its `categories` are its topics, from `CATEGORIES`, which a list
/// read by an older duskcode must keep to.
pub const TAXONOMY: [Category; 12] = [
    Category {
        slug: "interface",
        label: "Interfaces",
        about: "Other windows for Dusk Code: layouts and workbenches.",
    },
    Category {
        slug: "appearance",
        label: "Appearance",
        about: "Themes, fonts and looks.",
    },
    Category {
        slug: "providers",
        label: "Providers",
        about: "Models and the services that serve them.",
    },
    Category {
        slug: "coding",
        label: "Coding",
        about: "Writing, reviewing and testing code.",
    },
    Category {
        slug: "work",
        label: "Work and teams",
        about: "Docs, tasks, tickets and team chat.",
    },
    Category {
        slug: "cloud",
        label: "Cloud and data",
        about: "Hosting, databases, payments and monitoring.",
    },
    Category {
        slug: "research",
        label: "Docs and research",
        about: "Reference docs, the web and models to look things up in.",
    },
    Category {
        slug: "safety",
        label: "Safety",
        about: "Sandboxes, permissions and security reviews.",
    },
    Category {
        slug: "automation",
        label: "Automation",
        about: "Remote control, browsers and jobs that run on their own.",
    },
    Category {
        slug: "devices",
        label: "Devices",
        about: "Simulators and phones beside a chat.",
    },
    Category {
        slug: "gpu",
        label: "GPU and ML",
        about: "CUDA, kernels and accelerated data.",
    },
    Category {
        slug: "design",
        label: "Design and media",
        about: "Front ends, art, audio and documents.",
    },
];

/// Where a listing is filed: a category this build knows, a topic a list gave as its
/// category, or Other for a word it does not know or none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Filed {
    Category(&'static Category),
    Topic(&'static str),
    Other,
}

impl Filed {
    /// What `slug` is filed under.
    pub fn of_slug(slug: &str) -> Self {
        if let Some(category) = TAXONOMY.iter().find(|category| category.slug == slug) {
            return Self::Category(category);
        }
        match CATEGORIES.iter().find(|topic| **topic == slug) {
            Some(topic) => Self::Topic(topic),
            None => Self::Other,
        }
    }

    /// What a listing is filed under, by its primary category.
    pub fn of(listing: &Listing) -> Self {
        Self::of_slug(primary(listing))
    }

    /// Every place a listing can be filed, in the order a client shows them.
    pub fn all() -> impl Iterator<Item = Filed> {
        TAXONOMY
            .iter()
            .map(Self::Category)
            .chain(
                CATEGORIES
                    .iter()
                    .filter(|topic| !TAXONOMY.iter().any(|category| category.slug == **topic))
                    .map(|topic| Self::Topic(topic)),
            )
            .chain([Self::Other])
    }

    /// The word for its rail and its section.
    pub fn label(self) -> String {
        match self {
            Self::Category(category) => category.label.to_owned(),
            Self::Topic(topic) => capitalized(topic),
            Self::Other => "Other".to_owned(),
        }
    }

    /// One line under its section's name.
    pub fn about(self) -> &'static str {
        match self {
            Self::Category(category) => category.about,
            Self::Topic(_) => "",
            Self::Other => "Filed under a category this version does not know yet.",
        }
    }

    /// A word for an element's id or a URL: the slug, or `other`.
    pub fn key(self) -> &'static str {
        match self {
            Self::Category(category) => category.slug,
            Self::Topic(topic) => topic,
            Self::Other => "other",
        }
    }

    /// The one `key` names.
    pub fn from_key(key: &str) -> Self {
        Self::of_slug(key)
    }
}

/// A listing's primary category: its `category`, else the first of its `categories`;
/// empty when the list gives neither.
pub fn primary(listing: &Listing) -> &str {
    match listing.category.as_str() {
        "" => listing.categories.first().map_or("", String::as_str),
        category => category,
    }
}

/// How a category word reads on a chip: a known category's label, any other word as the
/// list gave it, its first letter capitalised.
pub fn category_label(slug: &str) -> String {
    match Filed::of_slug(slug) {
        Filed::Category(category) => category.label.to_owned(),
        _ => capitalized(slug),
    }
}

/// The category words of a listing for its chips: its primary first, then its topics,
/// each once.
pub fn category_words(listing: &Listing) -> Vec<&str> {
    let mut words: Vec<&str> = Vec::new();
    for word in
        std::iter::once(primary(listing)).chain(listing.categories.iter().map(String::as_str))
    {
        if !word.is_empty() && !words.contains(&word) {
            words.push(word);
        }
    }
    words
}

fn capitalized(word: &str) -> String {
    let mut chars = word.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// The places the listings are filed under with how many each holds, in the order a
/// client shows them; none that holds nothing.
pub fn rail(listings: &[&Listing]) -> Vec<(Filed, usize)> {
    Filed::all()
        .map(|filed| {
            let count = listings
                .iter()
                .filter(|listing| Filed::of(listing) == filed)
                .count();
            (filed, count)
        })
        .filter(|(_, count)| *count > 0)
        .collect()
}

/// The kind tabs over the Workshop.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum KindTab {
    #[default]
    All,
    Plugins,
    /// Plugins that bring a desktop interface.
    Interfaces,
    /// Connectors and the plugins that bring an MCP server, as the Connectors shelf.
    Connectors,
    /// Skills and packs.
    Skills,
    Agents,
}

impl KindTab {
    pub const ALL: [KindTab; 6] = [
        Self::All,
        Self::Plugins,
        Self::Interfaces,
        Self::Connectors,
        Self::Skills,
        Self::Agents,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Plugins => "Plugins",
            Self::Interfaces => "Interfaces",
            Self::Connectors => "Connectors",
            Self::Skills => "Skills",
            Self::Agents => "Agents",
        }
    }

    /// Whether `listing` is under this tab.
    pub fn holds(self, listing: &Listing) -> bool {
        match self {
            Self::All => true,
            Self::Plugins => Scope::Plugins.holds(listing),
            Self::Interfaces => listing.kind == Kind::Plugin && listing.interface.is_some(),
            Self::Connectors => Scope::Connectors.holds(listing),
            Self::Skills => Scope::Skills.holds(listing),
            Self::Agents => Scope::Agents.holds(listing),
        }
    }

    /// The tab a shelf of Customize opens the Workshop on.
    pub fn of(scope: Scope) -> Self {
        match scope {
            Scope::Connectors => Self::Connectors,
            Scope::Skills => Self::Skills,
            Scope::Plugins => Self::Plugins,
            Scope::Agents => Self::Agents,
        }
    }

    /// The shelf of Customize that holds what this tab shows installed; none for All.
    pub fn scope(self) -> Option<Scope> {
        match self {
            Self::All => None,
            Self::Plugins | Self::Interfaces => Some(Scope::Plugins),
            Self::Connectors => Some(Scope::Connectors),
            Self::Skills => Some(Scope::Skills),
            Self::Agents => Some(Scope::Agents),
        }
    }

    /// The title of the section of what is installed under it.
    pub fn yours(self) -> &'static str {
        match self {
            Self::All | Self::Plugins => "Your plugins",
            Self::Interfaces => "Your interfaces",
            Self::Connectors => "Your connectors",
            Self::Skills => "Your skills",
            Self::Agents => "Your agents",
        }
    }
}

/// The order of a category, a section shown whole or a search.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Sort {
    /// The core's order: Verified first, then by name.
    #[default]
    Trust,
    Installs,
    Updated,
    Newest,
    Name,
}

impl Sort {
    pub const ALL: [Sort; 5] = [
        Self::Trust,
        Self::Installs,
        Self::Updated,
        Self::Newest,
        Self::Name,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Trust => "Verified first",
            Self::Installs => "Most installed",
            Self::Updated => "Recently updated",
            Self::Newest => "New",
            Self::Name => "Name",
        }
    }

    /// Sorts `listings`, which came in the core's order; ties keep it.
    pub fn apply(self, listings: &mut [&Listing]) {
        match self {
            Self::Trust => {}
            Self::Installs => listings.sort_by_key(|listing| Reverse(listing.installs)),
            Self::Updated => listings.sort_by(|a, b| b.updated.cmp(&a.updated)),
            Self::Newest => listings.sort_by(|a, b| b.created.cmp(&a.created)),
            Self::Name => listings.sort_by_key(|listing| listing.name.to_lowercase()),
        }
    }
}

/// A section of the landing page, and what "Show all" opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Section {
    /// What is installed here.
    Yours,
    /// Most installs first.
    MostUsed,
    /// Newest `created` first.
    New,
    /// Latest `updated` first.
    Updated,
    Filed(Filed),
}

impl Section {
    /// Its title, the installed section's after the tab in view.
    pub fn title(self, tab: KindTab) -> String {
        match self {
            Self::Yours => tab.yours().to_owned(),
            Self::MostUsed => "Most used".to_owned(),
            Self::New => "New".to_owned(),
            Self::Updated => "Recently updated".to_owned(),
            Self::Filed(filed) => filed.label(),
        }
    }

    /// What it holds of `listings`, in its own order: a category in the core's.
    pub fn holds<'a>(self, listings: &[&'a Listing]) -> Vec<&'a Listing> {
        let mut held: Vec<&Listing> = listings
            .iter()
            .copied()
            .filter(|listing| match self {
                Self::Yours => listing.installed.is_some(),
                Self::MostUsed => listing.installs.is_some_and(|count| count > 0),
                Self::New => listing.created.is_some(),
                Self::Updated => listing.updated.is_some(),
                Self::Filed(filed) => Filed::of(listing) == filed,
            })
            .collect();
        match self {
            Self::MostUsed => Sort::Installs.apply(&mut held),
            Self::New => Sort::Newest.apply(&mut held),
            Self::Updated => Sort::Updated.apply(&mut held),
            Self::Yours | Self::Filed(_) => {}
        }
        held
    }

    /// The sections of the landing page in their order, each with what it holds, none
    /// empty: what is installed, then the most used, the new and the recently updated,
    /// then one per category.
    pub fn landing<'a>(listings: &[&'a Listing]) -> Vec<(Section, Vec<&'a Listing>)> {
        [Self::Yours, Self::MostUsed, Self::New, Self::Updated]
            .into_iter()
            .chain(Filed::all().map(Self::Filed))
            .map(|section| (section, section.holds(listings)))
            .filter(|(_, held)| !held.is_empty())
            .collect()
    }
}

impl Tier {
    /// How every client names it: Official and Verified both read as Verified, the work
    /// of duskcode's maintainers told apart only by its author.
    pub fn word(self) -> &'static str {
        match self {
            Self::Official | Self::Verified => "Verified",
            Self::Community => "Community",
            Self::Unverified => "Unverified",
            Self::Local => "Local",
        }
    }

    /// Signed by the key built into duskcode, or by a mirror the official list vouches for.
    pub fn verified(self) -> bool {
        matches!(self, Self::Official | Self::Verified)
    }
}

/// How every client names a source: the official one as the Workshop.
pub fn source_label(source: &str) -> &str {
    match source {
        OFFICIAL_SOURCE => "Dusk Code Workshop",
        source => source,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filed(name: &str, category: &str, topics: &[&str]) -> Listing {
        Listing {
            name: name.into(),
            category: category.into(),
            categories: topics.iter().map(|topic| topic.to_string()).collect(),
            ..Listing::default()
        }
    }

    #[test]
    fn a_word_this_build_does_not_know_is_filed_under_other_as_it_is() {
        let listings = [
            filed("compact", "interface", &["productivity"]),
            filed("sandbox", "safety", &["security"]),
            filed("old", "", &["devops"]),
            filed("robot", "robotics", &[]),
            filed("bare", "", &[]),
        ];
        let shown: Vec<&Listing> = listings.iter().collect();
        assert_eq!(Filed::of(&listings[0]).label(), "Interfaces");
        assert_eq!(Filed::of(&listings[2]), Filed::Topic("devops"));
        assert_eq!(Filed::of(&listings[3]), Filed::Other);
        assert_eq!(category_label("robotics"), "Robotics");
        assert_eq!(category_words(&listings[0]), ["interface", "productivity"]);
        let rail: Vec<(String, usize)> = rail(&shown)
            .into_iter()
            .map(|(filed, count)| (filed.label(), count))
            .collect();
        assert_eq!(
            rail,
            [
                ("Interfaces".to_owned(), 1),
                ("Safety".to_owned(), 1),
                ("Devops".to_owned(), 1),
                ("Other".to_owned(), 2),
            ]
        );
        assert_eq!(Filed::from_key("other"), Filed::Other);
        assert_eq!(Filed::from_key("cloud").label(), "Cloud and data");
    }

    #[test]
    fn the_landing_holds_only_sections_with_something_in_them() {
        let mut a = filed("a", "coding", &[]);
        a.installs = Some(5);
        a.installed = Some("1.0.0".into());
        let mut b = filed("b", "coding", &[]);
        b.installs = Some(9);
        b.updated = Some("2026-12-01T00:00:00Z".into());
        let c = filed("c", "cloud", &[]);
        let listings = [&a, &b, &c];
        let landing: Vec<(Section, Vec<&str>)> = Section::landing(&listings)
            .into_iter()
            .map(|(section, held)| (section, held.iter().map(|l| l.name.as_str()).collect()))
            .collect();
        let coding = Filed::of_slug("coding");
        let cloud = Filed::of_slug("cloud");
        assert_eq!(
            landing,
            [
                (Section::Yours, vec!["a"]),
                (Section::MostUsed, vec!["b", "a"]),
                (Section::Updated, vec!["b"]),
                (Section::Filed(coding), vec!["a", "b"]),
                (Section::Filed(cloud), vec!["c"]),
            ]
        );
        assert_eq!(Section::Yours.title(KindTab::Skills), "Your skills");
    }

    #[test]
    fn sorts_keep_the_core_order_on_ties() {
        let mut x = filed("Beta", "", &[]);
        x.installs = Some(3);
        let mut y = filed("alpha", "", &[]);
        y.created = Some("2026-01-01T00:00:00Z".into());
        let z = filed("gamma", "", &[]);
        let names = |sort: Sort| {
            let mut listings = vec![&x, &y, &z];
            sort.apply(&mut listings);
            listings.iter().map(|l| l.name.clone()).collect::<Vec<_>>()
        };
        assert_eq!(names(Sort::Trust), ["Beta", "alpha", "gamma"]);
        assert_eq!(names(Sort::Name), ["alpha", "Beta", "gamma"]);
        assert_eq!(names(Sort::Installs), ["Beta", "alpha", "gamma"]);
        assert_eq!(names(Sort::Newest), ["alpha", "Beta", "gamma"]);
    }

    #[test]
    fn official_and_verified_read_the_same() {
        assert_eq!(Tier::Official.word(), "Verified");
        assert_eq!(Tier::Verified.word(), "Verified");
        assert!(Tier::Official.verified() && !Tier::Community.verified());
        assert_eq!(source_label(OFFICIAL_SOURCE), "Dusk Code Workshop");
        assert_eq!(source_label("friends"), "friends");
    }

    #[test]
    fn tabs_hold_their_kinds() {
        let interface = Listing {
            kind: Kind::Plugin,
            interface: Some("Compact".into()),
            ..Listing::default()
        };
        let pack = Listing {
            kind: Kind::Pack,
            ..Listing::default()
        };
        assert!(KindTab::Interfaces.holds(&interface) && KindTab::Plugins.holds(&interface));
        assert!(!KindTab::Interfaces.holds(&pack) && KindTab::Skills.holds(&pack));
        assert!(KindTab::ALL.iter().all(|tab| tab.label() != ""));
    }
}
