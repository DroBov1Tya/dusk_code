use super::*;
use crate::app::{Choice, Confirm, PackPage, choices};
use dusk_protocol::plugin::{KindTab, Sort};
use dusk_protocol::{
    catalog::PackSkill,
    plugin::{Client, Os, SourceFailure},
};
use ratatui::{Terminal, backend::TestBackend, widgets::Paragraph};

fn listing(name: &str) -> Listing {
    Listing {
        name: name.into(),
        version: "1.0.0".into(),
        description: format!("{name} does a thing"),
        source: "official".into(),
        ..Listing::default()
    }
}

fn store() -> Vec<Listing> {
    let mut notes = listing("notes");
    notes.clients = vec![Client::Gui, Client::Tui];
    notes.permissions = vec!["reach https://api.example.com".into()];
    let mut weather = listing("weather");
    weather.installed = Some("0.9.0".into());
    weather.update = Some("1.0.0".into());
    let mut screen = listing("screen");
    screen.platforms = vec![Os::Windows];
    screen.unfit = Some("only for windows".into());
    // A store text must not steer the terminal.
    screen.description = "grabs\x1b[2J the screen".into();
    let mut mirror = listing("mirror-notes");
    mirror.tier = Tier::Verified;
    mirror.source = "dusk-mirror".into();
    mirror.clash = true;
    vec![notes, weather, screen, mirror]
}

fn packs() -> Vec<SkillPack> {
    vec![SkillPack {
        name: "duskcode".into(),
        title: String::new(),
        description: String::new(),
        builtin: true,
        enabled: true,
        skills: vec![
            PackSkill {
                name: "duskcode".into(),
                enabled: true,
            },
            PackSkill {
                name: "token-thrift".into(),
                enabled: false,
            },
        ],
        official: true,
    }]
}

fn render(view: &Workshop) -> String {
    render_at(view, 70, 60)
}

