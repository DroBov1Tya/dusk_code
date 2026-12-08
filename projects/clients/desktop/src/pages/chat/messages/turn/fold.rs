//! A finished turn's way folding into its "Worked for" line, and opening from it, as one
//! motion of its row's height.
//!
//! The way folds when the turn ends. Only then is a reply known to be the final answer:
//! the model writes its words before any tool call, so words that stream may still be
//! followed by one, and only the stream's end with none after them, which the client
//! hears as the turn's end, tells. A turn ends with its answer's last words.
//!
//! The fold's row is drawn in a clip whose height runs from where the row stood to where
//! it rests, measured once as the list would. The list lays out the rows in sight on
//! every frame, so it takes each height as it comes; one out of sight is measured again.
//! At the end of the chat the list keeps its bottom where it is, so the answer stays put
//! and what is above slides down; up in the chat its first row in sight stands, or, when
//! that row is the fold itself, the answer under it does, both set from the same height.
//!
//! What it folds was drawn as rows of their own: those stand in the clip as they were,
//! fading by half way, the line coming in over the last part. Read when the turn ends, the
//! way stays open until the reader is at the end again or it is out of sight; out of sight
//! it folds at once, and the list keeps the rows in sight where they are.

use std::time::Instant;

use gpui_kit::*;

use super::super::{Row, TURN};
use crate::{pages::chat::transcript::Transcript, ui::motion, workspace::Workspace};

/// Where the reader is when a turn's way is to fold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reader {
    /// At the end of the chat, which the list follows; or they pressed the line.
    AtTail,
    /// Up in the chat, with the way in sight.
    Reading,
    /// The way is out of sight.
    Away,
}

/// How a turn's way folds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fold {
    /// Its height runs to the line as it fades.
    Animate,
    /// Too tall to watch run: it fades where it stands, then the height is set.
    Fade,
    /// At once: nothing in sight moves, or motion stands still.
    Instant,
    /// Not yet: the reader reads it.
    Hold,
}

/// How a way folds for a reader there, with motion `still` or not, `tall` or not.
pub fn decide(reader: Reader, still: bool, tall: bool) -> Fold {
    match reader {
        Reader::Away => Fold::Instant,
        Reader::Reading => Fold::Hold,
        Reader::AtTail if still => Fold::Instant,
        Reader::AtTail if tall => Fold::Fade,
        Reader::AtTail => Fold::Animate,
    }
}

/// A change of height of more than this many heights of the list is not watched run.
const TALL: f32 = 1.5;

/// Whether running from `from` to `to` is too far to watch in a list `viewport` high.
pub fn tall(from: f32, to: f32, viewport: f32) -> bool {
    (from - to).abs() > TALL * viewport
}

/// The fold's row on one frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// Its height.
    pub height: f32,
    /// How much of what goes is in sight: the way that folds, the line that opens.
    pub leaving: f32,
    /// How much of the line is in sight as the way folds into it.
    pub line: f32,
}

/// The frame at `p`, the share of the motion's time gone: the height on the shared ease-out
/// from `from` to `to`, what goes gone by half way, the line in over the last 40 %. With
/// `fade` the height stands to the end, or, opening, is at its end at once, and what goes
/// takes the whole time. At 1 it is the row at rest.
pub fn frame(p: f32, (from, to): (f32, f32), fade: bool) -> Frame {
    let p = p.clamp(0., 1.);
    // The last frame is the row at rest, to the pixel and fully opaque.
    if p >= 1. {
        return Frame {
            height: to,
            leaving: 0.,
            line: 1.,
        };
    }
    let height = match fade {
        false => from + (to - from) * motion::ease_out(p),
        true if to > from => to,
        true => from,
    };
    let leaving = if fade { 1. - p } else { (1. - 2. * p).max(0.) };
    Frame {
        height,
        leaving,
        line: ((p - 0.6) / 0.4).clamp(0., 1.),
    }
}

