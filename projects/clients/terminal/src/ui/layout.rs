//! How the screen is shared at every size, from a full window to a split inside an editor.
//!
//! Each axis has a class of its own, named by what fits and not by round numbers:
//!
//! | class   | columns | why                                    | rows  | why                            |
//! | ------- | ------- | -------------------------------------- | ----- | ------------------------------ |
//! | floor   | < 16    | no room for a choice and its pointer   | < 4   | title, a line, status, the box |
//! | tiny    | 16-37   | edges, gutter and air would take 8     | 4-9   | the message card would eat 40% |
//! | compact | 38-83   | the rail and a 52 column thread: 84    | 10-17 | the card with three rows: 18   |
//! | regular | 84-131  | the rail and a 100 column thread: 132  | 18-39 |                                |
//! | wide    | >= 132  | every cap is reached                   | >= 40 |                                |
//!
//! What each class shows:
//! - floor on either axis: one line, `working`, `asks you` or `idle` with the tab's title.
//! - rail: docked from regular columns; below, F2 lays it over the thread, and at tiny
//!   columns over the whole screen.
//! - header: brand, tabs and effort; at compact columns the tabs alone; where the tabs
//!   have no room for their titles, and at tiny columns, `2/5` and the shown tab's
//!   title. The row of sky under it needs regular rows.
//! - message box: a card with three rows and the git line under it; at compact rows one
//!   row and no air; at tiny rows or columns a rule that carries the status, then the
//!   text, and the git line is left to `/diff`.
//! - a question or an approval takes the rows it needs before the box does: its text
//!   wraps, its steps page, its choices and keys always show.
//! - transcript: three columns of gutter and one of air; at tiny columns the air goes.
//! - panels: windows centred with a margin at regular columns and rows; below, sheets
//!   over the whole screen with a title line and a keys line. Panels with two
//!   columns keep the second while each has its least width, else the first opens the
//!   second and Esc goes back.
//! - keys lines: cut from the least important end, never the closing key; `F1 more`
//!   then lists them all, one a line.
//! - rows of a list keep their name and cut the facts at their right; a table in an
//!   answer narrows its columns and stacks its rows when they do not fit; pictures
//!   scale to the columns left.
//!
//! Nothing draws outside its area or panics down to one cell. What a class hides keeps
//! its key and is in the help. A resize changes only the class: scroll, focus, the open
//! panel and the draft are the app's and stay.

use std::cell::RefCell;

use ratatui::{
    Frame,
    layout::Rect,
    style::Style,
    text::{Line, Span},
    widgets::{Block, BorderType, Clear, Paragraph},
};
use unicode_width::UnicodeWidthStr;

use super::{
    text::wrap,
    theme::{DEEP, DUSK, HAIRLINE, RAISED, TEXT_SOFT, bold, dim, fg},
};

/// The first column count of each class above the floor.
pub const TINY_COLUMNS: u16 = 16;
pub const COMPACT_COLUMNS: u16 = 38;
pub const REGULAR_COLUMNS: u16 = 84;
pub const WIDE_COLUMNS: u16 = 132;

/// The first row count of each class above the floor.
pub const TINY_ROWS: u16 = 4;
pub const COMPACT_ROWS: u16 = 10;
pub const REGULAR_ROWS: u16 = 18;
pub const WIDE_ROWS: u16 = 40;

/// What ends a keys line that was cut, and the key that lists them all.
pub const MORE: &str = "F1 more";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Class {
    Floor,
    Tiny,
    Compact,
    #[default]
    Regular,
    Wide,
}

impl Class {
    pub fn of_columns(columns: u16) -> Self {
        Self::of(
            columns,
            [TINY_COLUMNS, COMPACT_COLUMNS, REGULAR_COLUMNS, WIDE_COLUMNS],
        )
    }

    pub fn of_rows(rows: u16) -> Self {
        Self::of(rows, [TINY_ROWS, COMPACT_ROWS, REGULAR_ROWS, WIDE_ROWS])
    }

