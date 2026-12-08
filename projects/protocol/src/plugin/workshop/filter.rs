//! What narrows the Workshop's list: the shelf or kind tab, the search, the tiers and kinds
//! chosen, the category and the switches of the filter menu. Every client filters with
//! it, so one search finds the same listings everywhere.

use std::collections::BTreeSet;

use super::{CATEGORIES, Filed, Kind, KindTab, Listing, Order, Scope, Tier, category_words};
use crate::catalog::SkillPack;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StoreFilter<'a> {
    /// The shelf; none shows every kind.
    pub scope: Option<Scope>,
    /// Lower case and trimmed; empty matches everything.
    query: String,
    /// All when empty.
    pub tiers: &'a [Tier],
    /// All when empty.
    pub kinds: &'a [Kind],
    /// The listings filed there, by `Filed::key`.
    pub category: Option<&'a str>,
    /// The kind tab; all of them when none.
    pub tab: Option<KindTab>,
    /// Only Official and Verified listings.
    pub verified_only: bool,
    /// Only what is installed here.
    pub installed_only: bool,
    /// Only what this duskcode can install on this machine.
    pub compatible_only: bool,
}

impl<'a> StoreFilter<'a> {
    pub fn new(
        scope: Option<Scope>,
        query: &str,
        tiers: &'a [Tier],
        kinds: &'a [Kind],
        category: Option<&'a str>,
    ) -> Self {
        Self {
            scope,
            query: query.trim().to_lowercase(),
            tiers,
            kinds,
            category,
            ..Self::default()
        }
    }

    /// The same, under the kind tab `tab`.
    pub fn tab(self, tab: KindTab) -> Self {
        Self {
            tab: Some(tab),
            ..self
        }
    }

    /// The same, with the filter menu's switches: Verified only, Installed, Compatible only.
    pub fn switches(
        self,
        verified_only: bool,
        installed_only: bool,
        compatible_only: bool,
    ) -> Self {
        Self {
            verified_only,
            installed_only,
            compatible_only,
            ..self
        }
    }

    /// Nothing narrows the list and it is in trust order: the storefront, not results.
    pub fn browsing(&self, order: Order) -> bool {
        self.query.is_empty()
            && self.category.is_none()
            && self.tiers.is_empty()
            && self.kinds.is_empty()
            && !self.verified_only
            && !self.installed_only
            && !self.compatible_only
            && order == Order::Trust
    }

    /// Whether a search narrows the list.
    pub fn searching(&self) -> bool {
        !self.query.is_empty()
    }

    /// The listings left after the shelf, tab, tiers, kinds, category, switches and search,
    /// in the given order. A search looks in the name, the description, the author, the
    /// tags and the categories, by their words and their labels.
    pub fn visible<'l>(&self, listings: &'l [Listing]) -> Vec<&'l Listing> {
        listings
            .iter()
            .filter(|listing| self.scope.is_none_or(|scope| scope.holds(listing)))
            .filter(|listing| self.tab.is_none_or(|tab| tab.holds(listing)))
            .filter(|listing| self.tiers.is_empty() || self.tiers.contains(&listing.tier))
            .filter(|listing| self.kinds.is_empty() || self.kinds.contains(&listing.kind))
            .filter(|listing| {
                self.category
                    .is_none_or(|key| Filed::of(listing) == Filed::from_key(key))
            })
            .filter(|listing| !self.verified_only || listing.tier.verified())
            .filter(|listing| !self.installed_only || listing.installed.is_some())
            .filter(|listing| {
                !self.compatible_only || (listing.incompatible.is_none() && listing.unfit.is_none())
            })
            .filter(|listing| {
                if self.query.is_empty() {
                    return true;
                }
                let tags = listing.tags.join(" ");
                let words = category_words(listing);
                let labels: Vec<String> = words
                    .iter()
                    .map(|word| super::category_label(word))
                    .collect();
                let mut texts = vec![
                    listing.name.as_str(),
                    listing.description.as_str(),
                    listing.author.as_str(),
                    tags.as_str(),
                ];
                texts.extend(words.iter().copied());
                texts.extend(labels.iter().map(String::as_str));
                self.finds(&texts)
            })
            .collect()
    }

    /// The packs here that no pack listing of `listings` names, unless a filter leaves
    /// them out: they count as local packs, with no category. A search looks in the name,
    /// the title and the description.
    pub fn local_packs<'p>(
        &self,
        packs: &'p [SkillPack],
        listings: &[Listing],
    ) -> Vec<&'p SkillPack> {
        let shown = self
            .scope
            .is_none_or(|scope| scope.kinds().contains(&Kind::Pack))
            && self
                .tab
                .is_none_or(|tab| matches!(tab, KindTab::All | KindTab::Skills))
            && (self.tiers.is_empty() || self.tiers.contains(&Tier::Local))
            && (self.kinds.is_empty() || self.kinds.contains(&Kind::Pack))
            && self.category.is_none()
            && !self.verified_only;
        if !shown {
            return Vec::new();
        }
        let listed: BTreeSet<&str> = listings
            .iter()
            .filter(|listing| listing.kind == Kind::Pack)
            .map(|listing| listing.name.as_str())
            .collect();
        packs
            .iter()
            .filter(|pack| !listed.contains(pack.name.as_str()))
            .filter(|pack| self.finds(&[&pack.name, &pack.title, &pack.description]))
            .collect()
    }

    fn finds(&self, texts: &[&str]) -> bool {
        self.query.is_empty()
            || texts
                .iter()
                .any(|text| text.to_lowercase().contains(&self.query))
    }
}

