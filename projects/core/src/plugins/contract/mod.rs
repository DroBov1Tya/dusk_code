//! Contracts: the core asks a plugin's contract program for one answer of a domain it
//! serves, such as a forge's pull requests. The program runs once per call, confined to
//! that call's project, so a project folder is a per-call grant, never a standing one.
//!
//! - `call`: one call, from the confinement to the result line;
//! - `forge`: a forge answer checked against the remote it is about;
//! - `provider`: the calls about a plugin's kinds of model provider, which have no project;
//! - `untrusted`: text from a program made plain and capped.

mod call;
pub mod forge;
pub mod provider;
pub mod route;
pub mod untrusted;

#[cfg(test)]
mod tests;

use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};

use dusk_protocol::plugin::{
    Provides, Tier,
    contract::{Call, ContractError, ErrorKind},
};
use parking_lot::{Mutex, RwLock};
use tokio::sync::Semaphore;
use tracing::debug;

use super::Isolation;

/// At most this many calls of one plugin run at once; more wait for a slot.
const SLOTS: usize = 4;

/// A plugin that is on and serves contracts.
pub struct Served {
    pub plugin: String,
    pub tier: Tier,
    pub provides: Provides,
    pub command: Vec<String>,
    /// Its programs' confinement; each call narrows a copy to one project.
    pub isolation: Isolation,
    slots: Arc<Semaphore>,
}

impl Served {
    pub fn new(
        plugin: String,
        tier: Tier,
        provides: Provides,
        command: Vec<String>,
        isolation: Isolation,
    ) -> Self {
        Self {
            plugin,
            tier,
            provides,
            command,
            isolation,
            slots: Arc::new(Semaphore::new(SLOTS)),
        }
    }

    /// What changes the routing or the confinement of its calls.
    fn key(&self) -> (String, Vec<String>, String) {
        let hosts = self
            .provides
            .forge
            .as_ref()
            .map(|forge| forge.hosts.clone())
            .unwrap_or_default();
        (self.plugin.clone(), hosts, self.isolation.fingerprint())
    }
}

/// The plugins that serve contracts, and the way to call them.
#[derive(Default)]
pub struct Contracts {
    served: RwLock<Vec<Arc<Served>>>,
    revision: AtomicU64,
    /// (plugin, op) answered `unsupported` in this run; not asked again.
    unsupported: Mutex<BTreeSet<(String, String)>>,
}

impl Contracts {
    /// Replaces the plugins served. A plugin served before keeps its slots, so calls
    /// still running count against the same limit.
    pub fn set(&self, served: Vec<Served>) {
        let mut current = self.served.write();
        let old: BTreeSet<_> = current.iter().map(|served| served.key()).collect();
        let new: Vec<Arc<Served>> = served
            .into_iter()
            .map(|mut served| {
                if let Some(before) = current.iter().find(|old| old.plugin == served.plugin) {
                    served.slots = Arc::clone(&before.slots);
                }
                Arc::new(served)
            })
            .collect();
        if new
            .iter()
            .map(|served| served.key())
            .collect::<BTreeSet<_>>()
            != old
        {
            self.revision.fetch_add(1, Ordering::Relaxed);
            // An updated plugin may support what it did not.
            self.unsupported.lock().clear();
        }
        *current = new;
    }

    /// The plugin `host` of `contract` goes to: `chosen` when it serves the host, else
    /// the best tier, then the name.
    pub fn route(&self, contract: &str, host: &str, chosen: Option<&str>) -> Option<Arc<Served>> {
        route::route(&self.served.read(), chosen, contract, host).cloned()
    }

    /// The plugins that serve `host` of `contract`, by name.
    pub fn serving(&self, contract: &str, host: &str) -> Vec<String> {
        let mut names: Vec<String> = self
            .served
            .read()
            .iter()
            .filter(|served| {
                route::hosts(served, contract)
                    .iter()
                    .any(|name| name == host)
            })
            .map(|served| served.plugin.clone())
            .collect();
        names.sort();
        names
    }

