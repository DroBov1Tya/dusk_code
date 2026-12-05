//! `/graph`: asks the agent to describe the project into its graph. The core builds no
//! graph: the command only starts a turn with the instruction (`internal/GRAPH.md`) and
//! what to describe, and the agent writes with the `project_graph` tool.

use anyhow::Result;
use dusk_protocol::project::GraphAsk;

use crate::runtime::{ThreadEvent, agent::Agent};

pub async fn run(agent: &Agent, argument: Option<&str>) {
    let started = async {
        let message = instruction(argument)?;
        agent
            .state
            .add_user_pending(&agent.thread_id, &message)
            .await?;
        anyhow::Ok(())
    };
    if let Err(error) = started.await {
        agent.emit(ThreadEvent::Rejected {
            reason: format!("{error:#}"),
        });
    }
}

/// The message that starts the turn. It never starts with `/`, so it is not taken for a
/// command again.
pub fn instruction(argument: Option<&str>) -> Result<String> {
    let ask = GraphAsk::parse(argument).map_err(|error| anyhow::anyhow!("/graph: {error}"))?;
    let scope = match &ask {
        GraphAsk::Project => "every file of the project that has no record yet.".to_owned(),
        GraphAsk::Update => "only the files `status` lists as stale: read each again and \
                             record it anew. Leave the others."
            .to_owned(),
        // The path is the user's own text, quoted as data.
        GraphAsk::Path(path) => format!(
            "only `{}`: that file, or every file under that folder (give it to `status` as \
             `path`). Record a file again even when it has a record.",
            path.replace('`', "'")
        ),
        GraphAsk::Show => anyhow::bail!("/graph show opens the graph in the client"),
    };
    let prompt = crate::release::resources::text("internal/GRAPH.md")?;
    Ok(prompt.trim().replace("{scope}", &scope))
}

#[cfg(test)]
mod tests {
    use super::instruction;

    #[test]
    fn the_instruction_names_its_scope_and_is_no_command() {
        let whole = instruction(None).unwrap();
        assert!(whole.starts_with("Describe this project"), "{whole}");
        assert!(whole.contains("Scope: every file of the project that has no record yet."));
        assert!(!whole.contains("{scope}"));
        let stale = instruction(Some("update")).unwrap();
        assert!(stale.contains("Scope: only the files `status` lists as stale"));
        let one = instruction(Some("src/`x`/")).unwrap();
        assert!(one.contains("Scope: only `src/'x'`:"), "{one}");
        assert!(instruction(Some("a\u{1}b")).is_err());
        // Short enough to be sent with every step of the turn it starts.
        assert!(whole.len() < 2400, "{}", whole.len());
    }
}
