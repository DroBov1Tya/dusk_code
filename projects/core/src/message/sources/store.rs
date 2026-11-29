//! Keeping a chat's sources: the files in its `sources` folder and the tags that name them.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, ensure};
use uuid::Uuid;

use crate::{
    catalog::mentions::{ME, Mentions},
    init::{create_private_dir, files::read_regular},
    state::{
        Source, State,
        artifacts::{ArtifactStore, Card, MAX_AUDIO_BYTES},
    },
};
use dusk_protocol::config::find as find_mentions;
use dusk_protocol::thread::{Part, SourceChunk, sound_tag, source_tag, split, wrap};

use super::{
    block::{HEADER, Sent, SourceBlock, again_line, attach},
    paths::file_paths,
    picture::is_picture,
    reader::read_chunk,
};

/// Whether the text of a sent message may name files of this machine: a path in it, or
/// an `@` mention that brings the profile's files or a snippet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostFiles {
    Taken,
    /// A path and a mention stay the words they are.
    Left,
}

pub(crate) const FOLDER: &str = "sources";
/// Larger files are refused; a chat folder is not a backup.
const MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;

/// Letters, digits and `.-_` stay, so a name is safe in a path and in a tag.
pub(crate) fn clean_name(name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    match clean.trim_start_matches('.') {
        "" => "file".into(),
        clean => clean.into(),
    }
}

/// The sources of one chat: its state, its workspace folder and its thread.
pub struct ThreadSources<'a> {
    pub state: &'a State,
    pub workspace: &'a Path,
    pub thread_id: &'a str,
}