    fn of(size: u16, [tiny, compact, regular, wide]: [u16; 4]) -> Self {
        match size {
            size if size < tiny => Self::Floor,
            size if size < compact => Self::Tiny,
            size if size < regular => Self::Compact,
            size if size < wide => Self::Regular,
            _ => Self::Wide,
        }
    }
}

/// The classes of a screen, and what follows from them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Shape {
    pub columns: Class,
    pub rows: Class,
}

impl Shape {
    /// The shape of `area`. `compact` holds both axes at compact or below whatever the
    /// size, for a terminal an editor embeds.
    pub fn of(area: Rect, compact: bool) -> Self {
        let cap = if compact { Class::Compact } else { Class::Wide };
        Self {
            columns: Class::of_columns(area.width).min(cap),
            rows: Class::of_rows(area.height).min(cap),
        }
    }

    /// Too small for the screen: one line says how the chat stands.
    pub fn floor(self) -> bool {
        self.columns == Class::Floor || self.rows == Class::Floor
    }

    /// The rail has its own columns beside the thread.
    pub fn rail_docked(self) -> bool {
        self.columns >= Class::Regular && self.rows >= Class::Compact
    }

    /// The tabs are drawn as a strip; else as `2/5` and a title.
    pub fn tab_strip(self) -> bool {
        self.columns >= Class::Compact
    }

    /// The row of sky between the header and the thread.
    pub fn sky(self) -> bool {
        self.rows >= Class::Regular
    }

    /// The message box is a card with the git line under it; else a rule and the text.
    pub fn card(self) -> bool {
        self.columns >= Class::Compact && self.rows >= Class::Compact
    }

    /// The fewest rows of text the message box keeps.
    pub fn box_rows(self) -> usize {
        if self.card() && self.rows >= Class::Regular {
            3
        } else {
            1
        }
    }

    /// Panels are windows with a margin; else sheets from the top edge.
    pub fn windows(self) -> bool {
        self.columns >= Class::Regular && self.rows >= Class::Regular
    }

    /// Columns the thread keeps free at its right.
    pub fn air(self) -> usize {
        usize::from(self.columns >= Class::Compact)
    }
}

/// A keys line cut to `width` columns. The parts are divided by two spaces and ordered
/// by need, but for the last, which closes and always stays; what does not fit goes from
/// the end, and [`MORE`] says so. Also whether anything was left out.
pub fn keys_line(keys: &str, width: usize) -> (String, bool) {
    let keys = keys.trim();
    if width == 0 {
        return (String::new(), !keys.is_empty());
    }
    if keys.width() <= width {
        return (keys.to_owned(), false);
    }
    let parts: Vec<&str> = keys
        .split("  ")
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect();
    let Some((last, rest)) = parts.split_last() else {
        return (String::new(), false);
    };
    let tail = if rest.is_empty() {
        MORE.to_owned()
    } else {
        format!("{last}  {MORE}")
    };
    if tail.width() > width {
        // Not even the closing key: the way to the list is all that is said.
        return (wrap::clip(MORE, width), true);
    }
    let mut shown = String::new();
    for part in rest {
        if shown.width() + part.width() + 2 + tail.width() > width {
            break;
        }
        shown.push_str(part);
        shown.push_str("  ");
    }
    shown.push_str(&tail);
    (shown, true)
}

/// Columns a row's name keeps when `facts` columns of what is said about it stand at
/// its right: the name is what the row is chosen by, so in a narrow panel it has three
/// fifths and the facts are cut.
pub fn name_room(width: usize, facts: usize) -> usize {
    width.saturating_sub(facts).max(width * 3 / 5).max(1)
}

/// Whether a panel keeps two columns side by side: each has its least width.
pub fn two_columns(width: u16, left: u16, right: u16) -> bool {
    width >= left.saturating_add(right).saturating_add(1)
}

