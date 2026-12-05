//! The chats list's own state: what is searched, the chats pinned to the top, the list
//! of this folder or of every project, and the rename or delete under way. The rows the
//! list shows come from here, so keys, mouse and drawing agree on them.

use std::cell::RefCell;

use ratatui::layout::Rect;

use dusk_protocol::thread::{Found, Thread};

use super::super::panel::ThreadList;

/// How many chats a search shows, as the desktop's.
pub const SHOWN_FOUND: usize = 40;
/// Words shorter than this search only the titles; the core searches what was said from
/// this many characters on.
pub const SEARCH_CHARS: usize = 3;

#[derive(Default)]
pub struct ListView {
    /// Every project's chats, most recent first, instead of this folder's.
    pub all: bool,
    /// What `/` typed; `None` when not searching. Titles are kept as it is typed.
    pub query: Option<String>,
    /// Typing goes to the query.
    pub typing: bool,
    /// The words the core last searched what was said for, and the messages it found.
    pub found: (String, Vec<Found>),
    /// The new title being typed for the chosen chat.
    pub renaming: Option<String>,
    /// `d` asked "Delete? y/n" for the chosen chat.
    pub deleting: bool,
    /// `x` asked to archive the chosen chat; a second `x` does.
    pub archiving: bool,
    /// The archive, shown in place of the chats while it is open.
    pub archive: Option<super::archive::ArchiveView>,
    /// The chats pinned to the top, from the terminal's preferences.
    pub pinned: Vec<String>,
    /// Where the rows were drawn on the last frame, for the mouse.
    pub drawn: RefCell<Drawn>,
}

/// The list as last drawn: its area, the first line shown, and the row each line is.
#[derive(Default)]
pub struct Drawn {
    pub area: Rect,
    pub skip: usize,
    pub rows: Vec<Option<usize>>,
}

/// A row of the list: a chat by its place in `threads`, or a message found in one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListRow {
    Chat(usize),
    Found(usize),
}

impl ListView {
    /// The query as titles are matched: trimmed and lowercased.
    pub fn words(&self) -> String {
        self.query
            .as_deref()
            .unwrap_or_default()
            .trim()
            .to_lowercase()
    }

    /// The words to ask the core for, when they are long enough and not asked yet.
    pub fn to_search(&self) -> Option<String> {
        let query = self.query.as_deref()?.trim();
        (query.chars().count() >= SEARCH_CHARS && self.found.0 != query).then(|| query.to_owned())
    }

    /// The core's answer is for what stands in the box now.
    pub fn searched(&self) -> bool {
        let query = self.query.as_deref().unwrap_or_default().trim();
        !query.is_empty() && self.found.0 == query
    }

    pub fn is_pinned(&self, thread_id: &str) -> bool {
        self.pinned.iter().any(|id| id == thread_id)
    }
}

impl ThreadList {
    /// A list of `threads`, the shown chat chosen when it is among them.
    pub fn new(threads: Vec<Thread>, current: Option<&str>, pinned: Vec<String>) -> Self {
        let mut list = Self {
            threads,
            selected: 0,
            preview: None,
            view: ListView {
                pinned,
                ..ListView::default()
            },
        };
        list.choose(current);
        list
    }

    /// Chooses the row of `thread_id`, or the first row.
    pub fn choose(&mut self, thread_id: Option<&str>) {
        let rows = self.rows();
        self.selected = rows
            .iter()
            .position(|row| self.row_thread(*row) == thread_id && thread_id.is_some())
            .unwrap_or(0);
    }

    /// Pinned chats first, then the rest by their last activity, as the core listed
    /// them; with a query, those whose title holds it, then the messages found.
    pub fn rows(&self) -> Vec<ListRow> {
        let words = self.view.words();
        let keeps = |thread: &Thread| {
            words.is_empty()
                || thread
                    .title
                    .as_deref()
                    .is_some_and(|title| title.to_lowercase().contains(&words))
        };
        let mut rows: Vec<ListRow> = self
            .view
            .pinned
            .iter()
            .filter_map(|id| self.threads.iter().position(|thread| &thread.id == id))
            .filter(|&index| keeps(&self.threads[index]))
            .map(ListRow::Chat)
            .collect();
        rows.extend(
            self.threads
                .iter()
                .enumerate()
                .filter(|(_, thread)| !self.view.is_pinned(&thread.id) && keeps(thread))
                .map(|(index, _)| ListRow::Chat(index)),
        );
        if self.view.searched() {
            let found = self.view.found.1.len().min(SHOWN_FOUND);
            rows.extend((0..found).map(ListRow::Found));
        }
        rows
    }

    /// The chat a row stands for.
    pub fn row_thread(&self, row: ListRow) -> Option<&str> {
        match row {
            ListRow::Chat(index) => self.threads.get(index).map(|thread| thread.id.as_str()),
            ListRow::Found(index) => self
                .view
                .found
                .1
                .get(index)
                .map(|found| found.thread_id.as_str()),
        }
    }

    pub fn chosen_row(&self) -> Option<ListRow> {
        self.rows().get(self.selected).copied()
    }

    /// The chosen row's chat id.
    pub fn chosen(&self) -> Option<String> {
        self.chosen_row()
            .and_then(|row| self.row_thread(row))
            .map(str::to_owned)
    }

    /// The chosen chat as listed, when it is one of the listed chats.
    pub fn chosen_thread(&self) -> Option<&Thread> {
        match self.chosen_row()? {
            ListRow::Chat(index) => self.threads.get(index),
            ListRow::Found(_) => None,
        }
    }

    /// Keeps the choice on a row after the rows changed.
    pub fn clamp(&mut self) {
        self.selected = self.selected.min(self.rows().len().saturating_sub(1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn thread(id: &str, title: &str) -> Thread {
        Thread {
            id: id.into(),
            source: "tui".into(),
            created_at: 0,
            title: Some(title.into()),
            active_at: 0,
            parent_thread_id: None,
            agent: None,
            name: None,
            project: None,
            temporary: false,
            owner: None,
            unread: false,
            pulls: Vec::new(),
            branch: None,
        }
    }

    /// Pinned chats lead in pin order, a query keeps the titles that hold it, and the
    /// messages found follow only once the core answered for the words in the box.
    #[test]
    fn rows_put_pins_first_and_follow_the_query() {
        let threads = vec![
            thread("a", "Fix the parser"),
            thread("b", "Release notes"),
            thread("c", "Parser tests"),
        ];
        let mut list = ThreadList::new(threads, Some("b"), vec!["c".into()]);
        assert_eq!(
            list.rows(),
            [ListRow::Chat(2), ListRow::Chat(0), ListRow::Chat(1)]
        );
        assert_eq!(list.chosen().as_deref(), Some("b"));
        list.view.query = Some("PARSER ".into());
        assert_eq!(list.rows(), [ListRow::Chat(2), ListRow::Chat(0)]);
        assert_eq!(list.view.to_search().as_deref(), Some("PARSER"));
        let found = Found {
            thread_id: "z".into(),
            title: None,
            sequence: 3,
            snippet: "the parser broke".into(),
        };
        list.view.found = ("PARSER".into(), vec![found]);
        assert_eq!(list.view.to_search(), None);
        assert_eq!(list.rows().last(), Some(&ListRow::Found(0)));
        list.view.query = Some("PARSERS".into());
        assert!(!list.rows().contains(&ListRow::Found(0)));
    }
}