impl ThreadSources<'_> {
    fn folder(&self) -> PathBuf {
        self.workspace.join(FOLDER)
    }

    pub(super) async fn store(&self, name: &str, bytes: &[u8]) -> Result<Source> {
        let folder = self.folder();
        create_private_dir(&folder)?;
        let source_id = Uuid::now_v7().to_string();
        // The end of the ID differs between sources added together.
        let tail = &source_id[source_id.len() - 6..];
        let file = format!("{tail}-{name}");
        tokio::fs::write(folder.join(&file), bytes)
            .await
            .context("write the source")?;
        let source = Source {
            source_id,
            name: name.to_owned(),
            file,
            bytes: bytes.len() as u64,
            pinned: false,
            delivered: false,
            plan: false,
        };
        self.state.add_source(self.thread_id, &source).await?;
        Ok(source)
    }

    /// `message` with every pasted block, and every picture it names by its full path,
    /// moved to a source and replaced by its tag. A terminal pastes a dropped file as its
    /// path, so this is how a screenshot reaches the model. A sound it names is copied to
    /// a card of `sounds`, for the chat to play, and keeps its path for the model.
    pub async fn keep_pastes(&self, message: &str, sounds: &ArtifactStore) -> Result<String> {
        self.kept(message, Some(sounds)).await
    }

    /// `message` with every pasted block moved to a source, and nothing else read: a
    /// path in it stays text.
    pub async fn keep_pasted_blocks(&self, message: &str) -> Result<String> {
        self.kept(message, None).await
    }

    /// The files the text names are taken when there is a store for their sounds.
    async fn kept(&self, message: &str, sounds: Option<&ArtifactStore>) -> Result<String> {
        let mut count = self.state.sources(self.thread_id).await?.len();
        let mut kept = String::new();
        for part in split(message) {
            match part {
                Part::Text(text) => match sounds {
                    Some(sounds) => kept.push_str(&self.keep_files(text, sounds).await?),
                    None => kept.push_str(text),
                },
                Part::Source(name) => kept.push_str(&source_tag(name)),
                Part::Sound { id, path } => kept.push_str(&sound_tag(id, path)),
                Part::Pasted(text) => {
                    count += 1;
                    let name = format!("pasted-{count}.txt");
                    let source = self.store(&name, text.as_bytes()).await?;
                    kept.push_str(&source_tag(&source.name));
                }
            }
        }
        Ok(kept)
    }

    /// `text` with each picture path in it replaced by the tag of the picture's copy, and
    /// each sound path by a tag of the sound's card and the path.
    async fn keep_files(&self, text: &str, sounds: &ArtifactStore) -> Result<String> {
        let mut kept = String::new();
        let mut from = 0;
        for (range, path) in file_paths(text) {
            let tag = if is_picture_file(&path).await {
                source_tag(&self.add_file(&path).await?.name)
            } else {
                match keep_sound(&path, sounds).await {
                    Ok(Some(card)) => sound_tag(&card.id, &path.display().to_string()),
                    Ok(None) => continue,
                    // The path stays text: the model can still read the file.
                    Err(error) => {
                        tracing::warn!("cannot keep a sound the user sent: {error:#}");
                        continue;
                    }
                }
            };
            kept.push_str(&text[from..range.start]);
            kept.push_str(&tag);
            from = range.end;
        }
        kept.push_str(&text[from..]);
        Ok(kept)
    }

    /// A picture a client sent as bytes, such as a browser's upload: only a PNG or a
    /// JPEG, by its first bytes, and under the protocol's cap.
    pub async fn add_picture(&self, name: &str, bytes: &[u8]) -> Result<Source> {
        ensure!(
            bytes.len() <= dusk_protocol::client::MAX_PICTURE_UPLOAD,
            "the picture is over {} MiB",
            dusk_protocol::client::MAX_PICTURE_UPLOAD / (1024 * 1024)
        );
        ensure!(
            is_picture(&bytes[..bytes.len().min(16)]),
            "only PNG and JPEG pictures can be sent"
        );
        // A browser may send a path; only its last part names the file.
        let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
        self.store(&clean_name(base), bytes).await
    }

    /// A copy of the file at `path` among the chat's sources.
    pub async fn add_file(&self, path: &Path) -> Result<Source> {
        let (name, bytes) = read_file(path).await?;
        self.store(&name, &bytes).await
    }

    /// `message` with each `@me` and `@name` it can resolve replaced by the tags of the
    /// sources that hold them. An unknown name stays text, as a handle would.
    pub async fn keep_mentions(&self, message: &str, mentions: &Mentions) -> Result<String> {
        let mut kept = String::new();
        for part in split(message) {
            match part {
                Part::Text(text) => kept.push_str(&self.mentions_in(text, mentions).await?),
                Part::Source(name) => kept.push_str(&source_tag(name)),
                Part::Sound { id, path } => kept.push_str(&sound_tag(id, path)),
                Part::Pasted(text) => kept.push_str(&wrap(text)),
            }
        }
        Ok(kept)
    }

    async fn mentions_in(&self, text: &str, mentions: &Mentions) -> Result<String> {
        let mut kept = String::new();
        let mut from = 0;
        for (range, name) in find_mentions(text) {
            let tags = self.mention(name, mentions).await?;
            if tags.is_empty() {
                continue;
            }
            kept.push_str(&text[from..range.start]);
            kept.push_str(&tags);
            from = range.end;
        }
        kept.push_str(&text[from..]);
        Ok(kept)
    }

    /// The tags of what one mention brings: the profile and its files marked to send,
    /// or a snippet.
    async fn mention(&self, name: &str, mentions: &Mentions) -> Result<String> {
        let mut tags = String::new();
        if name == ME {
            let profile = mentions.profile()?;
            if !profile.about.trim().is_empty() {
                let source = self.keep_once("me.md", profile.about.as_bytes()).await?;
                tags.push_str(&source_tag(&source.name));
            }
            for file in profile.files.iter().filter(|file| file.send) {
                let (name, bytes) = read_file(&file.path)
                    .await
                    .context("a file of the profile is gone; check it in the profile")?;
                tags.push_str(&source_tag(&self.keep_once(&name, &bytes).await?.name));
            }
        } else if let Some(text) = mentions.snippet(name) {
            let source = self
                .keep_once(&format!("{name}.md"), text.as_bytes())
                .await?;
            tags.push_str(&source_tag(&source.name));
        }
        Ok(tags)
    }

    /// A source of `bytes` named `name`; the chat's own copy when it already has one, so
    /// a profile named twice is read once. A copy sent before goes again with the
    /// message that names it now: an earlier message may be summed up by now.
    async fn keep_once(&self, name: &str, bytes: &[u8]) -> Result<Source> {
        let folder = self.folder();
        for mut source in self.state.sources(self.thread_id).await? {
            if source.name == name
                && source.bytes == bytes.len() as u64
                && tokio::fs::read(folder.join(&source.file))
                    .await
                    .is_ok_and(|kept| kept == bytes)
            {
                if source.delivered && !source.pinned {
                    let id = &source.source_id;
                    self.state.send_source_again(self.thread_id, id).await?;
                    source.delivered = false;
                }
                return Ok(source);
            }
        }
        self.store(name, bytes).await
    }

    /// The bytes of the picture source `id`, or without one the newest named `name`, as
    /// names repeat. Either is looked up among this chat's sources, never joined as a
    /// path, and only a PNG or a JPEG is given out.
    pub async fn picture(&self, name: &str, id: Option<&str>) -> Result<Vec<u8>> {
        let sources = self.state.sources(self.thread_id).await?;
        let source = match id {
            Some(id) => sources.iter().find(|source| source.source_id == id),
            None => sources.iter().rev().find(|source| source.name == name),
        }
        .context("this chat has no such source")?;
        ensure!(
            Path::new(&source.file).file_name() == Some(source.file.as_ref()),
            "the source's file is not in the sources folder"
        );
        ensure!(source.bytes <= MAX_FILE_BYTES, "the picture is over 64 MiB");
        let bytes = tokio::fs::read(self.folder().join(&source.file))
            .await
            .context("read the picture")?;
        ensure!(
            is_picture(&bytes[..bytes.len().min(16)]),
            "the source is not a PNG or JPEG picture"
        );
        Ok(bytes)
    }

    /// A part of the source `id` from byte `offset`, for a reader. The id is looked up
    /// among this chat's sources, never joined as a path.
    pub async fn chunk(&self, id: &str, offset: u64) -> Result<SourceChunk> {
        let sources = self.state.sources(self.thread_id).await?;
        let source = sources
            .iter()
            .find(|source| source.source_id == id)
            .context("this chat has no such source")?;
        ensure!(
            Path::new(&source.file).file_name() == Some(source.file.as_ref()),
            "the source's file is not in the sources folder"
        );
        let path = self.folder().join(&source.file);
        // A file read blocks; keep it off the loop's thread.
        tokio::task::spawn_blocking(move || read_chunk(&path, offset)).await?
    }

    pub async fn remove(&self, id: &str) -> Result<()> {
        if let Some(file) = self.state.remove_source(self.thread_id, id).await? {
            // The name came from `store`, and a file already gone is what was asked for.
            let _ = tokio::fs::remove_file(self.folder().join(file)).await;
        }
        Ok(())
    }

    /// What each user message adds of the sources it took to the model, read from their
    /// files for a request, by message ID. `with_pictures` is off for a model that
    /// refused them.
    pub async fn attach(
        &self,
        sent: &HashMap<String, Vec<Sent>>,
        with_pictures: bool,
    ) -> HashMap<String, SourceBlock> {
        let folder = self.folder();
        let mut attached = HashMap::new();
        for (message_id, sources) in sent {
            let mut block = SourceBlock {
                text: HEADER.to_owned(),
                pictures: Vec::new(),
            };
            for sent in sources {
                match sent.again {
                    true => block.text.push_str(&again_line(&sent.source.name)),
                    false => {
                        let path = folder.join(&sent.source.file);
                        attach(&mut block, &sent.source, &path, with_pictures).await;
                    }
                }
            }
            attached.insert(message_id.clone(), block);
        }
        attached
    }
}