/// The categories the listings name, each once, for a filter menu: the fixed ones in
/// their order, then any other a list gave, by name.
pub fn categories(listings: &[Listing]) -> Vec<String> {
    let named: BTreeSet<&str> = listings
        .iter()
        .flat_map(|listing| {
            listing
                .categories
                .iter()
                .map(String::as_str)
                .chain([listing.category.as_str()])
        })
        .filter(|category| !category.is_empty())
        .collect();
    let fixed = CATEGORIES
        .iter()
        .filter(|category| named.contains(*category));
    let other = named
        .iter()
        .filter(|category| !CATEGORIES.contains(*category));
    fixed
        .chain(other)
        .map(|category| (*category).to_owned())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listing(name: &str, kind: Kind, tier: Tier, tags: &[&str]) -> Listing {
        Listing {
            name: name.into(),
            description: format!("about {name}"),
            kind,
            tier,
            tags: tags.iter().map(|tag| tag.to_string()).collect(),
            ..Listing::default()
        }
    }

    fn pack(name: &str, title: &str) -> SkillPack {
        SkillPack {
            name: name.into(),
            title: title.into(),
            description: String::new(),
            builtin: false,
            enabled: true,
            skills: Vec::new(),
            official: false,
        }
    }

    #[test]
    fn a_search_finds_tags_and_pack_titles_in_every_client() {
        let listings = [
            listing("lint", Kind::Skill, Tier::Official, &["Rust"]),
            listing("docs", Kind::Pack, Tier::Verified, &[]),
            listing("deploy", Kind::Plugin, Tier::Official, &[]),
        ];
        let packs = [pack("docs", "Docs"), pack("mine", "Rust helpers")];
        let filter = StoreFilter::new(Some(Scope::Skills), "  RUST ", &[], &[], None);
        let names: Vec<&str> = filter
            .visible(&listings)
            .iter()
            .map(|l| l.name.as_str())
            .collect();
        assert_eq!(names, ["lint"]);
        let local: Vec<&str> = filter
            .local_packs(&packs, &listings)
            .iter()
            .map(|p| p.name.as_str())
            .collect();
        assert_eq!(
            local,
            ["mine"],
            "a listed pack is not local; the title matches"
        );
        assert!(!filter.browsing(Order::Trust));
        assert!(StoreFilter::default().browsing(Order::Trust));
        assert!(!StoreFilter::default().browsing(Order::Newest));
    }

    #[test]
    fn local_packs_hide_behind_any_filter_that_leaves_them_out() {
        let packs = [pack("mine", "")];
        let tiers = [Tier::Official];
        let kinds = [Kind::Skill];
        for filter in [
            StoreFilter::new(Some(Scope::Plugins), "", &[], &[], None),
            StoreFilter::new(None, "", &tiers, &[], None),
            StoreFilter::new(None, "", &[], &kinds, None),
            StoreFilter::new(None, "", &[], &[], Some("coding")),
        ] {
            assert!(filter.local_packs(&packs, &[]).is_empty(), "{filter:?}");
        }
        let all = StoreFilter::new(None, "", &[Tier::Local], &[Kind::Pack], None);
        assert_eq!(all.local_packs(&packs, &[]).len(), 1);
    }

    #[test]
    fn tiers_and_kinds_keep_only_what_is_chosen() {
        let listings = [
            listing("a", Kind::Skill, Tier::Official, &[]),
            listing("b", Kind::Skill, Tier::Community, &[]),
            listing("c", Kind::Agent, Tier::Official, &[]),
        ];
        let names = |filter: StoreFilter| -> Vec<String> {
            filter
                .visible(&listings)
                .iter()
                .map(|l| l.name.clone())
                .collect()
        };
        assert_eq!(names(StoreFilter::default()), ["a", "b", "c"]);
        let official = [Tier::Official];
        assert_eq!(
            names(StoreFilter::new(None, "", &official, &[], None)),
            ["a", "c"]
        );
        let agents = [Kind::Agent];
        assert_eq!(names(StoreFilter::new(None, "", &[], &agents, None)), ["c"]);
        assert_eq!(
            names(StoreFilter::new(None, "", &official, &[Kind::Skill], None)),
            ["a"]
        );
        assert_eq!(
            names(StoreFilter::new(Some(Scope::Agents), "", &[], &[], None)),
            ["c"]
        );
        assert!(StoreFilter::new(None, "  ", &[], &[], None).browsing(Order::Trust));
    }

    #[test]
    fn the_connectors_shelf_holds_connectors_and_plugins_that_bring_a_server() {
        use crate::plugin::{Connector, ConnectorState, Runs};
        let server = |name: &str, kind: Kind| Listing {
            connectors: vec![Connector {
                name: name.into(),
                runs: Runs::Url("https://mcp.example.com/mcp".into()),
                state: ConnectorState::NotAdded,
            }],
            ..listing(name, kind, Tier::Verified, &[])
        };
        let listings = [
            server("tracker", Kind::Connector),
            server("bot", Kind::Plugin),
            listing("plain", Kind::Plugin, Tier::Official, &[]),
            listing("notes", Kind::Skill, Tier::Official, &[]),
        ];
        let names = |filter: StoreFilter| -> Vec<String> {
            filter
                .visible(&listings)
                .iter()
                .map(|l| l.name.clone())
                .collect()
        };
        let connectors = Some(Scope::Connectors);
        assert_eq!(
            names(StoreFilter::new(connectors, "", &[], &[], None)),
            ["tracker", "bot"]
        );
        assert_eq!(
            names(StoreFilter::new(
                connectors,
                "",
                &[],
                &[Kind::Connector],
                None
            )),
            ["tracker"]
        );
        assert_eq!(
            names(StoreFilter::new(Some(Scope::Plugins), "", &[], &[], None)),
            ["bot", "plain"]
        );
    }

    #[test]
    fn a_category_the_switches_and_a_search_by_author_or_category_narrow_the_list() {
        let mut compact = listing("compact", Kind::Plugin, Tier::Verified, &[]);
        compact.category = "interface".into();
        compact.author = "fuad00".into();
        compact.installed = Some("1.0.0".into());
        let mut odd = listing("odd", Kind::Skill, Tier::Community, &[]);
        odd.category = "robotics".into();
        odd.incompatible = Some(crate::plugin::Incompatibility::NeedsUpdate);
        let listings = [compact, odd];
        let names = |filter: StoreFilter| -> Vec<String> {
            filter
                .visible(&listings)
                .iter()
                .map(|l| l.name.clone())
                .collect()
        };
        assert_eq!(
            names(StoreFilter::new(None, "", &[], &[], Some("other"))),
            ["odd"]
        );
        assert_eq!(
            names(StoreFilter::new(None, "", &[], &[], Some("interface"))),
            ["compact"]
        );
        assert_eq!(
            names(StoreFilter::new(None, "FUAD", &[], &[], None)),
            ["compact"]
        );
        assert_eq!(
            names(StoreFilter::new(None, "interfaces", &[], &[], None)),
            ["compact"]
        );
        assert_eq!(
            names(StoreFilter::new(None, "robot", &[], &[], None)),
            ["odd"]
        );
        let switched = |verified, installed, compatible| {
            names(StoreFilter::default().switches(verified, installed, compatible))
        };
        assert_eq!(switched(true, false, false), ["compact"]);
        assert_eq!(switched(false, true, false), ["compact"]);
        assert_eq!(switched(false, false, true), ["compact"]);
        assert_eq!(names(StoreFilter::default().tab(KindTab::Skills)), ["odd"]);
        assert!(
            !StoreFilter::default()
                .switches(true, false, false)
                .browsing(Order::Trust)
        );
    }

    #[test]
    fn categories_list_the_fixed_ones_in_order_then_others_by_name() {
        let filed = |category: &str, more: &[&str]| Listing {
            category: category.into(),
            categories: more.iter().map(|c| c.to_string()).collect(),
            ..Listing::default()
        };
        let listings = [
            filed("security", &["zines", "coding"]),
            filed("", &["art"]),
            filed("coding", &[]),
            filed("", &[""]),
        ];
        assert_eq!(
            categories(&listings),
            ["coding", "security", "art", "zines"]
        );
        assert!(categories(&[]).is_empty());
    }
}
