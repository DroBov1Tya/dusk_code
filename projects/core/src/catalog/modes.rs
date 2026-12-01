//! Modes of the chat: each is a prompt in `modes/<NAME>.md` and its own set of tools.
//! MAIN does the work itself, PLAN only reads and plans, ORCHESTRATOR gives the work
//! to agents it asks one by one, TEAM writes a plan the core runs with a team. Any other file in the folder is a mode of the user's, with every tool of
//! MAIN. A mode's tools start from the defaults here and can be switched in /settings.
//! Modes apply to the chat only; agents keep their own prompts and tools.

use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::Result;

use crate::{
    init::paths::is_plain_folder_name, runtime::thread::start::read_prompt, tools::ToolKind,
};

pub const MAIN: &str = "MAIN";
pub const PLAN: &str = "PLAN";
pub const ORCHESTRATOR: &str = "ORCHESTRATOR";
/// The only mode whose `tasks` is the plan a team runs; every other mode keeps the
/// board and the agents `ask_agent` starts.
pub const TEAM: &str = "TEAM";

/// The built-in modes, in the order Tab walks them.
const BUILTIN: [&str; 4] = [MAIN, PLAN, ORCHESTRATOR, TEAM];

/// What PLAN can do: read, look things up, and write the plan down.
const PLAN_TOOLS: [&str; 12] = [
    "read_file",
    "search_files",
    "project_graph",
    "recall",
    "read_history",
    "load_skill",
    "tasks",
    "ask_user",
    "show",
    "draw_diagram",
    "suggest_next",
    "propose_session",
];

/// What ORCHESTRATOR can do: hand work out and keep track of it.
const ORCHESTRATOR_TOOLS: [&str; 9] = [
    "ask_agent",
    "read_history",
    "load_skill",
    "tasks",
    "ask_user",
    "show",
    "draw_diagram",
    "suggest_next",
    "propose_session",
];

/// What TEAM's lead can do: read the project to plan, and hand work out only through the
/// plan. No `ask_agent`, no command and no write: whatever changes a file is a task, and
/// a large search is a task of the `scout` role.
const TEAM_TOOLS: [&str; 12] = [
    "tasks",
    "read_file",
    "search_files",
    "project_graph",
    "recall",
    "read_history",
    "load_skill",
    "ask_user",
    "show",
    "draw_diagram",
    "suggest_next",
    "propose_session",
];

/// A line of a mode's prompt that stands for the rules in `SHARED_RULES`, so they are
/// written once and not in every mode.
const SHARED_LINE: &str = "{shared_rules}";
/// What every built-in mode tells a chat: when to ask, honesty, safety, how to answer.
const SHARED_RULES: &str = "internal/ROOT.md";

fn has_shared_line(prompt: &str) -> bool {
    prompt.lines().any(|line| line.trim() == SHARED_LINE)
}

fn replace_shared_line(prompt: &str, with: &str) -> String {
    let lines = prompt.lines().map(|line| match line.trim() == SHARED_LINE {
        true => with,
        false => line,
    });
    let mut text = lines.collect::<Vec<_>>().join("\n");
    text.push('\n');
    text
}

/// The modes in one folder.
pub struct Modes<'a> {
    directory: &'a Path,
}

impl<'a> Modes<'a> {
    pub fn new(directory: &'a Path) -> Self {
        Self { directory }
    }

    /// The file of a mode's prompt.
    pub fn file(&self, mode: &str) -> PathBuf {
        self.directory.join(format!("{mode}.md"))
    }

