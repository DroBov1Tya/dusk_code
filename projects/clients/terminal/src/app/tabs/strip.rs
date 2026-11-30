//! Where the tabs sit on the top line, as in iTerm: equal widths that shrink together, a
//! close mark at each tab's right and a `+` after the last; and what a click there means.

use super::App;

/// What a click on the strip reaches, by place on the strip.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TabTarget {
    Show(usize),
    Close(usize),
    New,
}

/// A part of the strip on the last drawn frame.
pub struct TabHit {
    pub row: u16,
    pub left: u16,
    pub right: u16,
    pub target: TabTarget,
}

/// Columns of the `+` after the tabs: " + ".
pub const PLUS: u16 = 3;
/// Columns between two tabs.
pub const GAP: u16 = 1;
/// The widest a tab grows; a few tabs on a wide terminal stay this wide.
pub const WIDEST: u16 = 32;
/// Narrower than this a tab shows its number and mark, not its title.
pub const NARROW: u16 = 12;
/// A tab's number, mark and close mark: " 1* x ".
pub const NARROWEST: u16 = 6;
/// The close mark and the air around it, at a tab's right: " x ".
pub const CLOSE: u16 = 3;

/// The tabs' columns on one line: where each starts and how wide all are.
#[derive(Debug, PartialEq)]
pub struct Strip {
    pub tabs: Vec<u16>,
    pub width: u16,
    /// Where the `+` starts, when it fits.
    pub plus: Option<u16>,
}

impl Strip {
    /// The columns `count` tabs and the `+` need at their narrowest.
    pub fn least(count: usize) -> u16 {
        count as u16 * (NARROWEST + GAP) + PLUS
    }

    /// The columns `count` tabs and the `+` need to show their titles.
    pub fn titled_width(count: usize) -> u16 {
        count as u16 * (NARROW + GAP) + PLUS
    }

    /// `count` tabs from column `left` in `room` columns. A tab that does not fit whole
    /// is left off; the keys still reach it.
    pub fn new(left: u16, room: u16, count: usize) -> Self {
        let per_tab = room.saturating_sub(PLUS) / count.max(1) as u16;
        let width = per_tab.saturating_sub(GAP).clamp(NARROWEST, WIDEST);
        let end = left.saturating_add(room);
        let mut tabs = Vec::new();
        let mut at = left;
        for _ in 0..count {
            if at.saturating_add(width) > end {
                break;
            }
            tabs.push(at);
            at = at.saturating_add(width + GAP);
        }
        let plus = (at.saturating_add(PLUS) <= end).then_some(at);
        Self { tabs, width, plus }
    }

    /// The tab's title is shown, not only its number.
    pub fn titled(&self) -> bool {
        self.width >= NARROW
    }

    /// What each column of row `row` reaches; a close mark comes before its tab, so it
    /// wins over it.
    pub fn hits(&self, row: u16) -> Vec<TabHit> {
        let mut hits = Vec::new();
        for (place, &left) in self.tabs.iter().enumerate() {
            let right = left + self.width;
            hits.push(TabHit {
                row,
                left: right - CLOSE,
                right,
                target: TabTarget::Close(place),
            });
            hits.push(TabHit {
                row,
                left,
                right,
                target: TabTarget::Show(place),
            });
        }
        if let Some(left) = self.plus {
            hits.push(TabHit {
                row,
                left,
                right: left + PLUS,
                target: TabTarget::New,
            });
        }
        hits
    }
}

impl App {
    /// What the strip held under column `x` of row `y` on the last frame.
    pub fn tab_at(&self, x: u16, y: u16) -> Option<TabTarget> {
        self.tab_hits
            .iter()
            .find(|hit| hit.row == y && (hit.left..hit.right).contains(&x))
            .map(|hit| hit.target)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(strip: &Strip, x: u16) -> Option<TabTarget> {
        strip
            .hits(0)
            .into_iter()
            .find(|hit| (hit.left..hit.right).contains(&x))
            .map(|hit| hit.target)
    }

    /// Tabs share the room equally; the close mark is the last columns of each, and the
    /// `+` follows the last tab.
    #[test]
    fn a_click_reaches_the_tab_its_close_mark_or_the_plus() {
        let strip = Strip::new(10, 63, 3);
        assert_eq!(strip.width, 19);
        assert_eq!(strip.tabs, [10, 30, 50]);
        assert_eq!(strip.plus, Some(70));
        assert!(strip.titled());

        assert_eq!(target(&strip, 10), Some(TabTarget::Show(0)));
        assert_eq!(target(&strip, 25), Some(TabTarget::Show(0)));
        assert_eq!(target(&strip, 26), Some(TabTarget::Close(0)));
        assert_eq!(target(&strip, 28), Some(TabTarget::Close(0)));
        assert_eq!(target(&strip, 29), None, "the gap");
        assert_eq!(target(&strip, 30), Some(TabTarget::Show(1)));
        assert_eq!(target(&strip, 68), Some(TabTarget::Close(2)));
        assert_eq!(target(&strip, 70), Some(TabTarget::New));
        assert_eq!(target(&strip, 72), Some(TabTarget::New));
        assert_eq!(target(&strip, 73), None);
    }

    /// Few tabs stop growing; many shrink to their number and mark with the close mark
    /// still there; too little room leaves the last ones off rather than cut.
    #[test]
    fn tabs_shrink_together_and_keep_their_close_mark() {
        assert_eq!(Strip::new(0, 200, 2).width, WIDEST);

        let narrow = Strip::new(0, Strip::least(5), 5);
        assert_eq!(narrow.width, NARROWEST);
        assert_eq!(narrow.tabs.len(), 5);
        assert!(!narrow.titled());
        assert_eq!(target(&narrow, 3), Some(TabTarget::Close(0)));
        assert_eq!(target(&narrow, 2), Some(TabTarget::Show(0)));
        assert!(narrow.plus.is_some());

        let cramped = Strip::new(0, 20, 5);
        assert_eq!(cramped.tabs.len(), 3);
        assert_eq!(cramped.plus, None);
    }
}
