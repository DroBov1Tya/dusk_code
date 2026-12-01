//! Clearing every secret when duskcode is removed.

use anyhow::Result;

use crate::init::paths::Paths;

/// Deletes every secret duskcode keeps in the keychain for the config folder of `paths`: the
/// vault, and the items older versions made. It goes on past a failure and reports what is
/// left, so a removal is never stopped half way by a locked keychain. A folder whose secrets
/// stay out of the keychain (see `open`), and any test build, has nothing there to delete.
pub fn forget_all(paths: &Paths) -> Result<()> {
    #[cfg(test)]
    let service: Option<String> = {
        let _ = paths;
        None
    };
    #[cfg(not(test))]
    let service = super::keychain::service(paths);
    match service {
        Some(service) => super::Keychain::erase(paths.config_root(), service),
        None => Ok(()),
    }
}