/// What folds or opens.
#[derive(Clone)]
enum Kind {
    /// The way of a turn that just ended: the rows it was drawn as, those the list had
    /// measured, stand in the clip as they were.
    Ended(Vec<Row>),
    /// The reader folded it.
    Close,
    /// The reader opened it.
    Open,
}

/// A turn's way folding or opening in the shown chat.
pub struct Motion {
    chat: String,
    /// The fold's key among the unfolded.
    key: usize,
    since: Instant,
    kind: Kind,
    /// The heights it runs between, measured on its first frame when not known before.
    from: Option<f32>,
    to: Option<f32>,
    fade: bool,
    /// The answer's top below the list's, held while the fold is the first row in sight.
    hold: Option<f32>,
    /// The screenshot tool's fixed share of the way, as motion stands still there.
    pin: Option<f32>,
    /// This frame.
    now: Option<Frame>,
}

/// A turn whose way was read when it ended: it stays open until it is left.
pub struct Held {
    chat: String,
    turn: usize,
    /// Its rows that fold, which tell where it is.
    rows: Vec<Row>,
}

/// The way that folds in `rows` and did not in `previous`: its fold row, and the rows of
/// `previous` it takes in, by index.
pub fn new_fold(previous: &[Row], rows: &[Row]) -> Option<(Row, Vec<usize>)> {
    let was = |start: usize| {
        previous
            .iter()
            .any(|row| matches!(*row, Row::Activity { start: at, turn: true, .. } if at == start))
    };
    let fold = *rows
        .iter()
        .find(|row| matches!(**row, Row::Activity { start, turn: true, .. } if !was(start)))?;
    let Row::Activity { start, end, .. } = fold else {
        return None;
    };
    let taken = previous
        .iter()
        .enumerate()
        .filter(|(_, row)| !rows.contains(row))
        .filter(|(_, row)| match **row {
            Row::Activity { start: at, .. } | Row::Item(at) => (start..end).contains(&at),
            Row::Working => false,
        })
        .map(|(ix, _)| ix)
        .collect();
    Some((fold, taken))
}

/// Where the reader is, from the list's rows `ixs` of a way.
pub fn reader(list: &ListState, ixs: &[usize]) -> Reader {
    let view = list.viewport_bounds();
    let seen = ixs
        .iter()
        .filter_map(|&ix| list.bounds_for_item(ix))
        .any(|bounds| bounds.bottom() > view.top() && bounds.top() < view.bottom());
    match (seen, list.is_following_tail()) {
        (false, _) => Reader::Away,
        (true, true) => Reader::AtTail,
        (true, false) => Reader::Reading,
    }
}

/// The turn of `chat` whose items start at `start`.
pub fn turn_of(chat: &Transcript, start: usize) -> usize {
    chat.activity_boundaries
        .partition_point(|&end| end <= start)
}

/// The row of the turn fold `key` among `rows`.
fn fold_row(rows: &[Row], key: usize) -> Option<usize> {
    rows.iter().position(
        |row| matches!(*row, Row::Activity { start, turn: true, .. } if start | TURN == key),
    )
}

/// The height `element` takes at `width`, laid out as the list lays out a row.
fn measure(element: impl IntoElement, width: Pixels, window: &mut Window, cx: &mut App) -> f32 {
    let mut element = element.into_any_element();
    let space = size(AvailableSpace::Definite(width), AvailableSpace::MinContent);
    element.layout_as_root(space, window, cx).height / px(1.)
}

impl Motion {
    /// The way of a turn that just ended folding, from the rows it was drawn as.
    pub fn ended(chat: &str, start: usize, rows: Vec<Row>) -> Self {
        Self::new(chat, start | TURN, Kind::Ended(rows), None, None)
    }

    fn new(chat: &str, key: usize, kind: Kind, from: Option<f32>, hold: Option<f32>) -> Self {
        Self {
            chat: chat.to_owned(),
            key,
            since: Instant::now(),
            kind,
            from,
            to: None,
            fade: false,
            hold,
            pin: None,
            now: None,
        }
    }
}