thread_local! {
    /// The title and the whole keys line of the panel drawn last on this thread, for
    /// `F1 more`. Kept here and not in the app: the panels draw while they borrow it.
    static DRAWN: RefCell<Option<(String, String)>> = const { RefCell::new(None) };
}

/// Forgets the last panel's keys, before a frame draws its own.
pub fn forget_keys() {
    DRAWN.with(|drawn| drawn.borrow_mut().take());
}

/// Whether the keys line of the panel drawn last was cut.
fn remember_keys(title: &str, keys: &str) {
    DRAWN.with(|drawn| *drawn.borrow_mut() = Some((title.trim().to_owned(), keys.to_owned())));
}

/// Where a panel is drawn: a window with a margin, or a sheet from the top edge.
#[derive(Debug, Clone, Copy)]
pub struct Place {
    screen: Rect,
    windowed: bool,
    /// The columns the panel takes, its edges included.
    pub width: u16,
}

/// The panel's outside and the area its content is drawn in.
#[derive(Debug, Clone, Copy, Default)]
pub struct Placed {
    pub area: Rect,
    pub inner: Rect,
    /// The first of its lines shown, for a panel made of lines.
    pub skip: usize,
}

/// How a panel made of lines scrolls.
#[derive(Debug, Clone, Copy)]
pub enum Keep {
    /// So this line shows: the chosen row's.
    Line(usize),
    /// From this line, as far as there is more below.
    Top(usize),
}

impl Place {
    /// A panel on `screen`, at most `cap` columns wide where it is a window.
    pub fn new(screen: Rect, shape: Shape, cap: u16) -> Self {
        let windowed = shape.windows();
        let width = match windowed {
            true => screen.width.saturating_sub(4).min(cap),
            false => screen.width,
        };
        Self {
            screen,
            windowed,
            width,
        }
    }

    /// The panel is a window with a margin around it, not a sheet.
    pub fn windowed(&self) -> bool {
        self.windowed
    }

    /// Columns of text inside the panel.
    pub fn text(&self) -> usize {
        self.inner_width() as usize
    }

    fn inner_width(&self) -> u16 {
        match self.windowed {
            true => self.width.saturating_sub(2),
            false => self.width,
        }
    }

    /// Rows of content the panel can show at most.
    pub fn rows(&self) -> u16 {
        match self.windowed {
            true => self.screen.height.saturating_sub(6).max(1),
            false => self.screen.height.saturating_sub(2),
        }
    }

    /// The panel as tall as the screen allows, for one that fills itself: its edges and
    /// keys drawn, the inside left to the caller.
    pub fn full(&self, frame: &mut Frame, title: Line<'static>, keys: &str) -> Placed {
        self.chrome(frame, title, keys, self.rows())
    }

    /// The panel around `lines`, no taller than they need, scrolled as `keep` says.
    pub fn lines(
        &self,
        frame: &mut Frame,
        title: Line<'static>,
        keys: &str,
        lines: Vec<Line<'static>>,
        keep: Keep,
    ) -> Placed {
        // A window is as tall as its lines; a sheet has the screen, so what is under it
        // does not show through in pieces.
        let rows = match self.windowed {
            true => (lines.len().min(u16::MAX as usize) as u16).clamp(1, self.rows().max(1)),
            false => self.rows(),
        };
        let mut placed = self.chrome(frame, title, keys, rows);
        let shown = placed.inner.height as usize;
        let last = lines.len().saturating_sub(shown);
        placed.skip = match keep {
            Keep::Line(line) => (line + 1).saturating_sub(shown).min(last),
            Keep::Top(top) => top.min(last),
        };
        let skip = placed.skip.min(u16::MAX as usize) as u16;
        frame.render_widget(Paragraph::new(lines).scroll((skip, 0)), placed.inner);
        placed
    }

