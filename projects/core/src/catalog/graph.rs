//! Skills and agents, both read the same way. Any folder under `skills/` that holds a
//! `SKILL.md`, or under `agents/` that holds an `AGENT.md`, is a node named by its path,
//! such as `git/release-notes`. Nodes form a graph: `links` lead from one to others, and
//! entries are the ones offered first. Every node is an entry unless it says
//! `entry: false`, so skills written for other tools work as they are. A skill's text is
//! instructions the agent loads; an agent's text is the system prompt of the thread it
//! works in.
//!
//! ```markdown
//! ---
//! description: Preparing a release
//! links: [git/release-notes, git/changelog]
//! tools: [read_file, run_command]   # agents only: the tools it gets; all when left out
//! skills: [systematic-debugging]     # agents only: skills its prompt points it to
//! source: Anthropic                 # where a node not written here comes from
//! tags: [git, release]              # short words a client shows beside the name
//! ---
//! Steps the agent follows...
//! ```

use std::{
    collections::BTreeMap,
    fs,
    path::{Component, Path, PathBuf},
};

use anyhow::{Context, Result, anyhow, ensure};
use serde::Deserialize;
use serde_json::Value;

pub use dusk_protocol::catalog::split_front_matter;

use crate::init::{files::read_regular, paths::is_plain_folder_name};

pub use dusk_protocol::catalog::{NodeText, Problem};

pub const SKILL_FILE: &str = "SKILL.md";
pub const AGENT_FILE: &str = "AGENT.md";
const MAX_NODE_BYTES: u64 = 256 * 1024;
const MAX_DESCRIPTION_CHARS: usize = 1024;
const MAX_TAGS: usize = 6;
const MAX_TAG_CHARS: usize = 24;
const MAX_DEPTH: usize = 8;
const MAX_NODES: usize = 1000;
/// The most files a node's window lists.
const MAX_FILES: usize = 50;
/// The most folder entries read to find them, so a huge data tree is not walked whole.
const MAX_VISITED: usize = 5000;
/// Folders that hold dependencies or build output, never nodes, and can be huge.
const SKIPPED: [&str; 6] = [
    "node_modules",
    "target",
    "venv",
    "__pycache__",
    "dist",
    "build",
];

/// Every node found under one directory, with what is wrong with the rest.
#[derive(Debug, Default)]
pub struct Graph {
    nodes: BTreeMap<String, Node>,
    problems: Vec<Problem>,
    /// Links to nodes that are not there, such as agents not written yet. They are
    /// skipped; the rest works.
    skipped: Vec<Problem>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    /// The path from the graph's directory, with `/` between folders.
    pub name: String,
    /// One line, as the model reads it in a list.
    pub description: String,
    /// Offered to the model first.
    pub entry: bool,
    /// Nodes this one leads to, as written; see `Graph::links` for the valid ones.
    pub links: Vec<String>,
    /// For an agent, the tools it may use; `None` gives it every tool.
    pub tools: Option<Vec<String>>,
    /// The company or project the node comes from, for one not written here.
    pub source: Option<String>,
    /// Short words a client shows beside the name.
    pub tags: Vec<String>,
    file: PathBuf,
}

impl Node {
    /// Whether `text` would read as the node `name`: its front matter and description.
    pub fn check(text: &str, name: &str) -> Result<()> {
        ensure!(
            text.len() as u64 <= MAX_NODE_BYTES,
            "the text is over {MAX_NODE_BYTES} bytes"
        );
        parse_node(text, name, PathBuf::new()).map(drop)
    }
}

/// Other front matter fields, such as `license`, are allowed and ignored.
#[derive(Deserialize)]
struct FrontMatter {
    name: Option<String>,
    description: String,
    #[serde(default = "yes")]
    entry: bool,
    #[serde(default)]
    links: Vec<String>,
    tools: Option<Vec<String>>,
    #[serde(default)]
    skills: Vec<String>,
    source: Option<String>,
    #[serde(default)]
    tags: Vec<String>,
}