    /// Every mode: the built-in ones first, then the user's own by name.
    pub fn list(&self) -> Vec<String> {
        let mut own: Vec<String> = fs::read_dir(self.directory)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name().into_string().ok()?;
                let mode = name.strip_suffix(".md")?;
                let own = is_plain_folder_name(mode) && !BUILTIN.contains(&mode);
                (own && entry.path().is_file()).then(|| mode.to_owned())
            })
            .collect();
        own.sort();
        BUILTIN
            .iter()
            .map(|mode| (*mode).to_owned())
            .chain(own)
            .collect()
    }

    /// The mode a chat runs in: its own stored mode when it is a known one, else the
    /// setting's. The folder is listed only when the two differ.
    pub fn effective(&self, stored: Option<String>, setting: &str) -> String {
        match stored {
            Some(mode) if mode == setting || self.list().contains(&mode) => mode,
            _ => setting.to_owned(),
        }
    }

    /// The mode after `mode`, round to the first.
    pub fn next(&self, mode: &str) -> String {
        let modes = self.list();
        let at = modes.iter().position(|known| known == mode);
        let next = at.map_or(0, |at| (at + 1) % modes.len());
        modes[next].clone()
    }

    /// The prompt of a mode as a chat gets it: a missing file of a built-in mode is its
    /// template, and its `SHARED_LINE` is the rules every built-in mode shares. A prompt
    /// without that line is sent as written.
    pub fn prompt(&self, mode: &str) -> Result<Option<String>> {
        let Some(prompt) = self.written(mode)? else {
            return Ok(None);
        };
        if !has_shared_line(&prompt) {
            return Ok(Some(prompt));
        }
        let shared = crate::release::resources::text(SHARED_RULES)?;
        Ok(Some(replace_shared_line(&prompt, shared.trim())))
    }

    /// The same prompt for an agent, which has rules of its own in place of a chat's:
    /// the mode's file without its `SHARED_LINE`, and no template for a missing one.
    pub fn for_agent(&self, mode: &str) -> Result<Option<String>> {
        let prompt = read_prompt(&self.file(mode))?;
        Ok(prompt.map(|prompt| replace_shared_line(&prompt, "").trim_end().to_owned()))
    }

    fn written(&self, mode: &str) -> Result<Option<String>> {
        if let Some(prompt) = read_prompt(&self.file(mode))? {
            return Ok(Some(prompt));
        }
        Self::template(mode)
    }

    pub fn template(mode: &str) -> Result<Option<String>> {
        if !BUILTIN.contains(&mode) {
            return Ok(None);
        }
        crate::release::resources::text(&format!("modes/{mode}.md")).map(Some)
    }

    /// Whether a tool is on in a mode before the user switches it. `None` follows MAIN's
    /// switches, as the user's own modes do.
    pub fn default_tool(mode: &str, name: &str, kind: ToolKind) -> Option<bool> {
        let allowed: &[&str] = match mode {
            PLAN => &PLAN_TOOLS,
            ORCHESTRATOR => &ORCHESTRATOR_TOOLS,
            TEAM => &TEAM_TOOLS,
            _ => return None,
        };
        Some(!matches!(kind, ToolKind::Mcp | ToolKind::Computer) && allowed.contains(&name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::temp_dir;

    #[test]
    fn built_in_modes_come_first_and_tab_goes_round() {
        let directory = temp_dir("modes");
        fs::create_dir_all(&directory).unwrap();
        fs::write(Modes::new(&directory).file("REVIEW"), "Review only.").unwrap();
        fs::write(directory.join("notes.txt"), "not a mode").unwrap();
        assert_eq!(
            Modes::new(&directory).list(),
            [MAIN, PLAN, ORCHESTRATOR, TEAM, "REVIEW"]
        );
        assert_eq!(Modes::new(&directory).next("REVIEW"), MAIN);
        assert_eq!(Modes::new(&directory).next("gone"), MAIN);
        // A built-in mode without a file is its template.
        let (plan, template) = (
            Modes::new(&directory).prompt(PLAN).unwrap().unwrap(),
            Modes::template(PLAN).unwrap().unwrap(),
        );
        assert!(plan.starts_with(template.split(SHARED_LINE).next().unwrap()));
        assert_eq!(
            Modes::default_tool(PLAN, "run_command", ToolKind::Console),
            Some(false)
        );
        assert_eq!(
            Modes::default_tool(PLAN, "read_file", ToolKind::Files),
            Some(true)
        );
        assert_eq!(
            Modes::default_tool("REVIEW", "run_command", ToolKind::Console),
            None
        );
        // The built-in prompts carry the shared rules once, in place of their line;
        // an agent gets the mode's own text without them.
        for mode in BUILTIN {
            let prompt = Modes::new(&directory).prompt(mode).unwrap().unwrap();
            assert!(!prompt.contains(SHARED_LINE), "{mode}");
            assert_eq!(prompt.matches("# Writing to the user").count(), 1, "{mode}");
        }
        fs::write(
            Modes::new(&directory).file(MAIN),
            "Work.\n\n{shared_rules}\n",
        )
        .unwrap();
        assert_eq!(
            Modes::new(&directory).for_agent(MAIN).unwrap().as_deref(),
            Some("Work.")
        );
        assert_eq!(
            Modes::new(&directory).prompt("REVIEW").unwrap().as_deref(),
            Some("Review only.")
        );
        // The lead reads to plan; work goes through the plan alone.
        for (name, kind, on) in [
            ("read_file", ToolKind::Files, true),
            ("tasks", ToolKind::Harness, true),
            ("ask_agent", ToolKind::Agents, false),
            ("run_command", ToolKind::Console, false),
        ] {
            assert_eq!(Modes::default_tool(TEAM, name, kind), Some(on), "{name}");
        }
    }
}
