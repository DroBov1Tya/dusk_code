//! The Workshop: the kind tabs, the category rail, the order and the switches over the
//! landing's sections, a section or a search shown whole, a pack's page, and the box that
//! asks before a change. Every text of a listing comes from the network, so it is shown
//! on one line, controls removed. A tier is a glyph, a colour and its word, never colour
//! alone.

mod confirm;
mod pack;

use dusk_protocol::{
    catalog::SkillPack,
    plugin::{Kind, Listing, Section, Tier, category_label, primary},
};
use ratatui::{
    style::{Color, Style},
    text::{Line, Span},
};

use unicode_width::UnicodeWidthStr;

use super::frame::selectable;
use crate::app::{Group, Row, Step, Workshop};
use crate::ui::text::format::one_line;
use crate::ui::windows::{
    theme::{
        ACCENT, DONE, ELLIPSIS, INFO, NEGATIVE, OFF, ON, POSITIVE, RAISED, TEXT_MUTED, TEXT_SOFT,
        WARNING, bold, dim, fg, thought,
    },
    wrap,
};

/// The lines, the line of the selected row, and the first line of each row of `shown`,
/// for clicks; none in the box or on a pack's page.
pub fn workshop(view: &Workshop, width: usize) -> (Vec<Line<'static>>, usize, Vec<usize>) {
    let width = width.clamp(1, 100);
    if let Some(confirm) = &view.confirm {
        return (confirm::confirm_box(confirm, width), 0, Vec::new());
    }
    if let Some(page) = &view.pack {
        let (lines, row) = pack::page(view, page, width);
        return (lines, row, Vec::new());
    }
    let mut lines = paragraph(
        "Plugins, connectors, skills, packs and agents from the duskcode store and its \
         mirrors; the core checks every list and package. Type to search by name, author \
         or category; ctrl+e switches what is installed on or off.",
        dim(),
        width,
    );
    lines.push(Line::default());
    let mut filter = format!(" {}", view.filter);
    filter.push('\u{258F}');
    lines.push(Line::from(Span::styled(
        wrap::clip(&filter, width),
        fg(ACCENT).bg(RAISED),
    )));
    if view.listings.is_some() {
        lines.extend(toolbar(view, width));
    }
    if let Some(step) = &view.step {
        let (text, style) = match step {
            Step::Working(what) => (format!("{what} {ELLIPSIS}"), thought()),
            Step::Done(what) => (what.clone(), fg(POSITIVE)),
            Step::Failed(what) => (what.clone(), fg(NEGATIVE)),
        };
        lines.push(Line::default());
        lines.extend(paragraph(&one_line(&text), style, width));
    }
    for failure in &view.failed {
        let text = format!(
            "{} could not be read: {}",
            one_line(&failure.source),
            one_line(&failure.error)
        );
        lines.extend(paragraph(&text, dim(), width));
    }
    lines.push(Line::default());
    let Some(listings) = &view.listings else {
        let text = match view.step {
            Some(Step::Failed(_)) => " ctrl+r tries again".to_owned(),
            _ => format!(" Loading the store {ELLIPSIS}"),
        };
        lines.push(Line::from(Span::styled(text, thought())));
        return (lines, 0, Vec::new());
    };
    let groups = view.groups();
    if groups.iter().all(|group| group.rows.is_empty()) {
        if listings.is_empty() && view.packs.as_ref().is_none_or(Vec::is_empty) {
            lines.push(Line::from(Span::styled(
                " The store offers nothing yet",
                thought(),
            )));
        } else {
            lines.push(Line::from(Span::styled(" Nothing matches", thought())));
            lines.push(Line::from(Span::styled(
                " esc clears the search and filters",
                dim(),
            )));
        }
        return (lines, 0, Vec::new());
    }
    let mut row = 0;
    let mut index = 0;
    let mut starts = Vec::new();
    for (at, group) in groups.into_iter().enumerate() {
        if at > 0 {
            lines.push(Line::default());
        }
        lines.extend(heading(view, &group, width));
        let more = group.rows.iter().any(|row| matches!(row, Row::More(_)));
        for shown in group.rows {
            let selected = index == view.selected;
            if selected {
                row = lines.len();
            }
            index += 1;
            if let Row::More(_) = shown
                && let Some(names) = and_more(&group.hidden)
            {
                lines.extend(indented(&names, dim(), width));
            }
            starts.push(lines.len());
            lines.extend(match shown {
                Row::Listing(listing) => {
                    listing_rows(listing, view.is_on(listing), selected, width)
                }
                Row::Pack(pack) => pack_rows(pack, selected, width),
                Row::More(_) => vec![selectable(
                    vec![Span::styled(
                        format!(" Show all {} \u{2192}", group.count),
                        fg(ACCENT),
                    )],
                    Span::raw(""),
                    selected,
                )],
            });
        }
        // Everything drawn: the names past the rows have nowhere else to go.
        if !more && let Some(names) = and_more(&group.hidden) {
            lines.extend(indented(&names, dim(), width));
        }
    }
    (lines, row, starts)
}

