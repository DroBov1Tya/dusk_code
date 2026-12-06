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
}

/// Longest path `/graph` takes, in characters.
const MAX_PATH_CHARS: usize = 1024;

impl GraphAsk {
    /// Reads the text after `/graph`: nothing for the project, `update` (or `stale`,
    /// `refresh`) for the stale files, anything else is a path. `show` (or `view`,
    /// `open`) is refused with where the view is: the core has none. A path named like
    /// one of those words is given with `./` before it.
    pub fn parse(argument: Option<&str>) -> Result<Self, String> {
        let text = argument.unwrap_or_default().trim();
        if text.is_empty() {
            return Ok(Self::Project);
        }
        if ["update", "stale", "refresh"].contains(&text.to_lowercase().as_str()) {
            return Ok(Self::Update);
        }
        if ["show", "view", "open"].contains(&text.to_lowercase().as_str()) {
            return Err(
                "the graph's view is the Project Graph plugin of the Workshop; /graph, \
                 /graph update or /graph <path> has the agent describe"
                    .into(),
            );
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

impl GraphAsk {
    /// The ask as it is written after `/graph` and kept in a run.
    pub fn argument(&self) -> String {
        match self {
            Self::Project => String::new(),
            Self::Update => "update".to_owned(),
            Self::Path(path)
                if ["update", "stale", "refresh", "show", "view", "open"]
                    .contains(&path.to_lowercase().as_str()) =>
            {
                format!("./{path}")
            }
            Self::Path(path) => path.clone(),
        }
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
            assert!(GraphAsk::parse(Some(word)).is_err(), "{word}");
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
