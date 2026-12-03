//! `/graph`: what the user asks the agent to describe.

/// What `/graph` asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GraphAsk {
    /// Every file that has no record yet.
    Project,
    /// Only the files whose record is stale.
    Update,
    /// One file, or the files under a folder.
    Path(String),
    /// Nothing of the agent: the client shows the graph.
    Show,
}

/// Longest path `/graph` takes, in characters.
const MAX_PATH_CHARS: usize = 1024;

impl GraphAsk {
    /// Reads the text after `/graph`: nothing for the project, `update` (or `stale`,
    /// `refresh`) for the stale files, `show` (or `view`, `open`) for the client's view,
    /// anything else is a path. A path named like one of those words is given with `./`
    /// before it.
    pub fn parse(argument: Option<&str>) -> Result<Self, String> {
        let text = argument.unwrap_or_default().trim();
        if text.is_empty() {
            return Ok(Self::Project);
        }
        if ["update", "stale", "refresh"].contains(&text.to_lowercase().as_str()) {
            return Ok(Self::Update);
        }
        if ["show", "view", "open"].contains(&text.to_lowercase().as_str()) {
            return Ok(Self::Show);
        }
        if text.chars().count() > MAX_PATH_CHARS {
            return Err(format!(
                "the path is longer than {MAX_PATH_CHARS} characters"
            ));
        }
        if text.chars().any(char::is_control) {
            return Err("the path has a control character".into());
        }
        let path = text.trim_matches(['"', '\'', '`']);
        let path = path
            .strip_prefix("./")
            .unwrap_or(path)
            .trim_end_matches('/');
        if path.is_empty() || path == "." {
            return Ok(Self::Project);
        }
        Ok(Self::Path(path.to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::GraphAsk;

    #[test]
    fn nothing_is_the_project_a_word_is_update_and_the_rest_is_a_path() {
        assert_eq!(GraphAsk::parse(None), Ok(GraphAsk::Project));
        assert_eq!(GraphAsk::parse(Some("   ")), Ok(GraphAsk::Project));
        assert_eq!(GraphAsk::parse(Some(".")), Ok(GraphAsk::Project));
        assert_eq!(GraphAsk::parse(Some("./")), Ok(GraphAsk::Project));
        for word in ["update", "UPDATE", " stale ", "refresh"] {
            assert_eq!(GraphAsk::parse(Some(word)), Ok(GraphAsk::Update), "{word}");
        }
        for word in ["show", "View", "open"] {
            assert_eq!(GraphAsk::parse(Some(word)), Ok(GraphAsk::Show), "{word}");
        }
        assert_eq!(
            GraphAsk::parse(Some("src/tools/")),
            Ok(GraphAsk::Path("src/tools".into()))
        );
        assert_eq!(
            GraphAsk::parse(Some("`./src/main.rs`")),
            Ok(GraphAsk::Path("src/main.rs".into()))
        );
        // A folder called `update` is reached with `./`.
        assert_eq!(
            GraphAsk::parse(Some("./update")),
            Ok(GraphAsk::Path("update".into()))
        );
        assert_eq!(
            GraphAsk::parse(Some("my docs/a b.md")),
            Ok(GraphAsk::Path("my docs/a b.md".into()))
        );
        assert!(GraphAsk::parse(Some("a\u{7}b")).is_err());
        assert!(GraphAsk::parse(Some(&"x".repeat(2000))).is_err());
    }
}
