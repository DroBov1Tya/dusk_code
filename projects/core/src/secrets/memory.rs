//! A store in memory, for tests.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, LazyLock},
};

use super::{SecretStore, check_name};
use anyhow::Result;

/// A store in memory, for tests.
#[derive(Default)]
pub struct MemoryStore(parking_lot::Mutex<HashMap<String, String>>);

/// The store of a config folder in this process: the same one each time it is asked for.
pub(super) fn for_folder(root: &Path) -> Arc<dyn SecretStore> {
    static STORES: LazyLock<parking_lot::Mutex<HashMap<PathBuf, Arc<MemoryStore>>>> =
        LazyLock::new(Default::default);
    Arc::clone(STORES.lock().entry(root.to_path_buf()).or_default()) as Arc<dyn SecretStore>
}

impl SecretStore for MemoryStore {
    fn get(&self, name: &str) -> Result<Option<String>> {
        check_name(name)?;
        Ok(self.0.lock().get(name).cloned())
    }

    fn set(&self, name: &str, value: &str) -> Result<()> {
        check_name(name)?;
        self.0.lock().insert(name.to_owned(), value.to_owned());
        Ok(())
    }

    fn delete(&self, name: &str) -> Result<()> {
        self.0.lock().remove(name);
        Ok(())
    }
}
