//! What each thread last saw of a file: the hash of its bytes when the thread read it
//! with `read_file` or wrote it with an edit tool. An edit is refused for a file the
//! thread never saw, and for one that is no longer what it saw. Only in memory, for this
//! run of the core: after a restart a file is read again before it is changed.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::LazyLock,
};

use dusk_protocol::text::sha256_hex;
use parking_lot::Mutex;

/// Files remembered across all threads; the least recently noted go first.
const MAX_FILES: usize = 8192;

#[derive(Default)]
struct Known {
    /// By thread and resolved path: the hash, and when it was noted.
    files: HashMap<(String, PathBuf), (String, u64)>,
    clock: u64,
}

static KNOWN: LazyLock<Mutex<Known>> = LazyLock::new(Mutex::default);

/// How a file on disk stands to what the thread saw of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seen {
    /// The thread never read it.
    Never,
    /// It changed since the thread read or wrote it.
    Changed,
    /// It is what the thread saw.
    Same,
}

/// Notes `bytes` as the contents of `path` the thread now knows.
pub fn note(thread_id: &str, path: &Path, bytes: &[u8]) {
    let mut known = KNOWN.lock();
    known.clock += 1;
    let entry = (sha256_hex(bytes), known.clock);
    known
        .files
        .insert((thread_id.to_owned(), path.to_owned()), entry);
    if known.files.len() > MAX_FILES {
        let oldest = known
            .files
            .iter()
            .min_by_key(|(_, (_, noted))| *noted)
            .map(|(key, _)| key.clone());
        if let Some(oldest) = oldest {
            known.files.remove(&oldest);
        }
    }
}

/// Whether `bytes`, the file as it is now, is what the thread saw.
pub fn check(thread_id: &str, path: &Path, bytes: &[u8]) -> Seen {
    let known = KNOWN.lock();
    match known.files.get(&(thread_id.to_owned(), path.to_owned())) {
        None => Seen::Never,
        Some((hash, _)) if *hash == sha256_hex(bytes) => Seen::Same,
        Some(_) => Seen::Changed,
    }
}
