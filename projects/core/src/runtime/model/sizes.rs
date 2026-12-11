//! The models each provider listed last, and the sizes they came with, kept on disk: a
//! model chosen again, or a chat opened on it after a restart, has its window at once
//! rather than the unknown one until its provider's catalogue is read again.

use std::{
    collections::{BTreeMap, HashMap},
    path::PathBuf,
    sync::Arc,
};

use parking_lot::{Mutex, RwLock};
use serde::{Deserialize, Serialize};
use tracing::warn;

use crate::providers::Model;

#[derive(Default)]
pub(super) struct Sizes {
    /// Where the sizes are kept; none keeps them in memory alone.
    file: RwLock<Option<PathBuf>>,
    /// Sizes by `provider/model`.
    known: RwLock<BTreeMap<String, Sized>>,
    /// What each provider listed last in this run, for a switch to take without asking.
    catalogues: RwLock<HashMap<String, Vec<Model>>>,
    /// Held while the file is written, so the last write holds the latest sizes.
    writing: Arc<Mutex<()>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Sized {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    window: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    output: Option<u64>,
}

impl Sizes {
    /// Reads the sizes kept in `file`, and keeps the ones learned from now on there.
    pub(super) fn keep_in(&self, file: PathBuf) {
        match std::fs::read(&file) {
            Ok(bytes) => match serde_json::from_slice::<BTreeMap<String, Sized>>(&bytes) {
                Ok(kept) => {
                    let mut known = self.known.write();
                    for (name, sized) in kept {
                        known.entry(name).or_insert(sized);
                    }
                }
                Err(error) => warn!("cannot read {}: {error}", file.display()),
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => warn!("cannot read {}: {error}", file.display()),
        }
        *self.file.write() = Some(file);
    }

    /// The catalogue `provider` listed last in this run.
    pub(super) fn catalogue(&self, provider: &str) -> Option<Vec<Model>> {
        self.catalogues.read().get(provider).cloned()
    }

    /// `model` with the sizes it lacks as `provider` listed them last.
    pub(super) fn fill(&self, provider: &str, model: &mut Model) {
        let Some(sized) = self
            .known
            .read()
            .get(&format!("{provider}/{}", model.id))
            .copied()
        else {
            return;
        };
        model.context_window = model.context_window.or(sized.window);
        model.max_output = model.max_output.or(sized.output);
    }

    /// Takes what `provider` listed now; the file is written when a size changed.
    pub(super) fn note(&self, provider: &str, models: &[Model]) {
        self.catalogues
            .write()
            .insert(provider.to_owned(), models.to_vec());
        let mut changed = false;
        {
            let mut known = self.known.write();
            for model in models {
                if model.context_window.is_none() && model.max_output.is_none() {
                    continue;
                }
                let sized = Sized {
                    window: model.context_window,
                    output: model.max_output,
                };
                let name = format!("{provider}/{}", model.id);
                if known.get(&name) != Some(&sized) {
                    known.insert(name, sized);
                    changed = true;
                }
            }
        }
        if changed {
            self.save();
        }
    }

    /// Writes the sizes off the runtime's threads; the latest are read under the lock,
    /// so writes that overtake each other still leave the newest on disk.
    fn save(&self) {
        let Some(file) = self.file.read().clone() else {
            return;
        };
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            return;
        };
        let known = self.known.read().clone();
        let writing = Arc::clone(&self.writing);
        runtime.spawn_blocking(move || {
            let _held = writing.lock();
            let write = serde_json::to_vec_pretty(&known)
                .map_err(std::io::Error::other)
                .and_then(|bytes| {
                    let draft = file.with_extension("json.tmp");
                    std::fs::write(&draft, bytes)?;
                    std::fs::rename(&draft, &file)
                });
            if let Err(error) = write {
                warn!("cannot keep the model sizes in {}: {error}", file.display());
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(id: &str, window: Option<u64>) -> Model {
        Model {
            id: id.into(),
            context_window: window,
            max_output: None,
        }
    }

    #[tokio::test]
    async fn sizes_listed_once_are_known_after_a_restart() {
        let folder = crate::testing::temp_dir("model_sizes");
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("model-sizes.json");
        let sizes = Sizes::default();
        sizes.keep_in(file.clone());
        sizes.note("or", &[model("big", Some(1_000_000)), model("bare", None)]);
        // The write runs beside the runtime; wait for it.
        for _ in 0..100 {
            if file.exists() {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        let _held = sizes.writing.lock();

        let later = Sizes::default();
        later.keep_in(file);
        let mut big = model("big", None);
        later.fill("or", &mut big);
        assert_eq!(big.context_window, Some(1_000_000));
        let mut other = model("big", None);
        later.fill("another", &mut other);
        assert_eq!(other.context_window, None);
        assert!(later.catalogue("or").is_none());
        assert_eq!(sizes.catalogue("or").unwrap().len(), 2);
    }
}
