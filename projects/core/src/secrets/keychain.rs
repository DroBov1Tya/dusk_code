//! The machine's keychain: one item, the vault, through the keyring crate. On macOS the
//! vault is kept by `/usr/bin/security` instead (see `security_tool`), so an update of
//! duskcode is not asked for it again; the keyring crate still reads what older versions made.

use std::{path::Path, sync::Arc};

use crate::init::paths::Paths;

#[cfg(target_os = "macos")]
use anyhow::ensure;
use anyhow::{Result, anyhow};
use sha2::{Digest, Sha256};
use tracing::warn;

#[cfg(target_os = "macos")]
use super::security_tool;
use super::{
    HUGGINGFACE, SecretStore, provider_key,
    vault::{Backend, Vault},
};

const SERVICE: &str = "duskcode";
/// The name of the one item that holds every secret.
const VAULT_ITEM: &str = "vault";
/// No vault has more parts than this in a slot; a search for leftovers stops here.
#[cfg(target_os = "macos")]
const MOST_PARTS: usize = 1000;

pub struct Keychain;

/// Asks for the system keychain for every folder, not only the standard one: for a second
/// install under another HOME, which gets a service of its own.
const OPT_IN: &str = "DUSK_SECRETS";

/// The keychain service of the config folder of `paths`, or `None` when its secrets stay out
/// of the keychain. Only a layout a client made from HOME qualifies (`Paths::from_home`; never
/// tests or evals, which use `Paths::new`), and of those only the standard folder of the
/// account, `~/.config/duskcode` in its own home, gets the standard service. Any other
/// folder, such as one under a throwaway HOME for screenshots, keeps its keys in its config
/// file, unless `DUSK_SECRETS=keychain` asks for a service of its own, so that a second
/// install never shares or deletes the keys of the first.
pub(super) fn service(paths: &Paths) -> Option<String> {
    if !paths.may_use_keychain() {
        return None;
    }
    let root = paths.config_root();
    // A link or a relative path to the same folder is the same install.
    let root = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let standard = crate::init::paths::standard_config_root()
        .map(|path| std::fs::canonicalize(&path).unwrap_or(path));
    if standard.as_deref() == Some(root.as_path()) {
        return Some(SERVICE.to_owned());
    }
    if std::env::var(OPT_IN).as_deref() != Ok("keychain") {
        return None;
    }
    let digest = Sha256::digest(root.as_os_str().as_encoded_bytes());
    let short = dusk_protocol::text::hex(&digest[..4]);
    Some(format!("{SERVICE}-{short}"))
}

/// The names items of older versions may have: the fixed ones and one for each provider of the
/// config file, which names them even though it no longer holds their keys.
fn legacy_names(root: &Path) -> Vec<String> {
    use dusk_protocol::config::{STT_KEY, TTS_KEY};
    let mut names = vec![
        HUGGINGFACE.to_owned(),
        STT_KEY.to_owned(),
        TTS_KEY.to_owned(),
    ];
    if let Ok(config) = crate::config::Config::load_from(root.join("config.yml")) {
        names.extend(config.providers().keys().map(|name| provider_key(name)));
    }
    names
}

struct KeyringBackend {
    service: String,
}

impl KeyringBackend {
    fn entry(&self, item: &str) -> Result<keyring::Entry> {
        keyring::Entry::new(&self.service, item).map_err(|error| anyhow!("keychain: {error}"))
    }

    fn read_item(&self, item: &str) -> Result<Option<String>> {
        match self.entry(item)?.get_password() {
            Ok(value) => Ok(Some(value)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(anyhow!("cannot read {item} from the keychain: {error}")),
        }
    }

    fn delete_item(&self, item: &str) -> Result<()> {
        self.delete_existing(item).map(|_| ())
    }

    /// Deletes the item and says whether there was one.
    fn delete_existing(&self, item: &str) -> Result<bool> {
        match self.entry(item)?.delete_credential() {
            Ok(()) => Ok(true),
            Err(keyring::Error::NoEntry) => Ok(false),
            Err(error) => Err(anyhow!("cannot delete {item} from the keychain: {error}")),
        }
    }
}

#[cfg(target_os = "macos")]
impl KeyringBackend {
    /// The vault the security tool keeps. With none yet, the vault an older version made is
    /// read by this program, which macOS may ask about one last time, and handed to the
    /// tool; the old item goes only once the tool holds what it held.
    fn read_vault(&self) -> Result<Option<String>> {
        if let Some(text) = security_tool::read(&self.service)? {
            return Ok(Some(text));
        }
        let Some(old) = self.read_item(VAULT_ITEM)? else {
            return Ok(None);
        };
        match self.write_vault(&old) {
            Ok(()) => {
                if let Err(error) = self.delete_item(VAULT_ITEM) {
                    warn!("the old keychain item of the vault stays: {error:#}");
                }
            }
            // The keys are still usable from the old item; the next run tries again.
            Err(error) => warn!("the vault was not moved to the security tool: {error:#}"),
        }
        Ok(Some(old))
    }