/// The panel drawn at `width` columns, the way the frame does: the lines are fitted to the
/// width and the screen is that wide, so what overflows would show as cut text.
fn render_at(view: &Workshop, width: u16, rows: u16) -> String {
    let (lines, _, _) = workshop(view, width as usize);
    let lines = super::super::frame::fit(lines, width as usize + 2);
    let mut terminal = Terminal::new(TestBackend::new(width + 2, rows)).expect("test terminal");
    terminal
        .draw(|frame| frame.render_widget(Paragraph::new(lines), frame.area()))
        .expect("draw");
    let buffer = terminal.backend().buffer();
    (0..buffer.area.height)
        .map(|y| {
            (0..buffer.area.width)
                .map(|x| buffer[(x, y)].symbol())
                .collect::<String>()
                .trim_end()
                .to_owned()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn list_shows_sections_marks_state_and_unfit_reason() {
    let mut view = Workshop {
        listings: Some(store()),
        packs: Some(packs()),
        failed: vec![SourceFailure {
            source: "old-mirror".into(),
            error: "unsigned".into(),
        }],
        ..Workshop::default()
    };
    let screen = render(&view);
    // Nothing is filed and nothing counted: what is here, then Other.
    assert!(screen.contains("Your plugins  2"), "{screen}");
    assert!(screen.contains("Other  4"), "{screen}");
    assert!(screen.contains("Show all 4 \u{2192}"), "{screen}");
    assert!(screen.contains("\u{2713} notes 1.0.0"), "{screen}");
    assert!(screen.contains("Included \u{00B7} pack"), "{screen}");
    assert!(screen.contains("1 of 2 skills on"), "{screen}");
    // Other whole.
    view.open(Section::Filed(dusk_protocol::plugin::Filed::Other));
    let screen = render(&view);
    assert!(screen.contains("\u{2713} mirror-notes 1.0.0"), "{screen}");
    assert!(!screen.contains("Official"), "{screen}");
    // Stars stay off the rows: an official listing carries none.
    assert!(!screen.contains('\u{2605}'), "{screen}");
    assert!(screen.contains("for gui, tui"), "{screen}");
    assert!(screen.contains("update to 1.0.0"), "{screen}");
    assert!(screen.contains("unfit"), "{screen}");
    assert!(
        screen.contains("cannot install here: only for windows"),
        "{screen}"
    );
    assert!(
        screen.contains("another source offers the same name"),
        "{screen}"
    );
    assert!(
        screen.contains("old-mirror could not be read: unsigned"),
        "{screen}"
    );
    assert!(screen.contains("grabs [2J the screen"), "{screen}");
    assert!(!screen.contains('\x1b'));
}

#[test]
fn a_listing_for_other_clients_is_left_out() {
    let mut desktop = listing("desktop-only");
    desktop.clients = vec![Client::Gui];
    let mut interface = listing("compact");
    interface.interface = Some("Compact".into());
    let view = Workshop {
        listings: Some(vec![desktop, interface, listing("everywhere")]),
        ..Workshop::default()
    };
    let screen = render(&view);
    assert!(screen.contains("everywhere"), "{screen}");
    assert!(!screen.contains("desktop-only"), "{screen}");
    assert!(!screen.contains("compact"), "{screen}");
    assert!(!view.tabs().contains(&KindTab::Interfaces));
}

/// What is installed reads off when it is switched off, Ctrl+E asks to switch it, and a
/// click picks a row the frame drew.
#[test]
fn installed_things_switch_and_rows_take_clicks() {
    use crate::app::{Action, Item};
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    let mut github = listing("github");
    github.kind = Kind::Connector;
    github.installed = Some("1.0.0".into());
    github.description = "Issues, pull requests and code search".into();
    github.connectors = vec![dusk_protocol::plugin::Connector {
        name: "github".into(),
        runs: dusk_protocol::plugin::Runs::Url("https://api.githubcopilot.com/mcp/".into()),
        state: dusk_protocol::plugin::ConnectorState::Added,
    }];
    let mut reviewer = listing("reviewer");
    reviewer.kind = Kind::Agent;
    reviewer.installed = Some("1.0.0".into());
    let mut telegram = listing("telegram");
    telegram.clients = vec![Client::Gui, Client::Tui, Client::Web];
    let view = Workshop {
        listings: Some(vec![github, reviewer, telegram, listing("notes")]),
        on: vec![
            (Item::Connector("github".into()), true),
            (Item::Agent("reviewer".into()), false),
        ],
        ..Workshop::default()
    };
    let screen = render_at(&view, 76, 40);
    assert!(screen.contains("[mcp]"), "{screen}");
    assert!(screen.contains("installed"), "{screen}");
    assert!(screen.contains("[agent]   off"), "{screen}");
    assert!(screen.contains("ctrl+e switches"), "{screen}");
    assert!(screen.contains(" Connectors "), "{screen}");

    let mut app = crate::app::test_app();
    app.panel = Some(crate::app::Panel::Workshop(Box::new(view)));
    let rows = match &app.panel {
        Some(crate::app::Panel::Workshop(view)) => view.shown().len(),
        _ => 0,
    };
    let reviewer_at = (0..rows)
        .find(|index| match &app.panel {
            Some(crate::app::Panel::Workshop(view)) => {
                matches!(view.shown()[*index], Row::Listing(l) if l.name == "reviewer")
            }
            _ => false,
        })
        .expect("reviewer is shown");
    if let Some(crate::app::Panel::Workshop(view)) = &mut app.panel {
        view.selected = reviewer_at;
    }
    let ctrl_e = KeyEvent::new(KeyCode::Char('e'), KeyModifiers::CONTROL);
    assert!(matches!(
        app.handle(crossterm::event::Event::Key(ctrl_e)),
        Action::WorkshopSwitch(Item::Agent(name), true) if name == "reviewer"
    ));
    // Drawn, the rows take clicks: one picks a row, the next on it opens it.
    let mut terminal = Terminal::new(TestBackend::new(100, 40)).expect("test terminal");
    terminal
        .draw(|frame| crate::ui::draw(frame, &mut app))
        .expect("draw");
    let Some(crate::app::Panel::Workshop(view)) = &app.panel else {
        panic!("the Workshop is open");
    };
    let (y, index) = *view
        .hits
        .iter()
        .find(|(_, index)| *index != reviewer_at)
        .expect("a row was drawn");
    let click = crossterm::event::Event::Mouse(crossterm::event::MouseEvent {
        kind: crossterm::event::MouseEventKind::Down(crossterm::event::MouseButton::Left),
        column: 10,
        row: y,
        modifiers: KeyModifiers::NONE,
    });
    app.handle(click);
    assert!(
        matches!(&app.panel, Some(crate::app::Panel::Workshop(view)) if view.selected == index)
    );
}

#[test]
fn loading_and_filter() {
    let mut view = Workshop::default();
    assert!(render(&view).contains("Loading the store"));
    view.listings = Some(store());
    view.filter = "weath".into();
    let screen = render(&view);
    assert!(screen.contains("weather"), "{screen}");
    assert!(!screen.contains("notes 1.0.0"), "{screen}");
}

#[test]
fn pack_page_lists_skills_with_switches() {
    let view = Workshop {
        listings: Some(store()),
        packs: Some(packs()),
        pack: Some(PackPage {
            name: "duskcode".into(),
            selected: 0,
        }),
        ..Workshop::default()
    };
    let screen = render(&view);
    assert!(screen.contains("Built-in"), "{screen}");
    assert!(screen.contains("the pack"), "{screen}");
    assert!(screen.contains("token-thrift"), "{screen}");
    assert!(screen.contains("off"), "{screen}");
}

#[test]
fn confirm_lists_permissions_source_and_the_terminal_note() {
    let [mut notes, weather, screen, mirror] = <[Listing; 4]>::try_from(store()).expect("four");
    notes.clients = vec![Client::Gui];
    let view = Workshop {
        confirm: Some(Confirm {
            listing: notes,
            focus: 0,
            review: None,
        }),
        ..Workshop::default()
    };
    let text = render(&view);
    assert!(text.contains("Install notes 1.0.0?"), "{text}");
    assert!(
        text.contains("From Dusk Code Workshop (\u{2713} Verified)"),
        "{text}"
    );
    assert!(!text.contains("Official"), "{text}");
    assert!(text.contains("reach https://api.example.com"), "{text}");
    assert!(
        text.contains("Its panels do not show in the terminal."),
        "{text}"
    );
    assert!(
        text.contains("Install") && text.contains("Cancel"),
        "{text}"
    );

    let view = Workshop {
        confirm: Some(Confirm {
            listing: mirror,
            focus: 0,
            review: None,
        }),
        ..Workshop::default()
    };
    let text = render(&view);
    assert!(
        text.contains("From dusk-mirror (\u{2713} Verified)"),
        "{text}"
    );
    assert!(
        text.contains("Another source offers the same name"),
        "{text}"
    );

    let view = Workshop {
        confirm: Some(Confirm {
            listing: weather.clone(),
            focus: 0,
            review: None,
        }),
        ..Workshop::default()
    };
    let text = render(&view);
    assert!(
        text.contains("Update weather from 0.9.0 to 1.0.0?"),
        "{text}"
    );
    assert!(
        text.contains("It asks for nothing beyond its own folder."),
        "{text}"
    );
    assert!(!text.contains("do not show in the terminal"), "{text}");

    assert_eq!(
        choices(&weather),
        [Choice::Update, Choice::Remove, Choice::Cancel]
    );
    assert_eq!(choices(&screen), [Choice::Cancel]);
}

fn of_kind(name: &str, kind: Kind) -> Listing {
    Listing {
        kind,
        ..listing(name)
    }
}

fn kinds() -> Vec<Listing> {
    let mut installed = of_kind("zeta", Kind::Plugin);
    installed.installed = Some("1.0.0".into());
    vec![
        of_kind("alpha", Kind::Plugin),
        of_kind("beta", Kind::Skill),
        of_kind("gamma", Kind::Pack),
        of_kind("delta", Kind::Agent),
        installed,
    ]
}

#[test]
fn kind_is_in_brackets_at_the_right_of_the_name() {
    let mut view = Workshop {
        listings: Some(kinds()),
        ..Workshop::default()
    };
    view.open(Section::Filed(dusk_protocol::plugin::Filed::Other));
    for width in [60, 80, 100, 140] {
        let screen = render_at(&view, width, 40);
        for (name, tag) in [
            ("alpha", "[plugin]"),
            ("beta", "[skill]"),
            ("gamma", "[pack]"),
            ("delta", "[agent]"),
        ] {
            let row = screen
                .lines()
                .find(|line| line.contains(&format!("{name} 1.0.0")))
                .unwrap_or_else(|| panic!("no row for {name}\n{screen}"));
            assert!(row.contains(tag), "{width}: {row}");
        }
        let row = screen
            .lines()
            .find(|line| line.contains("zeta 1.0.0"))
            .expect("zeta");
        assert!(row.contains("[plugin]  installed"), "{width}: {row}");
        // The kind is not said twice.
        assert!(!screen.contains("Verified \u{00B7} plugin"), "{screen}");
    }
}

#[test]
fn panel_uses_the_width_up_to_one_hundred() {
    let mut long = listing("wide");
    long.description = "word ".repeat(40);
    let view = Workshop {
        listings: Some(vec![long]),
        ..Workshop::default()
    };
    let widest = |width: u16| {
        render_at(&view, width, 40)
            .lines()
            .map(|line| line.chars().count())
            .max()
            .unwrap_or(0)
    };
    assert!(widest(60) <= 62);
    assert!(widest(80) <= 82);
    assert!(widest(100) <= 102);
    assert!(widest(100) > 90, "the text wraps at 100, not at 70");
    // Wider than 100 changes nothing in how the text wraps.
    assert!(widest(140) <= 142);
    assert_eq!(
        render_at(&view, 140, 40).lines().next(),
        render_at(&view, 100, 40).lines().next()
    );
    let screen = render_at(&view, 100, 40);
    let rows: Vec<_> = screen
        .lines()
        .filter(|line| line.contains("word"))
        .collect();
    assert!(
        rows.iter().all(|line| line.chars().count() <= 102),
        "{screen}"
    );
}

#[test]
fn long_wide_name_is_clipped_and_keeps_the_kind_and_state() {
    let mut wide = listing(&"\u{65E5}\u{672C}\u{8A9E}".repeat(30));
    wide.kind = Kind::Plugin;
    wide.installed = Some("1.0.0".into());
    wide.description = "\u{8AAC}\u{660E}".repeat(80);
    let view = Workshop {
        listings: Some(vec![wide]),
        ..Workshop::default()
    };
    for width in [60u16, 80, 100, 140] {
        let screen = render_at(&view, width, 40);
        let row = screen
            .lines()
            .find(|line| line.contains("[plugin]"))
            .unwrap_or_else(|| panic!("{width}\n{screen}"));
        assert!(row.contains("installed"), "{width}: {row}");
        assert!(row.contains(ELLIPSIS), "{width}: {row}");
    }
}

#[test]
fn hostile_name_has_no_escape_at_any_width() {
    let mut hostile = listing("x");
    hostile.name = "evil\x1b[2J\x1b]0;pwned\x07\u{202E}gnp.exe\u{2066}".into();
    hostile.description = "go\x1b[31m\u{202E}red\u{2069}\u{9b}".into();
    hostile.category = "c\x1bat".into();
    let mut view = Workshop {
        listings: Some(vec![hostile]),
        ..Workshop::default()
    };
    // Its category, filed under Other, opened whole.
    view.step_category(true);
    for width in [60u16, 80, 100, 140] {
        let screen = render_at(&view, width, 40);
        assert!(screen.contains("evil"), "{screen}");
        for bad in ['\x1b', '\x07', '\u{9b}'] {
            assert!(!screen.contains(bad), "{width}: {bad:?}");
        }
        assert!(!screen.contains("\u{202E}"), "{width}: bidi override");
        assert!(!screen.contains("\u{2066}") && !screen.contains("\u{2069}"));
    }
}

/// A mirror's stars are its repository's: off the row, and in its window only with the
/// repository named.
#[test]
fn a_mirror_s_stars_show_in_its_window_with_their_repository() {
    let mut friends = listing("friends-notes");
    friends.tier = Tier::Community;
    friends.source = "friends".into();
    friends.repo_stars = Some(dusk_protocol::plugin::RepoStars {
        repo: "someone/notes".into(),
        stars: 122,
    });
    let view = Workshop {
        listings: Some(vec![friends.clone()]),
        ..Workshop::default()
    };
    let row = render_at(&view, 100, 60);
    assert!(!row.contains("122"), "{row}");
    let view = Workshop {
        confirm: Some(Confirm {
            listing: friends,
            focus: 0,
            review: None,
        }),
        ..Workshop::default()
    };
    let text = render(&view);
    assert!(text.contains("122 GitHub stars of someone/notes"), "{text}");
}

#[test]
fn an_incompatible_listing_says_why_and_offers_no_install() {
    use dusk_protocol::plugin::Incompatibility;
    let mut theme = listing("theme");
    theme.incompatible = Some(Incompatibility::Outdated);
    theme.unfit = Some(Incompatibility::Outdated.text().into());
    let view = Workshop {
        listings: Some(vec![theme.clone()]),
        ..Workshop::default()
    };
    let screen = render_at(&view, 100, 30);
    assert!(screen.contains("not compatible"), "{screen}");
    assert!(screen.contains("This plugin is outdated."), "{screen}");
    assert!(!screen.contains("cannot install here"), "{screen}");
    assert_eq!(choices(&theme), [Choice::Cancel]);
    // Installed, with a newer version this duskcode cannot read: no update.
    theme.installed = Some("0.9.0".into());
    assert_eq!(choices(&theme), [Choice::Remove, Choice::Cancel]);
}

fn filed(name: &str, category: &str) -> Listing {
    Listing {
        category: category.into(),
        ..listing(name)
    }
}

/// A store with what is installed, counted, new and filed under two categories.
fn shelves() -> Vec<Listing> {
    let mut listings: Vec<Listing> = (1..=6)
        .map(|at| {
            let mut mine = filed(&format!("mine{at}"), "coding");
            mine.installed = Some("1.0.0".into());
            mine
        })
        .collect();
    let mut popular = filed("popular", "cloud");
    popular.installs = Some(900);
    popular.tier = Tier::Community;
    let mut fresh = filed("fresh", "coding");
    fresh.created = Some("2026-12-01T00:00:00Z".into());
    fresh.author = "someone".into();
    let mut lint = filed("lint", "coding");
    lint.kind = Kind::Skill;
    listings.extend([popular, fresh, lint]);
    listings
}

/// With nothing narrowing it, the list is the landing's sections, a few rows each with a
/// way into the whole; a category of the rail opens whole, and Esc's way back keeps the
/// place on the landing.
#[test]
fn the_landing_groups_sections_and_a_category_opens_whole() {
    let mut view = Workshop {
        listings: Some(shelves()),
        ..Workshop::default()
    };
    let screen = render_at(&view, 80, 80);
    let at = |text: &str| {
        screen
            .find(text)
            .unwrap_or_else(|| panic!("no {text:?}\n{screen}"))
    };
    assert!(at("Your plugins  6") < at("Most used  1"));
    assert!(at("Most used  1") < at("New  1"));
    assert!(at("New  1") < at("Coding  8"));
    assert!(at("Coding  8") < at("Cloud and data  1"));
    // What is yours past the first four, by name, then the way to all of it.
    assert!(screen.contains("mine5 and mine6"), "{screen}");
    assert!(screen.contains("Show all 6 \u{2192}"), "{screen}");
    assert!(screen.contains("Show all 8 \u{2192}"), "{screen}");
    // The tabs that hold something, the rail with its counts, the order and switches.
    assert!(screen.contains("  All   Plugins   Skills"), "{screen}");
    assert!(!screen.contains("Agents"), "{screen}");
    assert!(
        screen.contains("All 9   Coding 8   Cloud and data 1"),
        "{screen}"
    );
    assert!(screen.contains("sort: Verified first"), "{screen}");
    assert!(screen.contains("verified only"), "{screen}");
    assert!(screen.contains("by someone"), "{screen}");
    assert!(!screen.contains("\u{2190} Workshop"), "{screen}");

    // The fourth row is chosen, then Coding opens whole and the landing keeps its place.
    view.selected = 3;
    view.step_category(true);
    assert_eq!(view.shown().len(), 8);
    let coding = render_at(&view, 80, 80);
    assert!(coding.contains("\u{2190} Workshop (esc)"), "{coding}");
    assert!(coding.contains("Coding  8"), "{coding}");
    assert!(
        coding.contains("Writing, reviewing and testing code."),
        "{coding}"
    );
    assert!(!coding.contains("popular"), "{coding}");
    assert!(!coding.contains("Show all"), "{coding}");
    view.next_sort();
    assert_eq!(view.sort, Sort::Installs);
    view.close_section();
    assert!(view.landing());
    assert_eq!(view.selected, 3);

    // A "Show all" opens its section in its own order; a tab keeps to its kind.
    view.open(Section::MostUsed);
    assert_eq!(view.sort, Sort::Installs);
    view.close_section();
    view.step_tab(true);
    assert_eq!(view.tab, KindTab::Plugins);
    view.step_tab(true);
    assert_eq!(view.tab, KindTab::Skills);
    let skills = render_at(&view, 80, 60);
    assert!(skills.contains("lint"), "{skills}");
    assert!(!skills.contains("mine1"), "{skills}");
}

/// Official and Verified read the same, one check mark; the official source is the
/// Workshop by name, and the box shows the categories.
#[test]
fn official_listings_read_verified_everywhere() {
    let mut official = filed("notes", "coding");
    official.categories = vec!["productivity".into()];
    let mut verified = listing("mirror");
    verified.tier = Tier::Verified;
    let view = Workshop {
        listings: Some(vec![official.clone(), verified]),
        ..Workshop::default()
    };
    let screen = render(&view);
    assert!(!screen.contains("Official"), "{screen}");
    assert!(screen.contains("\u{2713} notes"), "{screen}");
    assert!(screen.contains("\u{2713} mirror"), "{screen}");
    assert!(screen.contains("Verified \u{00B7} Coding"), "{screen}");
    let view = Workshop {
        confirm: Some(Confirm {
            listing: official,
            focus: 0,
            review: None,
        }),
        ..Workshop::default()
    };
    let text = render(&view);
    assert!(
        text.contains("From Dusk Code Workshop (\u{2713} Verified)"),
        "{text}"
    );
    assert!(
        text.contains("Categories:  Coding   Productivity"),
        "{text}"
    );
}

/// A search finds a listing by its author or its category, under the tab and switches,
/// in the chosen order; nothing found says how to clear it.
#[test]
fn a_search_finds_author_and_category_and_says_how_to_clear() {
    let mut view = Workshop {
        listings: Some(shelves()),
        ..Workshop::default()
    };
    for c in "SOMEONE".chars() {
        view.type_char(c);
    }
    let found: Vec<&str> = view
        .shown()
        .iter()
        .filter_map(|row| match row {
            Row::Listing(listing) => Some(listing.name.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(found, ["fresh"]);
    assert!(render(&view).contains("Search  1"));
    view.filter = "cloud and".into();
    assert_eq!(view.shown().len(), 1);
    view.flip(crate::app::FilterSwitch::Verified);
    let screen = render(&view);
    assert!(screen.contains("Nothing matches"), "{screen}");
    assert!(
        screen.contains("esc clears the search and filters"),
        "{screen}"
    );
    view.clear_all();
    assert!(view.landing() && !view.switched());
}