impl Held {
    pub fn new(chat: &str, turn: usize, rows: Vec<Row>) -> Self {
        Self {
            chat: chat.to_owned(),
            turn,
            rows,
        }
    }
}

impl Workspace {
    /// The turn of `shown` held open, if any.
    pub(in crate::pages::chat::messages) fn held_turn(&self, shown: &str) -> Option<usize> {
        self.held_fold
            .as_ref()
            .filter(|held| held.chat == shown)
            .map(|held| held.turn)
    }

    /// Lets a held way fold once the reader is at the end again or it is out of sight.
    pub(in crate::pages::chat::messages) fn release_held(&mut self, shown: &str, still: bool) {
        let Some(held) = self.held_fold.as_ref().filter(|held| held.chat == shown) else {
            return;
        };
        if self.rows_key.as_ref().map(|key| key.0.as_str()) != Some(shown) {
            return;
        }
        let ixs: Vec<usize> = held
            .rows
            .iter()
            .filter_map(|row| self.rows.iter().position(|drawn| drawn == row))
            .collect();
        if decide(reader(&self.list, &ixs), still, false) != Fold::Hold {
            self.held_fold = None;
        }
    }

    /// The reader pressed a turn's line: it opens or folds in motion.
    pub(in crate::pages::chat::messages) fn fold_pressed(
        &mut self,
        chat: &str,
        key: usize,
        opening: bool,
        cx: &App,
    ) {
        self.fold_motion = None;
        let here = self.shown.as_deref() == Some(chat)
            && self.rows_key.as_ref().map(|key| key.0.as_str()) == Some(chat);
        if !here || motion::still(cx) {
            return;
        }
        let Some(ix) = fold_row(&self.rows, key) else {
            return;
        };
        let Some(bounds) = self.list.bounds_for_item(ix) else {
            return;
        };
        // Pressed at its foot, under a long way whose line is out of sight above: the
        // answer under it holds its place, and the line comes down to it.
        let top = self.list.logical_scroll_top();
        let hold =
            (!self.list.is_following_tail() && top.item_ix == ix && top.offset_in_item > px(0.))
                .then(|| (bounds.bottom() - self.list.viewport_bounds().top()) / px(1.));
        let kind = if opening { Kind::Open } else { Kind::Close };
        let from = Some(bounds.size.height / px(1.));
        self.fold_motion = Some(Motion::new(chat, key, kind, from, hold));
    }

    /// How much of the way the turn fold `key` shows while it folds or opens, when it does:
    /// it is drawn open, at that opacity.
    pub(in crate::pages::chat::messages) fn fold_detail(
        &self,
        shown: &str,
        key: usize,
    ) -> Option<f32> {
        let motion = self.fold_motion.as_ref()?;
        if motion.chat != shown || motion.key != key {
            return None;
        }
        let now = motion.now?;
        match motion.kind {
            Kind::Close => Some(now.leaving),
            Kind::Open => Some(1. - now.leaving),
            Kind::Ended(_) => None,
        }
    }

