//! The tabs open when the client last ran, kept beside the state database so the next
//! start opens them again. The file is the client's own: the shown tab's place on the
//! first line, then one thread id a line.

use std::path::PathBuf;

use crate::app::MAX_TABS;

/// Thread ids of the tabs in strip order, and the shown one's place among them.
pub type Tabs = (Vec<String>, usize);

pub struct SavedTabs {
    path: PathBuf,
    /// What the file holds, so an unchanged strip is not written again.
    written: Option<Tabs>,
}

impl SavedTabs {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            written: None,
        }
    }

    /// The tabs as last written; none when there is no file or it cannot be read.
    pub fn read(&mut self) -> Tabs {
        let tabs = match std::fs::read_to_string(&self.path) {
            Ok(text) => parse(&text),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Tabs::default(),
            Err(error) => {
                tracing::warn!("cannot read the saved tabs: {error}");
                Tabs::default()
            }
        };
        self.written = Some(tabs.clone());
        tabs
    }

    /// Writes the tabs when they changed. A file that cannot be written costs only the
    /// next start's tabs, so it is logged, not shown.
    pub fn keep(&mut self, tabs: Tabs) {
        if self.written.as_ref() == Some(&tabs) {
            return;
        }
        let text = format(&tabs);
        let partial = self.path.with_extension("partial");
        let written =
            std::fs::write(&partial, text).and_then(|()| std::fs::rename(&partial, &self.path));
        if let Err(error) = written {
            tracing::warn!("cannot save the open tabs: {error}");
        }
        self.written = Some(tabs);
    }
}

fn format((threads, shown): &Tabs) -> String {
    let mut text = format!("{shown}\n");
    for thread_id in threads {
        text.push_str(thread_id);
        text.push('\n');
    }
    text
}

/// The file is the user's to edit or break: odd lines are skipped, at most `MAX_TABS`
/// threads are taken, each once, and a shown place past them falls back to the first.
fn parse(text: &str) -> Tabs {
    let mut lines = text.lines().map(str::trim);
    let shown = lines.next().and_then(|line| line.parse().ok()).unwrap_or(0);
    let mut threads: Vec<String> = Vec::new();
    for line in lines {
        let fits = !line.is_empty()
            && line.len() <= 64
            && line
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
        if fits && !threads.iter().any(|known| known == line) {
            threads.push(line.to_owned());
        }
        if threads.len() == MAX_TABS {
            break;
        }
    }
    let shown = if shown < threads.len() { shown } else { 0 };
    (threads, shown)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_tabs_read_back_and_a_broken_file_opens_what_it_can() {
        let tabs = (vec!["a-1".to_owned(), "b_2".to_owned()], 1);
        assert_eq!(parse(&format(&tabs)), tabs);

        let broken = "9\n\nc\n../etc\nc\nd e\nd\ne\nf\ng\nh\n";
        let (threads, shown) = parse(broken);
        assert_eq!(threads, ["c", "d", "e", "f", "g"]);
        assert_eq!(shown, 0);
        assert_eq!(parse(""), Tabs::default());
    }

    #[test]
    fn the_file_is_written_only_when_the_tabs_change() {
        let dir = std::env::temp_dir().join(format!("dusk-tabs-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a temporary folder");
        let path = dir.join("state.tui-tabs");
        let mut saved = SavedTabs::new(path.clone());
        assert_eq!(saved.read(), Tabs::default());

        saved.keep((vec!["a".into(), "b".into()], 1));
        assert_eq!(
            std::fs::read_to_string(&path).expect("written"),
            "1\na\nb\n"
        );
        std::fs::remove_file(&path).expect("removed");
        saved.keep((vec!["a".into(), "b".into()], 1));
        assert!(!path.exists(), "unchanged tabs are not written again");

        assert_eq!(SavedTabs::new(path.clone()).read(), Tabs::default());
        saved.keep((vec!["b".into()], 0));
        assert_eq!(SavedTabs::new(path).read(), (vec!["b".into()], 0));
        let _ = std::fs::remove_dir_all(dir);
    }
}