    /// Clears the panel's place and draws what frames `rows` rows of content.
    fn chrome(&self, frame: &mut Frame, title: Line<'static>, keys: &str, rows: u16) -> Placed {
        let name: String = title
            .spans
            .iter()
            .map(|span| span.content.as_ref())
            .collect();
        remember_keys(&name, keys);
        if self.windowed {
            let height = rows.saturating_add(2).min(self.screen.height);
            let area = Rect {
                x: self.screen.x + self.screen.width.saturating_sub(self.width) / 2,
                y: self.screen.y + self.screen.height.saturating_sub(height) / 3,
                width: self.width,
                height,
            };
            let (keys, _) = keys_line(keys, self.width.saturating_sub(6) as usize);
            let block = Block::bordered()
                .border_type(BorderType::Rounded)
                .border_style(fg(HAIRLINE))
                .title(title)
                .title_bottom(Line::from(Span::styled(format!(" {keys} "), dim())).right_aligned());
            let inner = block.inner(area);
            frame.render_widget(Clear, area);
            frame.render_widget(block, area);
            return Placed {
                area,
                inner,
                skip: 0,
            };
        }
        // A sheet: the title on a raised line, the content, the keys on the deepest one.
        let height = rows.saturating_add(2).min(self.screen.height);
        let area = Rect {
            height,
            ..self.screen
        };
        frame.render_widget(Clear, area);
        if area.is_empty() {
            return Placed::default();
        }
        let top = Rect { height: 1, ..area };
        frame.render_widget(
            Paragraph::new(title).style(Style::new().bg(RAISED)),
            top.intersection(area),
        );
        let inner = Rect {
            y: area.y + 1,
            height: area.height.saturating_sub(2),
            ..area
        };
        if area.height >= 2 {
            let bottom = Rect {
                y: area.bottom() - 1,
                height: 1,
                ..area
            };
            let (keys, _) = keys_line(keys, area.width.saturating_sub(2) as usize);
            frame.render_widget(
                Paragraph::new(Line::from(Span::styled(format!(" {keys}"), fg(TEXT_SOFT))))
                    .style(Style::new().bg(DEEP)),
                bottom,
            );
        }
        Placed {
            area,
            inner,
            skip: 0,
        }
    }
}

/// The title of a panel as its edge or its sheet shows it.
pub fn title(text: &str) -> Line<'static> {
    Line::from(Span::styled(format!(" {} ", text.trim()), bold(DUSK)))
}

