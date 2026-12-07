//! The provider contract's calls: about a kind of model provider a plugin brings, not
//! about a project, so a call runs in the plugin's own confinement, in its folder.

use std::sync::Arc;

use dusk_protocol::plugin::{
    KindSpec, Tier,
    contract::{Call, ContractError},
};

use super::{Contracts, Served, call, failed};

/// A kind a plugin that is on brings, and the plugin that answers its calls.
#[derive(Clone)]
pub struct ServedKind {
    pub id: String,
    pub spec: KindSpec,
    pub served: Arc<Served>,
}

impl Contracts {
    /// The kinds the plugins bring; a kind two plugins bring goes to the best tier, then
    /// the name, as a forge host does.
    pub fn provider_kinds(&self) -> Vec<ServedKind> {
        let mut served: Vec<Arc<Served>> = self.served.read().clone();
        served.sort_by(|a, b| (rank(a.tier), &a.plugin).cmp(&(rank(b.tier), &b.plugin)));
        let mut kinds: Vec<ServedKind> = Vec::new();
        for plugin in served {
            let Some(provider) = &plugin.provides.provider else {
                continue;
            };
            for (id, spec) in &provider.kinds {
                if kinds.iter().all(|kind| kind.id != *id) {
                    kinds.push(ServedKind {
                        id: id.clone(),
                        spec: spec.clone(),
                        served: Arc::clone(&plugin),
                    });
                }
            }
        }
        kinds
    }

    /// Asks `served` for `op` of the provider contract. The answer's `ok` is untrusted:
    /// the caller reads it in its operation's shape.
    pub async fn call_provider(
        &self,
        served: &Served,
        op: &str,
        args: serde_json::Value,
    ) -> Result<serde_json::Value, ContractError> {
        let Some(version) = super::version(&served.provides, "provider") else {
            return Err(failed(format!(
                "{} speaks no version of the provider contract this duskcode does",
                served.plugin
            )));
        };
        let asked = (served.plugin.clone(), op.to_owned());
        if self.unsupported.lock().contains(&asked) {
            return Err(ContractError {
                kind: dusk_protocol::plugin::contract::ErrorKind::Unsupported,
                message: format!("{} does not support {op}", served.plugin),
                hint: String::new(),
            });
        }
        let Some(folder) = served.isolation.data().to_str() else {
            return Err(failed("the plugin's data folder is not UTF-8 text".into()));
        };
        let call = Call {
            contract: "provider".to_owned(),
            version,
            op: op.to_owned(),
            folder: folder.to_owned(),
            args,
        };
        let answer = call::run(served, &call, None).await;
        self.answer(served, op, asked.clone(), answer)
            .map_err(|mut error| {
                // The caller falls back to its own way for an operation left out.
                if self.unsupported.lock().contains(&asked) {
                    error.kind = dusk_protocol::plugin::contract::ErrorKind::Unsupported;
                }
                error
            })
    }
}

fn rank(tier: Tier) -> u8 {
    super::route::rank(tier)
}
