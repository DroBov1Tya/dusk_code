//! A store listing's files, opened from the Workshop with Ctrl+F: the list the core
//! checked, and one text file of it to read. Esc goes back to the Workshop as it was.

use dusk_protocol::plugin::Contents;

use super::{super::Viewer, Workshop};

pub struct ContentsView {
    /// The Workshop it was opened from, shown again on Esc.
    pub back: Box<Workshop>,
    pub source: String,
    pub name: String,
    /// `None` while the core reads them.
    pub contents: Option<Contents>,
    pub selected: usize,
    pub viewer: Option<Viewer>,
    pub error: Option<String>,
    pub hits: Vec<(u16, usize)>,
}

impl ContentsView {
    pub fn new(back: Box<Workshop>, source: String, name: String) -> Self {
        Self {
            back,
            source,
            name,
            contents: None,
            selected: 0,
            viewer: None,
            error: None,
            hits: Vec::new(),
        }
    }

    pub fn count(&self) -> usize {
        self.contents
            .as_ref()
            .map_or(0, |contents| contents.files.len())
    }
}