/// `F1 more`: every key of the panel drawn last, one a line, over it.
pub fn all_keys(frame: &mut Frame, screen: Rect, shape: Shape) {
    let Some((name, keys)) = DRAWN.with(|drawn| drawn.borrow().clone()) else {
        return;
    };
    let place = Place::new(screen, shape, 76);
    let room = place.text().saturating_sub(2).max(1);
    let lines: Vec<Line<'static>> = keys
        .split("  ")
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .flat_map(|part| wrap::words(vec![Span::raw(part.to_owned())], room, 2))
        .map(|spans| Line::from([vec![Span::raw(" ")], spans].concat()))
        .collect();
    place.lines(
        frame,
        title(&format!("{name}: keys")),
        "any key goes back",
        lines,
        Keep::Top(0),
    );
    // The list has no list of its own.
    forget_keys();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_axis_has_its_class_at_the_sizes_an_editor_gives() {
        let shape = |width, height| Shape::of(Rect::new(0, 0, width, height), false);
        let class = |shape: Shape| (shape.columns, shape.rows);
        assert_eq!(class(shape(15, 30)), (Class::Floor, Class::Regular));
        assert_eq!(class(shape(80, 3)), (Class::Compact, Class::Floor));
        assert_eq!(class(shape(20, 6)), (Class::Tiny, Class::Tiny));
        assert_eq!(class(shape(30, 10)), (Class::Tiny, Class::Compact));
        assert_eq!(class(shape(40, 12)), (Class::Compact, Class::Compact));
        assert_eq!(class(shape(50, 15)), (Class::Compact, Class::Compact));
        assert_eq!(class(shape(60, 20)), (Class::Compact, Class::Regular));
        assert_eq!(class(shape(80, 24)), (Class::Compact, Class::Regular));
        assert_eq!(class(shape(120, 40)), (Class::Regular, Class::Wide));
        assert_eq!(class(shape(200, 60)), (Class::Wide, Class::Wide));
        assert_eq!(class(shape(160, 8)), (Class::Wide, Class::Tiny));
        assert_eq!(class(shape(28, 50)), (Class::Tiny, Class::Wide));
        // The edges of each class.
        assert_eq!(Class::of_columns(37), Class::Tiny);
        assert_eq!(Class::of_columns(38), Class::Compact);
        assert_eq!(Class::of_columns(83), Class::Compact);
        assert_eq!(Class::of_columns(84), Class::Regular);
        assert_eq!(Class::of_rows(9), Class::Tiny);
        assert_eq!(Class::of_rows(10), Class::Compact);
        assert_eq!(Class::of_rows(17), Class::Compact);
        assert_eq!(Class::of_rows(18), Class::Regular);
    }

    #[test]
    fn the_classes_decide_what_is_shown() {
        let shape = |width, height| Shape::of(Rect::new(0, 0, width, height), false);
        assert!(shape(1, 1).floor() && shape(200, 3).floor() && shape(15, 60).floor());
        assert!(!shape(16, 4).floor());
        // A short and wide split has the columns for the rail, not the rows for a card.
        let strip = shape(160, 8);
        assert!(!strip.rail_docked() && !strip.card() && !strip.windows() && strip.tab_strip());
        // A narrow and tall one keeps neither the strip nor the card.
        let column = shape(28, 50);
        assert!(!column.tab_strip() && !column.card() && column.sky());
        let classic = shape(80, 24);
        assert!(classic.card() && classic.box_rows() == 3 && !classic.windows());
        let roomy = shape(120, 40);
        assert!(roomy.rail_docked() && roomy.windows());
        assert_eq!(shape(50, 15).box_rows(), 1);
    }

    #[test]
    fn compact_mode_holds_a_large_screen_at_compact() {
        let forced = Shape::of(Rect::new(0, 0, 200, 60), true);
        assert_eq!(
            (forced.columns, forced.rows),
            (Class::Compact, Class::Compact)
        );
        assert!(!forced.rail_docked() && !forced.windows() && forced.card());
        // It never makes a small screen larger.
        let small = Shape::of(Rect::new(0, 0, 20, 6), true);
        assert_eq!((small.columns, small.rows), (Class::Tiny, Class::Tiny));
    }

    #[test]
    fn a_keys_line_loses_its_least_needed_keys_and_keeps_the_way_out() {
        let keys = "enter open  t tab  / search  r rename  d delete  esc close";
        assert_eq!(keys_line(keys, 80), (keys.to_owned(), false));
        let (cut, more) = keys_line(keys, 40);
        assert!(more);
        assert_eq!(cut, "enter open  t tab  esc close  F1 more");
        assert!(cut.width() <= 40);
        // Narrower still, the first keys go one by one; the closing key is the last to.
        assert_eq!(keys_line(keys, 30).0, "enter open  esc close  F1 more");
        assert_eq!(keys_line(keys, 20).0, "esc close  F1 more");
        assert_eq!(keys_line(keys, 12).0, "F1 more");
        assert_eq!(keys_line(keys, 4).0.width(), 4);
        assert_eq!(keys_line(keys, 0).0, "");
        // A line of one part has nothing to keep but the way to it.
        assert_eq!(keys_line("any key closes the window", 12).0, "F1 more");
        for width in 0..keys.len() + 2 {
            assert!(keys_line(keys, width).0.width() <= width, "{width}");
        }
    }

    #[test]
    fn two_columns_need_both_their_least_widths() {
        assert!(two_columns(71, 28, 42));
        assert!(!two_columns(70, 28, 42));
    }
}