/// The kind tabs that hold something, the categories with their counts, the order and
/// the switches; what is chosen stands on the raised ground.
fn toolbar(view: &Workshop, width: usize) -> Vec<Line<'static>> {
    let item = |text: String, chosen: bool| match chosen {
        true => Span::styled(format!(" {text} "), fg(ACCENT).bg(RAISED)),
        false => Span::styled(format!(" {text} "), dim()),
    };
    let tabs = view
        .tabs()
        .into_iter()
        .map(|tab| item(tab.label().to_owned(), tab == view.tab))
        .collect();
    let mut lines = whole(tabs, width);
    let rail = view.rail();
    let open = match view.open {
        Some(Section::Filed(filed)) => Some(filed),
        _ => None,
    };
    let all: usize = rail.iter().map(|(_, count)| count).sum();
    let mut chips = vec![item(format!("All {all}"), open.is_none())];
    chips.extend(rail.into_iter().map(|(filed, count)| {
        let label = wrap::clip(&one_line(&filed.label()), width.saturating_sub(10));
        item(format!("{label} {count}"), open == Some(filed))
    }));
    lines.extend(whole(chips, width));
    let switch = |on: bool, label: &'static str| match on {
        true => Span::styled(format!(" {ON} {label}"), fg(ACCENT)),
        false => Span::styled(format!(" {OFF} {label}"), dim()),
    };
    let controls = vec![
        Span::styled(format!("sort: {}", view.sort.label()), dim()),
        switch(view.verified_only, "verified only"),
        switch(view.installed_only, "installed"),
        switch(view.compatible_only, "compatible only"),
    ];
    lines.extend(whole(controls, width));
    lines
}

/// Spans laid out whole, a space apart, as many to a line as fit.
fn whole(spans: Vec<Span<'static>>, width: usize) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    let mut line = vec![Span::raw(" ")];
    let mut used = 1;
    for span in spans {
        let room = span.width() + 1;
        if used + room > width && line.len() > 1 {
            lines.push(Line::from(std::mem::replace(
                &mut line,
                vec![Span::raw(" ")],
            )));
            used = 1;
        }
        line.push(span);
        line.push(Span::raw(" "));
        used += room;
    }
    lines.push(Line::from(line));
    lines
}

/// The heading of a group: its title and count; over a section or a search shown whole,
/// the way back first and the category's line under it.
fn heading(view: &Workshop, group: &Group, width: usize) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    let title = match group.section {
        Some(section) => section.title(view.tab),
        None => "Search".to_owned(),
    };
    if !view.landing() {
        lines.push(Line::from(Span::styled(" \u{2190} Workshop (esc)", dim())));
    }
    lines.push(Line::from(vec![
        Span::styled(format!(" {}", one_line(&title)), bold(TEXT_SOFT)),
        Span::styled(format!("  {}", group.count), dim()),
    ]));
    if !view.landing()
        && let Some(Section::Filed(filed)) = group.section
        && !filed.about().is_empty()
    {
        lines.extend(indented(filed.about(), dim(), width));
    }
    lines
}

/// "a, b, c and N more" for the names past the rows drawn; none when there are none.
fn and_more(hidden: &[&str]) -> Option<String> {
    let names: Vec<String> = hidden.iter().take(3).map(|name| one_line(name)).collect();
    let rest = hidden.len() - names.len();
    match (names.split_last(), rest) {
        (None, _) => None,
        (Some(_), rest) if rest > 0 => Some(format!("{} and {rest} more", names.join(", "))),
        (Some((last, [])), _) => Some(last.clone()),
        (Some((last, first)), _) => Some(format!("{} and {last}", first.join(", "))),
    }
}

/// The glyph and colour of a tier; its word goes beside them. Official and Verified are
/// one mark, the check.
pub fn mark(tier: Tier) -> (&'static str, Style) {
    (
        match tier {
            Tier::Official | Tier::Verified => DONE,
            Tier::Community => "\u{25CB}",
            Tier::Unverified => "\u{25CC}",
            Tier::Local => "\u{25C7}",
        },
        fg(color(tier)),
    )
}

fn color(tier: Tier) -> Color {
    match tier {
        Tier::Official | Tier::Verified => INFO,
        Tier::Community => TEXT_MUTED,
        Tier::Unverified => WARNING,
        Tier::Local => TEXT_SOFT,
    }
}

/// The width of the longest tag, `[plugin]`, so the states line up.
const KIND_WIDTH: usize = 8;

fn kind_tag(kind: Kind) -> &'static str {
    match kind {
        Kind::Plugin => "[plugin]",
        Kind::Skill => "[skill]",
        Kind::Pack => "[pack]",
        Kind::Agent => "[agent]",
        // A connector is an MCP server; the short word keeps the states in line.
        Kind::Connector => "[mcp]",
    }
}

