//! The Workshop: the store's listings and the skill packs here, narrowed by what is
//! typed, a pack's page with its switches, and the box that asks before a listing is
//! installed, updated or removed. The store is read once for every kind in the core's
//! order; the tab, category, search, switches and sort narrow and order it here.
//! A listing's files, opened from it, are in `contents`. What is installed can be switched
//! on and off here, as Customize does in the desktop app.

mod contents;

pub use contents::ContentsView;

use dusk_protocol::{
    catalog::SkillPack,
    plugin::{
        Client, Filed, Kind, KindTab, Listing, Review, Section, Sort, SourceFailure, StoreFilter,
        Tier, rail,
    },
};

#[derive(Default)]
pub struct Workshop {
    /// `None` until the core has read the store.
    pub listings: Option<Vec<Listing>>,
    /// The sources the last read could not reach.
    pub failed: Vec<SourceFailure>,
    /// The skill packs here, with their switches.
    pub packs: Option<Vec<SkillPack>>,
    /// The kind tab in view.
    pub tab: KindTab,
    /// The section shown whole, a category's among them; `None` on the landing.
    pub open: Option<Section>,
    /// The order of an open section or a search.
    pub sort: Sort,
    pub verified_only: bool,
    pub installed_only: bool,
    pub compatible_only: bool,
    /// Typed text; a search by name, description, author, tags and category.
    pub filter: String,
    /// Among the rows `shown` returns.
    pub selected: usize,
    /// The landing's selection while a section or a search is open, for Esc.
    pub landing_selected: usize,
    /// The pack whose page is open.
    pub pack: Option<PackPage>,
    pub confirm: Option<Confirm>,
    /// What the last load, install, update or removal is doing or did.
    pub step: Option<Step>,
    /// Whether each installed plugin, connector, skill and agent is on, read with the
    /// store; a pack's switches are in `packs`.
    pub on: Vec<(Item, bool)>,
    /// Opened from `/plugins`, so Esc goes back there; else Esc closes it.
    pub from_plugins: bool,
    /// Where each row of `shown` was drawn: its screen row and its index, for clicks.
    pub hits: Vec<(u16, usize)>,
}

/// An installed thing with a switch of its own, by the name the core switches it by.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Item {
    Plugin(String),
    Connector(String),
    Skill(String),
    Agent(String),
}

impl Item {
    /// What switches an installed `listing`; none for a pack, whose page has its switches.
    pub fn of(listing: &Listing) -> Option<Self> {
        let name = listing.name.clone();
        listing.installed.as_ref()?;
        match listing.kind {
            Kind::Plugin => Some(Self::Plugin(name)),
            Kind::Connector => Some(Self::Connector(name)),
            Kind::Skill => Some(Self::Skill(name)),
            Kind::Agent => Some(Self::Agent(name)),
            Kind::Pack => None,
        }
    }
}

pub struct PackPage {
    pub name: String,
    /// Row 0 is the pack's own switch, then its skills.
    pub selected: usize,
}

pub enum Step {
    Working(String),
    Done(String),
    Failed(String),
}

/// The question about one listing, with the button in focus.
pub struct Confirm {
    pub listing: Listing,
    pub focus: usize,
    /// For an Unverified listing: the files an install would write, read before the yes.
    pub review: Option<Reviewed>,
}

/// What the core read of an Unverified listing's files, or why it could not.
pub enum Reviewed {
    Reading,
    Read(Box<Review>),
    Failed(String),
}

impl Confirm {
    /// The hash an install names: the files shown, when they were read and may be
    /// installed. `None` for any other tier, which needs none.
    pub fn agreed(&self) -> Option<Option<String>> {
        if !reviewed_first(&self.listing) {
            return Some(None);
        }
        match &self.review {
            Some(Reviewed::Read(review)) if review.refused.is_none() => {
                Some(Some(review.package_sha256.clone()))
            }
            _ => None,
        }
    }
}

/// Whether the files of `listing` are read and shown before the yes: an Unverified
/// one's, since nobody signed its list. A connector has no files; its address is in the
/// yes itself.
pub fn reviewed_first(listing: &Listing) -> bool {
    listing.tier == Tier::Unverified && listing.kind != dusk_protocol::plugin::Kind::Connector
}