    /// The forge hosts `plugin` serves.
    pub fn served_by(&self, plugin: &str) -> Vec<String> {
        self.served
            .read()
            .iter()
            .filter(|served| served.plugin == plugin)
            .flat_map(|served| route::hosts(served, "forge").to_vec())
            .collect()
    }

    /// Changes whenever a plugin, the hosts it serves or its confinement changes.
    pub fn revision(&self) -> u64 {
        self.revision.load(Ordering::Relaxed)
    }

    /// Asks `served` for `op` of `contract` about the project in `folder`; `others` are
    /// the other saved projects' folders, hidden from the call. The answer's `ok` is
    /// untrusted: the caller checks it in its operation's shape.
    pub async fn call(
        &self,
        served: &Served,
        contract: &str,
        op: &str,
        folder: &Path,
        others: &[PathBuf],
        args: serde_json::Value,
    ) -> Result<serde_json::Value, ContractError> {
        let Some(version) = version(&served.provides, contract) else {
            return Err(failed(format!(
                "{} speaks no version of the contract {contract} this duskcode does",
                served.plugin
            )));
        };
        let asked = (served.plugin.clone(), op.to_owned());
        if self.unsupported.lock().contains(&asked) {
            return Err(failed(format!("{} does not support {op}", served.plugin)));
        }
        let folder = folder
            .canonicalize()
            .map_err(|error| failed(format!("cannot resolve the project's folder: {error}")))?;
        let Some(text) = folder.to_str() else {
            return Err(failed("the project's folder is not UTF-8 text".into()));
        };
        let call = Call {
            contract: contract.to_owned(),
            version,
            op: op.to_owned(),
            folder: text.to_owned(),
            args,
        };
        let answer = call::run(served, &call, Some((&folder, others))).await;
        self.answer(served, op, asked, answer)
    }

    /// The `ok` of an answer, or its error made plain and capped.
    fn answer(
        &self,
        served: &Served,
        op: &str,
        asked: (String, String),
        answer: Result<dusk_protocol::plugin::contract::Answer, ContractError>,
    ) -> Result<serde_json::Value, ContractError> {
        let (mut error, said) = match answer {
            Ok(answer) => match (answer.ok, answer.error) {
                (Some(ok), None) => return Ok(ok),
                (None, Some(error)) => (error, true),
                _ => (
                    failed("its result held neither or both of ok and error".into()),
                    false,
                ),
            },
            Err(error) => (error, false),
        };
        error.message = untrusted::line(&error.message, 200);
        if op == "create_pull" && !said {
            // Its message is shown to the user, so it is only ever the program's own;
            // the core's reason goes to the debug log.
            debug!("{} {op}: {}", served.plugin, error.message);
            error.message.clear();
        }
        let hint = untrusted::line(&error.hint, 120);
        if hint != error.hint {
            // A hint is shown as a command to type: a cut one would mislead.
            error.hint.clear();
        }
        match error.kind {
            ErrorKind::Unsupported => {
                debug!("plugin {} does not support {op}", served.plugin);
                self.unsupported.lock().insert(asked);
                error.kind = ErrorKind::Failed;
            }
            // A pull just made cannot be missing.
            ErrorKind::NotFound if op == "create_pull" => error.kind = ErrorKind::Failed,
            ErrorKind::Other => error.kind = ErrorKind::Failed,
            _ => {}
        }
        Err(error)
    }
}

/// The highest version of `contract` both the plugin and this core speak.
fn version(provides: &Provides, contract: &str) -> Option<u32> {
    use dusk_protocol::plugin::contract::forge::VERSIONS;
    use dusk_protocol::plugin::contract::provider;
    let (spoken, known) = match contract {
        "forge" => (&provides.forge.as_ref()?.versions, &VERSIONS[..]),
        "provider" => (
            &provides.provider.as_ref()?.versions,
            &provider::VERSIONS[..],
        ),
        _ => return None,
    };
    spoken
        .iter()
        .filter(|version| known.contains(version))
        .max()
        .copied()
}

/// A `failed` answer; `message` goes to the debug log only.
fn failed(message: String) -> ContractError {
    ContractError {
        kind: ErrorKind::Failed,
        message,
        hint: String::new(),
    }
}