    /// Moves the fold one frame on, before the list is laid out: measures where it runs
    /// on its first frame, holds the answer when asked, and asks for the next frame. At its
    /// end the row is measured at rest.
    pub(in crate::pages::chat::messages) fn advance_fold(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(motion) = self.fold_motion.as_ref() else {
            return;
        };
        let ix = (self.shown.as_deref() == Some(motion.chat.as_str()))
            .then(|| fold_row(&self.rows, motion.key))
            .flatten();
        let p = motion.pin.unwrap_or_else(|| {
            motion.since.elapsed().as_secs_f32() / motion::TURN_FOLD.as_secs_f32()
        });
        let moving = motion.pin.is_some() || (p < 1. && !motion::still(cx));
        let width = self.list.viewport_bounds().size.width;
        let Some(ix) = ix.filter(|_| moving && width > px(0.)) else {
            if let Some(ix) = ix {
                self.list.remeasure_items(ix..ix + 1);
            }
            // The screenshot tool's list is laid out on the next frame.
            if motion.pin.is_none() || ix.is_none() {
                self.fold_motion = None;
            } else {
                window.request_animation_frame();
            }
            return;
        };
        let (kind, from, to, pinned) = (motion.kind.clone(), motion.from, motion.to, motion.pin);
        let from = match (from, &kind) {
            (Some(from), _) => from,
            (None, Kind::Ended(rows)) => {
                let ghost = self.ghost(rows, cx);
                measure(ghost, width, window, cx)
            }
            (None, _) => return,
        };
        let to = match to {
            Some(to) => to,
            None => {
                let Some(row) = self.row_element(self.rows[ix], self.row_place(ix), cx) else {
                    return;
                };
                measure(row, width, window, cx)
            }
        };
        let viewport = self.list.viewport_bounds().size.height / px(1.);
        let fade = decide(Reader::AtTail, false, tall(from, to, viewport)) == Fold::Fade;
        let now = frame(p, (from, to), fade);
        if let Some(motion) = self.fold_motion.as_mut() {
            (motion.from, motion.to, motion.fade, motion.now) =
                (Some(from), Some(to), fade, Some(now));
        }
        // The answer stays where it stood, from the height the row takes this frame.
        let hold = self.fold_motion.as_ref().and_then(|motion| motion.hold);
        if let Some(hold) = hold.filter(|_| !self.list.is_following_tail()) {
            let over = now.height - hold;
            self.list.scroll_to(ListOffset {
                item_ix: ix,
                offset_in_item: px(over.max(0.)),
            });
            if over < 0. {
                self.list.scroll_by(px(over));
            }
        }
        self.list.remeasure_items(ix..ix + 1);
        if pinned.is_none() {
            window.request_animation_frame();
        }
    }

    /// Row `ix` as it stands this frame when it is the fold in motion: a clip of the
    /// frame's height over the row at rest, and over what it folds while that fades.
    pub(in crate::pages::chat::messages) fn folding_row(
        &mut self,
        ix: usize,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let motion = self.fold_motion.as_ref()?;
        let now = motion.now?;
        let row = *self.rows.get(ix)?;
        if self.shown.as_deref() != Some(motion.chat.as_str())
            || fold_row(std::slice::from_ref(&row), motion.key).is_none()
        {
            return None;
        }
        let kind = motion.kind.clone();
        let body = self.row_element(row, self.row_place(ix), cx)?;
        let (body, ghost) = match kind {
            Kind::Ended(rows) => (body.opacity(now.line), Some(self.ghost(&rows, cx))),
            Kind::Close | Kind::Open => (body, None),
        };
        Some(
            div()
                .relative()
                .w_full()
                .h(px(now.height))
                .overflow_hidden()
                .child(body)
                .children(ghost.map(|ghost| {
                    // Kept to the bottom, so what stands over the answer stays there as
                    // the clip closes from above; it takes no press while it goes.
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .bottom_0()
                        .opacity(now.leaving)
                        .child(ghost)
                        .child(div().absolute().inset_0().occlude())
                })),
        )
    }

    /// The rows a way was drawn as before it folded, one under the other.
    fn ghost(&mut self, rows: &[Row], cx: &mut Context<Self>) -> Div {
        let mut ghost = div().flex().flex_col();
        for row in rows {
            ghost = ghost.children(self.row_element(*row, Default::default(), cx));
        }
        ghost
    }

    /// `fake=fold-N`: the first turn's way of the shown chat held N % of the way into its
    /// fold, as it folds when the turn ends at the end of the chat.
    #[cfg(feature = "screenshot")]
    pub fn pin_fold(&mut self, progress: f32) {
        let shown = self.shown.clone().unwrap_or_default();
        let Some(chat) = self.chats.get(&shown) else {
            return;
        };
        let Some(Row::Activity { start, .. }) = self
            .rows
            .iter()
            .find(|row| matches!(row, Row::Activity { turn: true, .. }))
            .copied()
        else {
            return;
        };
        let open = super::super::transcript_rows(chat, Some(turn_of(chat, start)));
        let Some((_, taken)) = new_fold(&open, &self.rows) else {
            return;
        };
        let rows = taken.into_iter().map(|ix| open[ix]).collect();
        let mut motion = Motion::ended(&shown, start, rows);
        motion.pin = Some(progress);
        self.fold_motion = Some(motion);
    }
}