/// The skills a node's front matter names; none when it cannot be read.
pub fn front_skills(text: &str) -> Vec<String> {
    split_front_matter(text)
        .ok()
        .and_then(|(front, _)| serde_saphyr::from_str::<FrontMatter>(front).ok())
        .map_or_else(Vec::new, |front| front.skills)
}

/// The tools an agent's front matter gives it: `Some(None)` for every tool, when it
/// names none; `None` when the front matter cannot be read.
pub fn front_tools(text: &str) -> Option<Option<Vec<String>>> {
    split_front_matter(text)
        .ok()
        .and_then(|(front, _)| serde_saphyr::from_str::<FrontMatter>(front).ok())
        .map(|front| front.tools)
}

impl Graph {
    /// Reads the tree of `file` nodes now, so new and edited ones apply at once. Symlinks
    /// are not followed; depth and size are bounded. A missing directory has no nodes.
    pub fn load(directory: &Path, file: &str) -> Self {
        let mut graph = Self::default();
        let mut pending = vec![(directory.to_owned(), Vec::<String>::new())];
        while let Some((folder, path)) = pending.pop() {
            if !path.is_empty() && folder.join(file).exists() {
                graph.add(&folder.join(file), path.join("/"));
            }
            if path.len() < MAX_DEPTH && graph.nodes.len() < MAX_NODES {
                pending.extend(subfolders(&folder).map(|name| {
                    let mut child = path.clone();
                    child.push(name.clone());
                    (folder.join(name), child)
                }));
            }
        }
        graph.check_links();
        graph
    }

    pub fn get(&self, name: &str) -> Option<&Node> {
        self.nodes.get(name)
    }

    pub fn nodes(&self) -> impl Iterator<Item = &Node> {
        self.nodes.values()
    }

    pub fn entries(&self) -> impl Iterator<Item = &Node> {
        self.nodes().filter(|node| node.entry)
    }

    /// The existing nodes `node` leads to.
    pub fn links<'a>(&'a self, node: &'a Node) -> impl Iterator<Item = &'a Node> {
        node.links.iter().filter_map(|name| self.get(name))
    }

    pub fn problems(&self) -> &[Problem] {
        &self.problems
    }

    pub fn skipped(&self) -> &[Problem] {
        &self.skipped
    }

    fn add(&mut self, file: &Path, name: String) {
        match read_node(file, &name) {
            Ok(node) => {
                self.nodes.insert(name, node);
            }
            Err(error) => self.problems.push(Problem {
                node: name,
                reason: format!("{error:#}"),
            }),
        }
    }

    fn check_links(&mut self) {
        for node in self.nodes.values() {
            for link in node
                .links
                .iter()
                .filter(|link| !self.nodes.contains_key(*link))
                // `pack/name` is an agent of a Workshop pack: without the pack it is
                // simply not installed, which is no fault of the agent that names it.
                .filter(|link| !link.contains('/'))
            {
                self.skipped.push(Problem {
                    node: node.name.clone(),
                    reason: format!("links to {link}, which is not there; skipped"),
                });
            }
        }
    }
}

impl Node {
    pub fn file(&self) -> &Path {
        &self.file
    }

    /// The text after the front matter, read now so edits apply at once.
    pub fn instructions(&self) -> Result<String> {
        let text = read_text(&self.file)?;
        let (_, body) = split_front_matter(&text)?;
        Ok(body.trim().to_owned())
    }
}

/// Real folders with plain names, sorted in reverse so popping visits them in order.
fn subfolders(folder: &Path) -> impl Iterator<Item = String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| is_node_folder_name(name))
        .collect();
    names.sort_by(|a, b| b.cmp(a));
    names.into_iter()
}

pub(crate) fn is_node_folder_name(name: &str) -> bool {
    is_plain_folder_name(name) && !SKIPPED.contains(&name)
}

