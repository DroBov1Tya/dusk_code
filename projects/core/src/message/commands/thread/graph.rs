//! `/graph`: has the agent describe a project into its graph. The core builds no graph:
//! a describe run (`client::serve`, `ProjectRequest::GraphDescribe`) starts a thread of
//! its own outside every chat and sends it the instruction made here (`internal/GRAPH.md`
//! with what to describe); the agent writes with the `project_graph` tool.

use anyhow::Result;
use dusk_protocol::project::GraphAsk;

/// The message that starts the run's turn. It never starts with `/`, so it is not taken
/// for a command.
pub fn instruction(ask: &GraphAsk) -> Result<String> {
    let scope = match ask {
        GraphAsk::Project => "every file of the project that has no record yet.".to_owned(),
        GraphAsk::Update => "only the files `status` lists as stale or with nodes without a \
                             summary: read each again and record it anew. Leave the others."
            .to_owned(),
        // The path is the user's own text, quoted as data.
        GraphAsk::Path(path) => format!(
            "only `{}`: that file, or every file under that folder (give it to `status` as \
             `path`). Record a file again even when it has a record.",
            path.replace('`', "'")
        ),
    };
    let prompt = crate::release::resources::text("internal/GRAPH.md")?;
    Ok(prompt.trim().replace("{scope}", &scope))
}

#[cfg(test)]
mod tests {
    use super::{GraphAsk, instruction};

    #[test]
    fn the_instruction_names_its_scope_and_is_no_command() {
        let whole = instruction(&GraphAsk::Project).unwrap();
        assert!(whole.starts_with("Describe this project"), "{whole}");
        assert!(whole.contains("Scope: every file of the project that has no record yet."));
        assert!(!whole.contains("{scope}"));
        // Nobody is there to say "continue": the run goes to the end of its scope.
        assert!(!whole.contains("continue"), "{whole}");
        let stale = instruction(&GraphAsk::Update).unwrap();
        assert!(stale.contains("Scope: only the files `status` lists as stale or with nodes"));
        let one = instruction(&GraphAsk::Path("src/`x`".into())).unwrap();
        assert!(one.contains("Scope: only `src/'x'`:"), "{one}");
        // Short enough to be sent with every step of the turn it starts.
        assert!(whole.len() < 2400, "{}", whole.len());
    }
}