#[cfg(test)]
mod tests {
    use super::{Fold, Reader, decide, frame, new_fold, tall};
    use crate::pages::chat::messages::Row;

    #[test]
    fn a_way_folds_as_the_reader_stands() {
        use Fold::*;
        use Reader::*;
        // At the end of the chat it runs, or, too tall to watch, fades and is set.
        assert_eq!(decide(AtTail, false, false), Animate);
        assert_eq!(decide(AtTail, false, true), Fade);
        // Read up in the chat, it waits for the reader to leave it.
        assert_eq!(decide(Reading, false, false), Hold);
        assert_eq!(decide(Reading, true, true), Hold);
        // Out of sight, or with motion asked to stand still, it folds at once.
        assert_eq!(decide(Away, false, false), Instant);
        assert_eq!(decide(Away, false, true), Instant);
        assert_eq!(decide(AtTail, true, false), Instant);
        assert_eq!(decide(AtTail, true, true), Instant);
        assert!(tall(2000., 40., 1000.) && tall(40., 2000., 1000.));
        assert!(!tall(1400., 40., 1000.));
    }

    #[test]
    fn the_height_runs_from_where_it_stood_to_where_it_rests() {
        let (from, to) = (600., 34.);
        let start = frame(0., (from, to), false);
        assert_eq!((start.height, start.leaving, start.line), (from, 1., 0.));
        // Half way the way is gone and the line not yet in; the height is past half.
        let half = frame(0.5, (from, to), false);
        assert_eq!((half.leaving, half.line), (0., 0.));
        assert!(half.height < (from + to) / 2. && half.height > to);
        // The last frame is the row at rest.
        let end = frame(1., (from, to), false);
        assert_eq!((end.height, end.leaving, end.line), (to, 0., 1.));
        assert_eq!(frame(1.4, (from, to), false), end);
        let mut last = from;
        for step in 1..=50 {
            let now = frame(step as f32 / 50., (from, to), false).height;
            assert!(now <= last, "a fold never grows back");
            last = now;
        }
        // Opening runs the other way.
        assert!(frame(0.5, (to, from), false).height > (from + to) / 2.);
    }

    #[test]
    fn too_tall_a_way_fades_where_it_stands_then_is_set() {
        let (from, to) = (5000., 34.);
        assert_eq!(frame(0.5, (from, to), true).height, from);
        assert_eq!(frame(0.5, (from, to), true).leaving, 0.5);
        assert_eq!(frame(1., (from, to), true).height, to);
        // Opened, it is at its height at once and its way comes in.
        assert_eq!(frame(0., (to, from), true).height, from);
    }

    #[test]
    fn a_new_fold_takes_in_the_rows_of_its_way() {
        let group = |start, end| Row::Activity {
            start,
            end,
            span: None,
            spent: None,
            live: false,
            turn: false,
        };
        let previous = [
            Row::Item(0),
            group(1, 3),
            Row::Item(3),
            group(4, 6),
            Row::Item(6),
        ];
        let fold = Row::Activity {
            start: 1,
            end: 6,
            span: Some((0, Some(1))),
            spent: None,
            live: false,
            turn: true,
        };
        let rows = [Row::Item(0), fold, Row::Item(6)];
        let (found, taken) = new_fold(&previous, &rows).unwrap();
        assert!(found == fold);
        assert_eq!(taken, vec![1, 2, 3]);
        // A fold already drawn, though its line now says more, is not new.
        let later = Row::Activity {
            start: 1,
            end: 6,
            span: Some((0, Some(1))),
            spent: Some((1, 1)),
            live: false,
            turn: true,
        };
        assert!(new_fold(&rows, &[Row::Item(0), later, Row::Item(6)]).is_none());
    }
}