/// A node file's name under the graph root, using the same folder and depth rules as
/// discovery. The caller resolves symlinks before passing the path.
pub(crate) fn node_name(directory: &Path, file: &str, path: &Path) -> Option<String> {
    let relative = path.strip_prefix(directory).ok()?;
    if relative.file_name()? != file {
        return None;
    }
    let mut names = Vec::new();
    for component in relative.parent()?.components() {
        let Component::Normal(name) = component else {
            return None;
        };
        let name = name.to_str()?;
        if !is_node_folder_name(name) {
            return None;
        }
        names.push(name);
    }
    (!names.is_empty() && names.len() <= MAX_DEPTH).then(|| names.join("/"))
}

/// The parser's own words on one line, with the commonest cause named: a value that
/// holds a colon and a space has to stand in quotes.
fn yaml_reason(error: &str) -> String {
    let said: String = error
        .lines()
        .next()
        .unwrap_or_default()
        .chars()
        .take(160)
        .collect();
    format!("{said}; a value that holds \": \" needs quotes")
}

fn read_node(file: &Path, name: &str) -> Result<Node> {
    let text = read_text(file)?;
    parse_node(&text, name, file.to_owned())
}

fn parse_node(text: &str, name: &str, file: PathBuf) -> Result<Node> {
    let (front, _) = split_front_matter(text)?;
    let front: FrontMatter = serde_saphyr::from_str(front).map_err(|error| {
        anyhow!(
            "front matter is not valid YAML: {}",
            yaml_reason(&error.to_string())
        )
    })?;
    if let Some(declared) = &front.name {
        let folder_name = name.rsplit('/').next().unwrap_or(name);
        ensure!(
            declared == name || declared == folder_name,
            "name {declared} differs from the path {name}"
        );
    }
    let description = front
        .description
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    ensure!(!description.is_empty(), "description is empty");
    ensure!(
        description.chars().count() <= MAX_DESCRIPTION_CHARS,
        "description is longer than {MAX_DESCRIPTION_CHARS} characters"
    );
    Ok(Node {
        name: name.to_owned(),
        description,
        entry: front.entry,
        links: front.links,
        tools: front.tools,
        source: front.source,
        tags: front
            .tags
            .iter()
            .map(|tag| tag.trim())
            .filter(|tag| !tag.is_empty())
            .take(MAX_TAGS)
            .map(|tag| tag.chars().take(MAX_TAG_CHARS).collect())
            .collect(),
        file,
    })
}

fn yes() -> bool {
    true
}

/// The node's file, `file` in the folder `name` under `directory`, as it is on disk now.
pub fn read_node_text(directory: &Path, file: &str, name: &str) -> Result<NodeText> {
    let text = read_text(&node_file(directory, file, name)?)?;
    Ok(NodeText {
        name: name.to_owned(),
        metadata: metadata(&text),
        text,
        files: files(directory, file, name),
    })
}

/// The other files of a node's folder, relative to it and sorted: never through a link,
/// never into a nested node's folder or a skipped one, at most `MAX_FILES` of the first
/// `MAX_VISITED` entries.
fn files(directory: &Path, file: &str, name: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut visited = 0;
    let mut folders = vec![(directory.join(name), String::new(), 0)];
    while let Some((folder, prefix, depth)) = folders.pop() {
        let Ok(entries) = fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries.flatten() {
            visited += 1;
            if visited > MAX_VISITED {
                folders.clear();
                break;
            }
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let Some(entry_name) = entry.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            if entry_name.starts_with('.') {
                continue;
            }
            let relative = format!("{prefix}{entry_name}");
            if kind.is_file() && relative != file {
                found.push(relative);
            } else if kind.is_dir()
                && depth < MAX_DEPTH
                && !SKIPPED.contains(&entry_name.as_str())
                && !entry.path().join(file).exists()
            {
                folders.push((entry.path(), format!("{relative}/"), depth + 1));
            }
        }
    }
    found.sort();
    found.truncate(MAX_FILES);
    found
}

/// Replaces the node's file with `text` once it reads as a node. The file is written
/// beside the old one and moved over it, so a failed write leaves the old one whole.
pub fn save_node_text(directory: &Path, file: &str, name: &str, text: &str) -> Result<NodeText> {
    let path = node_file(directory, file, name)?;
    ensure!(path.is_file(), "{name} does not exist");
    Node::check(text, name)?;
    crate::init::files::write_private(&path, text.as_bytes())?;
    read_node_text(directory, file, name)
}