    fn write_vault(&self, text: &str) -> Result<()> {
        let head = security_tool::write(&self.service, text)
            .map_err(|error| anyhow!("cannot write the vault to the keychain: {error:#}"))?;
        ensure!(
            security_tool::read(&self.service)?.as_deref() == Some(text),
            "the keychain did not keep what was written"
        );
        // What the last change left: the other slot, and this slot's parts past the new end.
        for slot in security_tool::SLOTS {
            let from = if slot == head.slot { head.count } else { 0 };
            self.forget_parts(slot, from);
        }
        Ok(())
    }

    /// Deletes the parts of `slot` from `from` on, up to the first that is not there.
    fn forget_parts(&self, slot: char, from: usize) {
        for index in from..MOST_PARTS {
            match self.delete_existing(&security_tool::part_name(slot, index)) {
                Ok(true) => {}
                Ok(false) => break,
                Err(error) => {
                    warn!("an old part of the vault stays in the keychain: {error:#}");
                    break;
                }
            }
        }
    }
}

impl Backend for KeyringBackend {
    #[cfg(target_os = "macos")]
    fn read(&self) -> Result<Option<String>> {
        self.read_vault()
    }

    #[cfg(target_os = "macos")]
    fn write(&self, text: &str) -> Result<()> {
        self.write_vault(text)
    }

    #[cfg(not(target_os = "macos"))]
    fn read(&self) -> Result<Option<String>> {
        self.read_item(VAULT_ITEM)
    }

    #[cfg(not(target_os = "macos"))]
    fn write(&self, text: &str) -> Result<()> {
        self.entry(VAULT_ITEM)?
            .set_password(text)
            .map_err(|error| anyhow!("cannot write the vault to the keychain: {error}"))
    }

    fn legacy(&self, name: &str) -> Result<Option<String>> {
        self.read_item(name)
    }

    fn forget_legacy(&self, name: &str) -> Result<()> {
        self.delete_item(name)
    }
}

impl Keychain {
    /// The machine's keychain under `service` for the config folder `root`, or `None` when
    /// it has none or cannot open it. Nothing is read yet: the keychain is asked on the first
    /// secret.
    pub(super) fn open(root: &Path, service: String) -> Option<Arc<dyn SecretStore>> {
        match keyring::Entry::store_status() {
            Ok(()) => {
                let backend = KeyringBackend { service };
                Some(Arc::new(Vault::new(
                    Box::new(backend),
                    legacy_names(root),
                    Some(root.join("secrets.lock")),
                )))
            }
            Err(error) => {
                warn!("no system keychain; keys cannot be moved out of the config file: {error}");
                None
            }
        }
    }

    /// Deletes the vault and every old item kept under `service` for the config folder
    /// `root`; reports what stays.
    pub(super) fn erase(root: &Path, service: String) -> Result<()> {
        if keyring::Entry::store_status().is_err() {
            return Ok(());
        }
        let backend = KeyringBackend { service };
        let mut left: Vec<String> = Vec::new();
        #[cfg(target_os = "macos")]
        {
            // The head first: without it the parts are no vault.
            if backend.delete_item(security_tool::HEAD).is_err() {
                left.push(security_tool::HEAD.to_owned());
            }
            for slot in security_tool::SLOTS {
                backend.forget_parts(slot, 0);
            }
        }
        for item in std::iter::once(VAULT_ITEM.to_owned()).chain(legacy_names(root)) {
            if backend.delete_item(&item).is_err() {
                left.push(item);
            }
        }
        anyhow::ensure!(
            left.is_empty(),
            "these stay in the keychain: {}",
            left.join(", ")
        );
        Ok(())
    }
}