/// A row of the list: a listing of the store, a pack here that no source lists, or the
/// "Show all" of a landing's section.
#[derive(Clone, Copy)]
pub enum Row<'a> {
    Listing(&'a Listing),
    Pack(&'a SkillPack),
    More(Section),
}

impl<'a> Row<'a> {
    fn name(&self) -> &'a str {
        match self {
            Self::Listing(listing) => &listing.name,
            Self::Pack(pack) => &pack.name,
            Self::More(_) => "",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Choice {
    Install,
    Update,
    Remove,
    Cancel,
}

impl Choice {
    pub fn label(self) -> &'static str {
        match self {
            Self::Install => "Install",
            Self::Update => "Update",
            Self::Remove => "Remove",
            Self::Cancel => "Cancel",
        }
    }
}

/// What the box offers for `listing`: installing only where it fits, updating only when
/// the source has a newer version, removing only what the store installed, Cancel last.
pub fn choices(listing: &Listing) -> Vec<Choice> {
    let mut choices = Vec::new();
    if listing.unfit.is_none() {
        match (&listing.installed, &listing.update) {
            (None, _) => choices.push(Choice::Install),
            (Some(_), Some(_)) => choices.push(Choice::Update),
            (Some(_), None) => {}
        }
    }
    if listing.installed.is_some() {
        choices.push(Choice::Remove);
    }
    choices.push(Choice::Cancel);
    choices
}

/// The order a section opens in: its own.
pub fn own_sort(section: Section) -> Sort {
    match section {
        Section::MostUsed => Sort::Installs,
        Section::New => Sort::Newest,
        Section::Updated => Sort::Updated,
        Section::Yours | Section::Filed(_) => Sort::Trust,
    }
}

/// How many rows of a section the landing shows before its "Show all".
pub fn landing_rows(section: Section) -> usize {
    match section {
        Section::Yours => 4,
        _ => 3,
    }
}

/// A run of rows under one heading: a section of the landing, or the whole of a section
/// or a search.
pub struct Group<'a> {
    /// `None` for a search over every category.
    pub section: Option<Section>,
    /// How many it holds, the ones not drawn included.
    pub count: usize,
    pub rows: Vec<Row<'a>>,
    /// The names past the rows drawn, for the landing's "and N more" line of what is yours.
    pub hidden: Vec<&'a str>,
}

impl Workshop {
    /// Nothing narrows the list to a section or a search: the grouped landing.
    pub fn landing(&self) -> bool {
        self.open.is_none() && self.filter.trim().is_empty()
    }

    /// The tab, the switches, the search and the category of the open section.
    pub fn store_filter(&self) -> StoreFilter<'static> {
        let category = match self.open {
            Some(Section::Filed(filed)) => Some(filed.key()),
            _ => None,
        };
        StoreFilter::new(None, &self.filter, &[], &[], category)
            .client(Client::Tui)
            .tab(self.tab)
            .switches(
                self.verified_only,
                self.installed_only,
                self.compatible_only,
            )
    }

    /// The kind tabs that hold something, All first.
    pub fn tabs(&self) -> Vec<KindTab> {
        let listings = self.listings.as_deref().unwrap_or_default();
        let packs = self.packs.as_deref().is_some_and(|packs| !packs.is_empty());
        KindTab::ALL
            .into_iter()
            .filter(|tab| {
                *tab == KindTab::All
                    || listings
                        .iter()
                        .any(|listing| listing.supports(Client::Tui) && tab.holds(listing))
                    || (*tab == KindTab::Skills && packs)
            })
            .collect()
    }

    /// The categories of the rail under the tab, the switches and the search, with how
    /// many each holds.
    pub fn rail(&self) -> Vec<(Filed, usize)> {
        let listings = self.listings.as_deref().unwrap_or_default();
        let mut filter = self.store_filter();
        filter.category = None;
        rail(&filter.visible(listings))
    }

    /// The groups of rows: the landing's sections, a few rows each, or the open section
    /// or search whole, in the chosen order.
    pub fn groups(&self) -> Vec<Group<'_>> {
        let listings = self.listings.as_deref().unwrap_or_default();
        let packs = self.packs.as_deref().unwrap_or_default();
        let filter = self.store_filter();
        let visible = filter.visible(listings);
        let local: Vec<Row> = filter
            .local_packs(packs, listings)
            .into_iter()
            .map(Row::Pack)
            .collect();
        if !self.landing() {
            let mut held = match self.open {
                // In the core's order, so every sort starts from the same one.
                Some(
                    section
                    @ (Section::Yours | Section::MostUsed | Section::New | Section::Updated),
                ) => {
                    let inside = section.holds(&visible);
                    visible
                        .into_iter()
                        .filter(|listing| inside.iter().any(|held| std::ptr::eq(*held, *listing)))
                        .collect()
                }
                _ => visible,
            };
            self.sort.apply(&mut held);
            let mut rows: Vec<Row> = held.into_iter().map(Row::Listing).collect();
            if matches!(self.open, None | Some(Section::Yours)) {
                rows.extend(local);
            }
            return vec![Group {
                section: self.open,
                count: rows.len(),
                rows,
                hidden: Vec::new(),
            }];
        }
        let mut sections = Section::landing(&visible);
        if !local.is_empty()
            && sections
                .first()
                .is_none_or(|(section, _)| *section != Section::Yours)
        {
            sections.insert(0, (Section::Yours, Vec::new()));
        }
        sections
            .into_iter()
            .map(|(section, held)| {
                let mut all: Vec<Row> = held.into_iter().map(Row::Listing).collect();
                if section == Section::Yours {
                    all.extend(local.iter().copied());
                }
                let count = all.len();
                let few = landing_rows(section);
                let hidden = match section {
                    Section::Yours => all.iter().skip(few).map(Row::name).collect(),
                    _ => Vec::new(),
                };
                let mut rows: Vec<Row> = all.into_iter().take(few).collect();
                if count > few {
                    rows.push(Row::More(section));
                }
                Group {
                    section: Some(section),
                    count,
                    rows,
                    hidden,
                }
            })
            .collect()
    }

    /// Every row that can be chosen, in the order drawn.
    pub fn shown(&self) -> Vec<Row<'_>> {
        self.groups()
            .into_iter()
            .flat_map(|group| group.rows)
            .collect()
    }

    /// Whether an installed `listing` is on; none when it has no switch or was not found.
    pub fn is_on(&self, listing: &Listing) -> Option<bool> {
        let item = Item::of(listing)?;
        self.on
            .iter()
            .find(|(known, _)| *known == item)
            .map(|(_, on)| *on)
    }

    /// The row drawn at screen row `y`, if one was.
    pub fn hit(&self, y: u16) -> Option<usize> {
        self.hits
            .iter()
            .find(|(row, _)| *row == y)
            .map(|(_, index)| *index)
    }

    /// The listing of a pack by name, when a source lists it.
    pub fn pack_listing(&self, name: &str) -> Option<&Listing> {
        self.listings
            .iter()
            .flatten()
            .find(|listing| listing.kind == Kind::Pack && listing.name == name)
    }

    /// The pack here by name, with its switches.
    pub fn pack_here(&self, name: &str) -> Option<&SkillPack> {
        self.packs.iter().flatten().find(|pack| pack.name == name)
    }

    /// Keeps the landing's place before a section or a search takes the list.
    fn leave_landing(&mut self) {
        if self.landing() {
            self.landing_selected = self.selected;
        }
    }

    /// Back on the landing where it was left.
    fn back_to_landing(&mut self) {
        self.open = None;
        self.selected = self.landing_selected;
    }

    /// Opens a section whole, in its own order.
    pub fn open(&mut self, section: Section) {
        self.leave_landing();
        self.open = Some(section);
        self.sort = own_sort(section);
        self.selected = 0;
    }

    /// Back from a section to the landing.
    pub fn close_section(&mut self) {
        if self.open.is_some() {
            self.back_to_landing();
        }
    }

    /// A character typed into the search.
    pub fn type_char(&mut self, c: char) {
        self.leave_landing();
        self.filter.push(c);
        self.selected = 0;
    }

    /// The last character of the search taken back.
    pub fn backspace(&mut self) {
        self.filter.pop();
        self.selected = 0;
        if self.landing() {
            self.selected = self.landing_selected;
        }
    }

    /// The search emptied; the section stays open.
    pub fn clear_search(&mut self) {
        self.filter.clear();
        self.selected = 0;
        if self.landing() {
            self.selected = self.landing_selected;
        }
    }

    /// The search, the section and the switches all cleared.
    pub fn clear_all(&mut self) {
        self.filter.clear();
        (
            self.verified_only,
            self.installed_only,
            self.compatible_only,
        ) = (false, false, false);
        self.back_to_landing();
    }

    /// Whether a switch of the filter is on.
    pub fn switched(&self) -> bool {
        self.verified_only || self.installed_only || self.compatible_only
    }

    /// The next kind tab that holds something, or the one before, round; the landing of it.
    pub fn step_tab(&mut self, forward: bool) {
        let tabs = self.tabs();
        let at = tabs.iter().position(|tab| *tab == self.tab).unwrap_or(0);
        let count = tabs.len();
        let next = match forward {
            true => (at + 1) % count,
            false => (at + count - 1) % count,
        };
        self.tab = tabs[next];
        self.open = None;
        self.selected = 0;
        self.landing_selected = 0;
    }

    /// The next category of the rail, or the one before; All is the landing again.
    pub fn step_category(&mut self, forward: bool) {
        let rail: Vec<Filed> = self.rail().into_iter().map(|(filed, _)| filed).collect();
        // Place 0 is All, then the rail.
        let at = match self.open {
            Some(Section::Filed(filed)) => rail
                .iter()
                .position(|each| *each == filed)
                .map_or(0, |at| at + 1),
            _ => 0,
        };
        let count = rail.len() + 1;
        let next = match forward {
            true => (at + 1) % count,
            false => (at + count - 1) % count,
        };
        match next {
            0 => self.back_to_landing(),
            at => self.open(Section::Filed(rail[at - 1])),
        }
    }

    /// The next order of a section or a search, round.
    pub fn next_sort(&mut self) {
        let at = Sort::ALL
            .iter()
            .position(|sort| *sort == self.sort)
            .unwrap_or(0);
        self.sort = Sort::ALL[(at + 1) % Sort::ALL.len()];
        self.selected = 0;
    }

    /// Turns one switch of the filter over.
    pub fn flip(&mut self, switch: FilterSwitch) {
        let on = match switch {
            FilterSwitch::Verified => &mut self.verified_only,
            FilterSwitch::Installed => &mut self.installed_only,
            FilterSwitch::Compatible => &mut self.compatible_only,
        };
        *on = !*on;
        self.selected = 0;
        self.landing_selected = 0;
    }
}

/// The switches of the filter.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FilterSwitch {
    Verified,
    Installed,
    Compatible,
}