/// The node's file by name; the name is folder names joined by `/`, never a way out of
/// the directory.
pub fn node_file(directory: &Path, file: &str, name: &str) -> Result<PathBuf> {
    ensure!(
        !name.is_empty() && name.split('/').all(is_plain_folder_name),
        "invalid name {name:?}"
    );
    Ok(directory.join(name).join(file))
}

fn metadata(text: &str) -> Vec<(String, String)> {
    let Ok((front, _)) = split_front_matter(text) else {
        return Vec::new();
    };
    let Ok(Value::Object(fields)) = serde_saphyr::from_str::<Value>(front) else {
        return Vec::new();
    };
    fields
        .into_iter()
        .filter_map(|(key, value)| Some((key, plain(&value)?)))
        .collect()
}

/// A scalar as text, a list of scalars joined; anything deeper is left out.
fn plain(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.split_whitespace().collect::<Vec<_>>().join(" ")),
        Value::Bool(flag) => Some(flag.to_string()),
        Value::Number(number) => Some(number.to_string()),
        Value::Array(items) => items
            .iter()
            .map(plain)
            .collect::<Option<Vec<_>>>()
            .map(|items| items.join(", ")),
        _ => None,
    }
}

/// The file must be a regular file; a symlink is not followed.
pub fn read_text(file: &Path) -> Result<String> {
    let bytes = read_regular(file, MAX_NODE_BYTES).context("cannot read the file")?;
    String::from_utf8(bytes).map_err(|_| anyhow!("the file is not valid UTF-8 text"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::temp_dir;

    #[test]
    fn a_node_is_saved_only_when_it_reads_as_one() {
        let directory = temp_dir("graph_save");
        fs::create_dir_all(directory.join("notes")).unwrap();
        let good = "---\nname: notes\ndescription: Taking notes\nlicense: MIT\n---\nWrite.\n";
        fs::write(directory.join("notes").join(SKILL_FILE), good).unwrap();

        let node = read_node_text(&directory, SKILL_FILE, "notes").unwrap();
        assert!(node.metadata.contains(&("license".into(), "MIT".into())));
        assert!(save_node_text(&directory, SKILL_FILE, "notes", "no front matter").is_err());
        assert_eq!(
            read_node_text(&directory, SKILL_FILE, "notes")
                .unwrap()
                .text,
            good,
            "a refused save keeps it"
        );
        assert!(read_node_text(&directory, SKILL_FILE, "../notes").is_err());
        let edited = good.replace("Write.", "Write more.");
        let saved = save_node_text(&directory, SKILL_FILE, "notes", &edited).unwrap();
        assert_eq!(saved.text, edited);
    }

    #[test]
    fn a_node_lists_its_own_files_only() {
        let directory = temp_dir("graph_files");
        let skill = directory.join("notes");
        fs::create_dir_all(skill.join("references")).unwrap();
        fs::create_dir_all(skill.join("inner")).unwrap();
        fs::create_dir_all(skill.join(".git")).unwrap();
        let text = "---\nname: notes\ndescription: Taking notes\n---\nWrite.\n";
        fs::write(skill.join(SKILL_FILE), text).unwrap();
        fs::write(skill.join("LICENSE.md"), "MIT").unwrap();
        fs::write(skill.join("references").join("api.md"), "api").unwrap();
        fs::write(skill.join(".git").join("HEAD"), "x").unwrap();
        // A nested skill is a node of its own, not a file of this one.
        fs::write(skill.join("inner").join(SKILL_FILE), text).unwrap();
        let outside = temp_dir("graph_files_outside");
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("secret.txt"), "x").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&outside, skill.join("link")).unwrap();

        let node = read_node_text(&directory, SKILL_FILE, "notes").unwrap();
        assert_eq!(node.files, ["LICENSE.md", "references/api.md"]);
    }
}