/// A listing: its mark, name and version with its kind and state on the right, then its
/// tier, and what it is about. One this duskcode cannot offer is drawn dim, marked "not
/// compatible".
fn listing_rows(
    listing: &Listing,
    on: Option<bool>,
    selected: bool,
    width: usize,
) -> Vec<Line<'static>> {
    let incompatible = listing.incompatible.is_some();
    let (state, style) = match (&listing.installed, &listing.update, &listing.unfit) {
        (None, _, _) if incompatible => ("not compatible".to_owned(), fg(NEGATIVE)),
        (Some(_), Some(update), None) => (format!("update to {}", one_line(update)), fg(ACCENT)),
        (Some(_), _, _) if on == Some(false) => ("off".to_owned(), dim()),
        (Some(_), _, _) => ("installed".to_owned(), fg(POSITIVE)),
        (None, _, Some(_)) => ("unfit".to_owned(), fg(NEGATIVE)),
        (None, _, None) => (String::new(), dim()),
    };
    let (glyph, mark_style) = mark(listing.tier);
    let name = format!("{} {}", one_line(&listing.name), one_line(&listing.version));
    // The kind and the state are the right part; the name gives way to them.
    let right = format!("{:<KIND_WIDTH$}  {state} ", kind_tag(listing.kind));
    let name_room = width.saturating_sub(right.width() + 5);
    let mut lines = vec![selectable(
        vec![
            Span::styled(format!(" {glyph} "), mark_style),
            match incompatible {
                true => Span::styled(wrap::clip(&name, name_room), dim()),
                false => Span::raw(wrap::clip(&name, name_room)),
            },
        ],
        Span::styled(right, style),
        selected,
    )];
    let mut facts = vec![listing.tier.word().to_owned()];
    let category = primary(listing);
    if !category.is_empty() {
        facts.push(one_line(&category_label(category)));
    }
    if !listing.author.is_empty() {
        facts.push(format!("by {}", one_line(&listing.author)));
    }
    facts.extend(listing.installs_label());
    if listing.kind == Kind::Pack {
        facts.push(format!("{} skills, enter opens it", listing.skills.len()));
    }
    let mut lines_about = indented(&facts.join(" \u{00B7} "), dim(), width);
    // What it is about, on one line.
    if !listing.description.is_empty() {
        lines_about.push(Line::from(vec![
            Span::raw("   "),
            Span::styled(
                wrap::clip(&one_line(&listing.description), width.saturating_sub(3)),
                dim(),
            ),
        ]));
    }
    lines.extend(lines_about);
    let mut about = Vec::new();
    if let Some(reach) = reach(listing) {
        about.push((reach, dim()));
    }
    if listing.clash {
        about.push(("another source offers the same name".to_owned(), fg(ACCENT)));
    }
    if let Some(why) = listing.incompatible {
        about.push((why.text().to_owned(), fg(NEGATIVE)));
    } else if let Some(unfit) = &listing.unfit {
        about.push((
            format!("cannot install here: {}", one_line(unfit)),
            fg(NEGATIVE),
        ));
    }
    for (text, style) in about {
        lines.extend(indented(&text, style, width));
    }
    lines
}

/// A pack here that no source lists: its name, how many skills are on, its switch.
fn pack_rows(pack: &SkillPack, selected: bool, width: usize) -> Vec<Line<'static>> {
    let (glyph, style) = mark(Tier::Local);
    let on = pack.skills.iter().filter(|skill| skill.enabled).count();
    let (state, state_style) = match pack.enabled {
        true => ("on", fg(POSITIVE)),
        false => ("off", dim()),
    };
    let mut lines = vec![selectable(
        vec![
            Span::styled(format!(" {glyph} "), style),
            Span::raw(one_line(&pack.name)),
        ],
        Span::styled(format!("{state} "), state_style),
        selected,
    )];
    let origin = if pack.builtin { "Included" } else { "Local" };
    let facts = format!(
        "{origin} \u{00B7} pack \u{00B7} {on} of {} skills on, enter opens it",
        pack.skills.len()
    );
    lines.extend(indented(&facts, dim(), width));
    lines
}

/// The systems and clients it is for, when it is not for all.
fn reach(listing: &Listing) -> Option<String> {
    let platforms: Vec<_> = listing.platforms.iter().map(|os| os.name()).collect();
    let clients: Vec<_> = listing.clients.iter().map(|client| client.name()).collect();
    let parts: Vec<String> = [platforms, clients]
        .into_iter()
        .filter(|names| !names.is_empty())
        .map(|names| names.join(", "))
        .collect();
    (!parts.is_empty()).then(|| format!("for {}", parts.join("; ")))
}

fn indented(text: &str, style: Style, width: usize) -> Vec<Line<'static>> {
    wrap::words(
        vec![Span::styled(text.to_owned(), style)],
        width.saturating_sub(3),
        0,
    )
    .into_iter()
    .map(|line| Line::from([vec![Span::raw("   ")], line].concat()))
    .collect()
}

fn paragraph(text: &str, style: Style, width: usize) -> Vec<Line<'static>> {
    wrap::words(vec![Span::styled(text.to_owned(), style)], width, 0)
        .into_iter()
        .map(Line::from)
        .collect()
}

#[cfg(test)]
mod tests;