/// A file's clean name and bytes, refused when it is not a file or is too large.
async fn read_file(path: &Path) -> Result<(String, Vec<u8>)> {
    let metadata = tokio::fs::metadata(path)
        .await
        .with_context(|| format!("cannot read {}", path.display()))?;
    ensure!(metadata.is_file(), "{} is not a file", path.display());
    ensure!(metadata.len() <= MAX_FILE_BYTES, "the file is over 64 MiB");
    let bytes = tokio::fs::read(path).await.context("read the file")?;
    let name = path
        .file_name()
        .map_or("file".into(), |name| clean_name(&name.to_string_lossy()));
    Ok((name, bytes))
}

/// A copy of the sound at `path` as a card; none when the file is no sound.
async fn keep_sound(path: &Path, sounds: &ArtifactStore) -> Result<Option<Card>> {
    let owned = path.to_owned();
    let bytes =
        tokio::task::spawn_blocking(move || read_regular(&owned, MAX_AUDIO_BYTES as u64)).await??;
    if !crate::tools::is_sound(&bytes) {
        return Ok(None);
    }
    crate::tools::save_sound(sounds, &bytes, None).map(Some)
}

async fn is_picture_file(path: &Path) -> bool {
    use tokio::io::AsyncReadExt;
    let Ok(mut file) = tokio::fs::File::open(path).await else {
        return false;
    };
    let mut head = [0; 16];
    file.read(&mut head).await.is_ok_and(|_| is_picture(&head))
}
