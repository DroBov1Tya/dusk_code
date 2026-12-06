//! The lead's tasks made into what the plan's store takes, with the checks the store
//! cannot make: files on disk, roles in the agents catalog, the gate as a goal check, and
//! a loop among the keys of one `add` named by those keys. The store checks shapes, caps
//! and loops through tasks already in the plan, before it writes anything.
//!
//! Two refusals keep the plan from doing what is the user's: a task that would merge or
//! push into the user's branch, and a gate that moves a branch or changes a checkout
//! (`delivers`, `moving_gate`). The first reads the lead's prose and can be worded
//! around; what holds then is the member's and the gate's containment. A task in a git
//! repository works on a branch of its own unless the lead says `isolated: false` and,
//! in `in_place`, why.

use std::{collections::HashMap, path::Path};

use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;
use tracing::info;

use super::text::plain;
use crate::{
    catalog::agents::{Agents, GENERAL_AGENT},
    config::Effort,
    project::{git, plain_relative},
    runtime::tiers::Tier as ModelTier,
    state::{GoalCheck, MAX_FILES, NewTask, TaskEdit, TaskFiles, overlaps},
    tools::{ToolContext, ToolScope},
};

/// Known roles named in a refusal at most.
const MAX_NAMED_ROLES: usize = 24;
/// The role of a task that reads and changes nothing, so it needs no files.
pub const SCOUT_ROLE: &str = "scout";

/// A task as the lead writes it, in `add` or in `edit`. A field left out of an `edit`
/// stays as it is.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaskArguments {
    /// Needed in an `add`; an `edit` may leave it out.
    pub text: Option<String>,
    pub key: Option<String>,
    pub after: Option<Vec<String>>,
    pub role: Option<String>,
    pub files: Option<Vec<String>>,
    pub accept: Option<String>,
    pub gate: Option<String>,
    pub confirm: Option<bool>,
    pub brief: Option<String>,
    pub phase: Option<String>,
    pub kind: Option<String>,
    pub tier: Option<ModelTier>,
    pub effort: Option<Effort>,
    pub isolated: Option<bool>,
    /// With `isolated: false`: why the task must write in the user's checkout.
    pub in_place: Option<String>,
}

impl TaskArguments {
    /// How errors name it: its key, else its place in the call.
    fn label(&self, index: usize) -> String {
        match &self.key {
            Some(key) => format!("task {}", plain(key, 64)),
            None => format!("task {}", index + 1),
        }
    }
}

/// Refuses a task's text, acceptance or brief over the settings' limit, and says the limit
/// as it stands now. The store's own cap is the setting's top.
pub fn texts_fit(
    text: Option<&str>,
    accept: Option<&str>,
    brief: Option<&str>,
    context: &ToolContext,
) -> Result<()> {
    let limit = context.config.limits().plan_text_chars;
    for (what, text) in [("the text", text), ("accept", accept), ("the brief", brief)] {
        let long = text.is_some_and(|text| text.len() > limit && text.chars().count() > limit);
        ensure!(
            !long,
            "{what} is longer than {limit} characters, the limit of a plan's texts now \
             (limits.plan_text_chars in the settings); write it shorter"
        );
    }
    Ok(())
}

/// The tasks of an `add`, checked against the disk and the catalog.
pub async fn new_tasks(
    entries: Vec<TaskArguments>,
    context: &ToolContext,
    agents: &Agents,
) -> Result<Vec<NewTask>> {
    refuse_key_loop(&entries)?;
    let labels: Vec<String> = entries
        .iter()
        .enumerate()
        .map(|(index, entry)| entry.label(index))
        .collect();
    let reach = reach(&entries);
    let checkout = Checkout::of(context.scope.as_ref()).await;
    let mut tasks = Vec::with_capacity(entries.len());
    for (index, entry) in entries.into_iter().enumerate() {
        let label = entry.label(index);
        let parts =
            parts(&entry, context.scope.as_ref(), &checkout).with_context(|| label.clone())?;
        if let Some(why) = &entry.in_place {
            info!("{label} works in the user's checkout: {}", plain(why, 200));
        }
        let Some(text) = entry.text.clone() else {
            bail!("{label} needs text: the task in a sentence");
        };
        texts_fit(
            Some(&text),
            entry.accept.as_deref(),
            entry.brief.as_deref(),
            context,
        )
        .with_context(|| label.clone())?;
        ensure!(
            entry
                .accept
                .as_deref()
                .is_some_and(|accept| !accept.trim().is_empty()),
            "{label} needs accept: how to tell it is done"
        );
        let scout = parts.role.as_deref() == Some(SCOUT_ROLE);
        let no_files = parts
            .files
            .as_ref()
            .is_none_or(|files| files.entries().is_empty());
        ensure!(
            scout || !no_files,
            "{label} needs files (Yours); a task that changes nothing is a scout task \
             (role scout)"
        );
        tasks.push(NewTask {
            key: entry.key,
            description: text,
            after: entry.after.unwrap_or_default(),
            role: parts.role,
            phase: entry.phase.unwrap_or_default(),
            acceptance: entry.accept.unwrap_or_default(),
            brief: entry.brief.unwrap_or_default(),
            gate: parts.gate.flatten(),
            files: parts.files.unwrap_or_default(),
            tier: entry.tier,
            effort: entry.effort,
            isolated: entry.isolated,
        });
    }
    refuse_shared_files(&tasks, &labels, &reach, checkout.git)?;
    let roles: Vec<&str> = tasks
        .iter()
        .filter_map(|task| task.role.as_deref())
        .collect();
    known_roles(&roles, context, agents).await?;
    Ok(tasks)
}

/// Two tasks of one add that share a file and could run at once: neither is `after` the
/// other through the keys of the add. The claim would hold one back anyway; refused here,
/// the lead decides which order it is. Two tasks each on a branch of its own, which in a
/// git repository (`git`) is every task that does not say `isolated: false`, work in
/// worktrees of their own and may share files: their merges come one after the other.
fn refuse_shared_files(
    tasks: &[NewTask],
    labels: &[String],
    reach: &[Vec<bool>],
    git: bool,
) -> Result<()> {
    let isolated = |task: &NewTask| task.isolated.unwrap_or(git);
    for (first, mine) in tasks.iter().enumerate() {
        for (second, theirs) in tasks.iter().enumerate().skip(first + 1) {
            if reach[first][second] || reach[second][first] {
                continue;
            }
            if isolated(mine) && isolated(theirs) {
                continue;
            }
            let shared = mine.files.entries().iter().find_map(|entry| {
                theirs
                    .files
                    .entries()
                    .iter()
                    .find(|other| overlaps(entry, other))
                    .map(|other| {
                        if entry.len() >= other.len() {
                            entry
                        } else {
                            other
                        }
                    })
            });
            if let Some(path) = shared {
                // Outside a repository no task has a branch to be isolated on.
                let or_isolated = match git {
                    true => "give it to one, put one after the other, or leave both isolated",
                    false => "give it to one, or put one after the other",
                };
                bail!(
                    "{} and {} share {}; {or_isolated}",
                    labels[first],
                    labels[second],
                    plain(path, 80)
                );
            }
        }
    }
    Ok(())
}

/// `reach[a][b]`: task `a` of the add stands after task `b`, through keys of the add.
fn reach(entries: &[TaskArguments]) -> Vec<Vec<bool>> {
    let edges = key_edges(entries);
    let mut reach = vec![vec![false; entries.len()]; entries.len()];
    for (start, row) in reach.iter_mut().enumerate() {
        let mut stack = edges[start].clone();
        while let Some(at) = stack.pop() {
            if !row[at] {
                row[at] = true;
                stack.extend(&edges[at]);
            }
        }
    }
    reach
}

/// For each task of an add, the tasks of the same add it names in `after`, by index.
fn key_edges(entries: &[TaskArguments]) -> Vec<Vec<usize>> {
    let keys: HashMap<&str, usize> = entries
        .iter()
        .enumerate()
        .filter_map(|(index, entry)| Some((entry.key.as_deref()?, index)))
        .collect();
    entries
        .iter()
        .map(|entry| {
            entry
                .after
                .iter()
                .flatten()
                .filter_map(|after| keys.get(after.as_str()).copied())
                .collect()
        })
        .collect()
}

/// What an `edit` changes, checked as `add` checks it.
pub async fn task_edit(
    entry: TaskArguments,
    context: &ToolContext,
    agents: &Agents,
) -> Result<TaskEdit> {
    ensure!(
        entry.key.is_none(),
        "a key names a task only inside one add; give `after` as ids"
    );
    let checkout = Checkout::of(context.scope.as_ref()).await;
    let parts = parts(&entry, context.scope.as_ref(), &checkout)?;
    if let Some(why) = &entry.in_place {
        info!("a task works in the user's checkout: {}", plain(why, 200));
    }
    if let Some(Some(role)) = &parts.role_given {
        known_roles(&[role.as_str()], context, agents).await?;
    }
    Ok(TaskEdit {
        description: entry.text,
        after: entry.after,
        role: parts.role_given,
        phase: entry.phase,
        acceptance: entry.accept,
        brief: entry.brief,
        gate: parts.gate,
        files: parts.files,
        tier: entry.tier,
        effort: entry.effort,
        isolated: entry.isolated,
    })
}

/// The fields of a task that need more than copying.
struct Parts {
    /// The role as stored: `None` for the general agent.
    role: Option<String>,
    /// For an edit: `None` when the role was left out.
    role_given: Option<Option<String>>,
    /// `None` when neither gate nor confirm was given.
    gate: Option<Option<GoalCheck>>,
    files: Option<TaskFiles>,
}

/// What a task's checks need to know of the folder the plan works in.
struct Checkout {
    /// It is in a git repository: tasks get branches of their own there.
    git: bool,
    /// The user's branch and the usual names of one, lower case.
    into: Vec<String>,
}

impl Checkout {
    async fn of(scope: &ToolScope) -> Self {
        let repository = git::repository(scope.project_dir()).await;
        let mut into = vec!["main".to_owned(), "master".to_owned()];
        if let Some(branch) = repository.as_ref().and_then(|found| found.branch.as_ref()) {
            into.push(branch.to_lowercase());
        }
        Self {
            git: repository.is_some(),
            into,
        }
    }
}

/// What the lead reads when a task or a gate would do the delivery.
const DELIVERY_IS_THE_USERS: &str = "delivery is the user's one approval: the core's merge \
    queue lands each task on the team branch, and at the end the core asks the user to \
    merge the team branch into theirs. Leave this out; if the user asked you to merge, \
    call deliver and tell them to answer the merge question";

fn parts(entry: &TaskArguments, scope: &ToolScope, checkout: &Checkout) -> Result<Parts> {
    if entry.kind.as_deref().is_some_and(|kind| !kind.is_empty()) {
        bail!("`kind` needs procedures, which are not built yet; leave it out");
    }
    let prose = [entry.text.as_deref(), entry.brief.as_deref()];
    if prose
        .iter()
        .flatten()
        .any(|text| delivers(text, &checkout.into))
    {
        bail!(
            "it would merge or push the team's work into the user's branch; {DELIVERY_IS_THE_USERS}"
        );
    }
    if let Some(verb) = entry.gate.as_deref().and_then(moving_gate) {
        bail!(
            "its gate runs `git {verb}`: a gate is a check that exits 0 when the task is \
             done, and it moves no branch and changes no checkout; {DELIVERY_IS_THE_USERS}"
        );
    }
    let why = entry.in_place.as_deref().map(str::trim).unwrap_or_default();
    ensure!(
        entry.in_place.is_none() || entry.isolated == Some(false),
        "`in_place` goes with isolated false: it says why the task must write in the \
         user's checkout"
    );
    ensure!(
        entry.isolated != Some(false) || !checkout.git || !why.is_empty(),
        "isolated false needs `in_place`: why this task must write in the user's checkout \
         and not on a branch of its own. Such tasks run one at a time, and their changes \
         are in the user's files before the user approved a merge"
    );
    let role_given = entry
        .role
        .as_deref()
        .map(|role| (role != GENERAL_AGENT).then(|| role.to_owned()));
    let files = entry
        .files
        .as_deref()
        .map(|files| project_files(scope, files))
        .transpose()?;
    Ok(Parts {
        role: role_given.clone().flatten(),
        role_given,
        gate: gate(entry.gate.as_deref(), entry.confirm)?,
        files,
    })
}

/// Git commands that move a branch or change a checkout: none of them checks anything.
const MOVING: [&str; 17] = [
    "merge",
    "push",
    "pull",
    "rebase",
    "reset",
    "update-ref",
    "cherry-pick",
    "commit",
    "checkout",
    "switch",
    "am",
    "revert",
    "restore",
    "clean",
    "stash",
    "worktree",
    "symbolic-ref",
];

/// The git command of the gate `command` that moves a branch or changes a checkout, if
/// it has one: `git -C /repo merge --ff-only team/x` gives `merge`. Read from its text,
/// which a shell can hide from; the gate's containment holds then (`team::contain`).
pub(super) fn moving_gate(command: &str) -> Option<&'static str> {
    let words: Vec<&str> = command
        .split(|c: char| {
            c.is_whitespace() || matches!(c, ';' | '&' | '|' | '(' | ')' | '"' | '\'' | '`')
        })
        .filter(|word| !word.is_empty())
        .collect();
    for (at, word) in words.iter().enumerate() {
        if *word != "git" && !word.ends_with("/git") {
            continue;
        }
        // Options of git itself stand before its command; `-C` and `-c` take a value.
        let mut rest = words[at + 1..].iter();
        while let Some(next) = rest.next() {
            match *next {
                "-C" | "-c" | "--git-dir" | "--work-tree" | "--namespace" => {
                    rest.next();
                }
                option if option.starts_with('-') => {}
                verb => {
                    if let Some(moving) = MOVING.iter().find(|moving| **moving == verb) {
                        return Some(moving);
                    }
                    let forced = [
                        "-f", "-D", "-d", "-m", "-M", "--force", "--delete", "--move",
                    ];
                    if verb == "branch" && rest.clone().take(3).any(|next| forced.contains(next)) {
                        return Some("branch");
                    }
                    break;
                }
            }
        }
    }
    None
}

/// Whether a task's `text` asks for the delivery itself: merging a team or task branch
/// by its name, merging into the user's branch (`into`, lower case), or pushing. It
/// reads prose, so it errs toward letting a task through, work on code that merges and
/// pushes included: `fix the merge queue in src/team/queue.rs`, `merge the two structs
/// into main.rs` and `merge the team branch only on a yes` are work, `merge
/// team/77aa01bc into main` and `git push origin main` are not.
pub(super) fn delivers(text: &str, into: &[String]) -> bool {
    let lower = text.to_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| {
            c.is_whitespace() || matches!(c, '`' | '"' | '\'' | '(' | ')' | ',' | ';' | '=')
        })
        .map(|word| word.trim_end_matches(['.', ':', '!', '?']))
        .filter(|word| !word.is_empty())
        .collect();
    let has = |any: &[&str]| words.iter().any(|word| any.contains(word));
    let pair = |first: &str, second: &str| {
        words
            .windows(2)
            .any(|pair| pair[0] == first && pair[1] == second)
    };
    let merges = has(&[
        "merge",
        "merges",
        "merging",
        "fast-forward",
        "fast-forwards",
        "ff-only",
        "--ff-only",
        "update-ref",
        "cherry-pick",
        "rebase",
    ]);
    let named = words.iter().any(|word| team_branch(word));
    let team = [
        "team branch",
        "user's branch",
        "users branch",
        "user branch",
    ]
    .iter()
    .any(|phrase| lower.contains(phrase));
    let git = has(&["git", "branch", "ff-only", "--ff-only", "update-ref"]);
    let into_users = into
        .iter()
        .any(|branch| pair("into", branch) || pair("onto", branch))
        || words.iter().any(|word| word.starts_with("refs/heads/"));
    // A push as the thing to do, not as a word in the description of other work.
    let remote = has(&["origin", "upstream", "remote", "branch"])
        || into
            .iter()
            .any(|branch| pair("push", branch) || pair("to", branch));
    let pushes = ["git push origin", "git push -", "git push upstream"]
        .iter()
        .any(|phrase| lower.contains(phrase))
        || lower.trim() == "git push"
        || (matches!(words.first(), Some(&"push")) && remote);
    (merges && (named || ((team || git) && into_users))) || pushes
}

/// `team/77aa01bc`, `dusk/team/77aa01bc-2`, `agent/team-77aa01bc`: a branch the team
/// made, by its shape. A path such as `src/team/queue.rs` is none.
fn team_branch(word: &str) -> bool {
    let id = |text: &str| {
        text.len() >= 8
            && text
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
            && text.bytes().any(|byte| byte.is_ascii_digit())
    };
    let own = word
        .strip_prefix("team/")
        .or_else(|| word.split_once("/team/").map(|(_, rest)| rest));
    own.is_some_and(id)
        || word
            .split_once("agent/team-")
            .is_some_and(|(_, rest)| id(rest))
}

/// `gate` is a command the core runs, `confirm` the user's yes; the goal's rule decides
/// what a command may be.
fn gate(command: Option<&str>, confirm: Option<bool>) -> Result<Option<Option<GoalCheck>>> {
    let check = match (command, confirm) {
        (Some(_), Some(true)) => bail!("give `gate` or `confirm`, not both"),
        (Some(command), _) => GoalCheck::Command {
            command: command.to_owned(),
        },
        (None, Some(true)) => GoalCheck::UserConfirmation,
        (None, Some(false)) => return Ok(Some(None)),
        (None, None) => return Ok(None),
    };
    check
        .validate()
        .context("the gate must be the exact command that exits 0 when the task is done")?;
    Ok(Some(Some(check)))
}

/// Each entry relative to the project, resolved with links followed, and refused when
/// that leads out of it. A folder that exists gets its `/`, so it overlaps what is in it.
fn project_files(scope: &ToolScope, entries: &[String]) -> Result<TaskFiles> {
    ensure!(
        entries.len() <= MAX_FILES,
        "more than {MAX_FILES} files in a task; name a folder that holds them"
    );
    let mut resolved = Vec::with_capacity(entries.len());
    for entry in entries {
        // The shape first, so nothing on disk is asked about a pattern or `..`.
        TaskFiles::new([entry.as_str()])?;
        resolved.push(project_file(scope, entry)?);
    }
    Ok(TaskFiles::new(resolved)?)
}

fn project_file(scope: &ToolScope, entry: &str) -> Result<String> {
    let outside = || {
        format!(
            "{}: the path must stay inside the project",
            plain(entry, 80)
        )
    };
    let path = entry.trim_end_matches('/');
    plain_relative(Path::new(path)).with_context(outside)?;
    let (resolved, _) = scope
        .locate(path)
        .with_context(|| format!("{}: cannot resolve the path", plain(entry, 80)))?;
    let inside = resolved
        .strip_prefix(scope.cwd())
        .ok()
        .with_context(outside)?;
    let parts: Vec<&str> = inside
        .components()
        .map(|part| part.as_os_str().to_str())
        .collect::<Option<_>>()
        .context("the path is not valid UTF-8")?;
    ensure!(
        !parts.is_empty(),
        "{}: the project as a whole cannot be an entry; name its files or folders",
        plain(entry, 80)
    );
    let mut relative = parts.join("/");
    if entry.ends_with('/') || resolved.is_dir() {
        relative.push('/');
    }
    Ok(relative)
}

/// Every role is an agent of the catalog that is switched on. A role not known yet may
/// have just been written, so the catalog is read again once before the refusal.
async fn known_roles(roles: &[&str], context: &ToolContext, agents: &Agents) -> Result<()> {
    let unknown = |roles: &[&str]| -> Vec<String> {
        roles
            .iter()
            .filter(|role| agents.get(role).is_none() || !context.config.agent_enabled(role))
            .map(|role| (*role).to_owned())
            .collect()
    };
    if unknown(roles).is_empty() {
        return Ok(());
    }
    agents.scan().await.context("cannot read the agents")?;
    let Some(role) = unknown(roles).into_iter().next() else {
        return Ok(());
    };
    let mut known: Vec<String> = agents
        .names()
        .into_iter()
        .filter(|name| context.config.agent_enabled(name) && name != GENERAL_AGENT)
        .take(MAX_NAMED_ROLES)
        .collect();
    known.insert(0, GENERAL_AGENT.to_owned());
    bail!(
        "no agent {}; roles are: {}. Leave role out for general, or have an agent write \
         agents/<name>/AGENT.md first",
        plain(&role, 64),
        known.join(", ")
    )
}

/// A loop among the keys of one `add`. Tasks already in the plan cannot depend on new
/// ones, so this is every loop an `add` can make; named by keys, which the lead knows.
fn refuse_key_loop(entries: &[TaskArguments]) -> Result<()> {
    let edges = key_edges(entries);
    // 0 not seen, 1 on the path, 2 done.
    let mut seen = vec![0u8; entries.len()];
    for start in 0..entries.len() {
        let mut path = Vec::new();
        if let Some(cycle) = walk(start, &edges, &mut seen, &mut path) {
            let name = |index: usize| plain(entries[index].key.as_deref().unwrap_or_default(), 64);
            bail!(
                "{}; take one of them out of `after`",
                describe(&cycle, name)
            );
        }
    }
    Ok(())
}

/// Depth first; answers the tasks of the first loop found, from a task back to itself.
fn walk(
    node: usize,
    edges: &[Vec<usize>],
    seen: &mut [u8],
    path: &mut Vec<usize>,
) -> Option<Vec<usize>> {
    match seen[node] {
        2 => return None,
        1 => {
            let from = path.iter().position(|&on| on == node)?;
            let mut cycle = path[from..].to_vec();
            cycle.push(node);
            return Some(cycle);
        }
        _ => {}
    }
    seen[node] = 1;
    path.push(node);
    for &next in &edges[node] {
        if let Some(cycle) = walk(next, edges, seen, path) {
            return Some(cycle);
        }
    }
    path.pop();
    seen[node] = 2;
    None
}

/// `task #a depends on #b, which depends on #a`, as the store says it with ids.
fn describe(cycle: &[usize], name: impl Fn(usize) -> String) -> String {
    if cycle.len() <= 2 {
        return format!("task #{} depends on itself", name(cycle[0]));
    }
    let mut text = format!("task #{}", name(cycle[0]));
    for (index, next) in cycle[1..].iter().enumerate() {
        let link = if index == 0 {
            " depends on"
        } else {
            ", which depends on"
        };
        text.push_str(&format!("{link} #{}", name(*next)));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::{delivers, moving_gate};

    /// The task and the gate of the live run are refused by their shape; work on code
    /// that is about merging, and checks that only read git, are not.
    #[test]
    fn a_task_or_a_gate_that_does_the_delivery_is_told_from_work() {
        let into = ["main".to_owned(), "master".to_owned(), "trunk".to_owned()];
        for delivery in [
            "Merge team/b93c2fb9 into main",
            "Merge team branch team/b93c2fb9 into main via the gate command; member verifies",
            "Fast-forward the user's branch main to the team branch: merge into main",
            "run `git -C /repo merge --ff-only dusk/team/b93c2fb9-2` in the main checkout",
            "git merge the feature branch into main",
            "cherry-pick agent/team-6d9d2ac8 onto the release line",
            "update-ref refs/heads/main to the team branch tip",
            "Push the branch to origin",
            "git push",
            "rebase the branch onto trunk and push trunk",
        ] {
            assert!(delivers(delivery, &into), "{delivery}");
        }
        for work in [
            "Fix the merge queue in projects/core/src/runtime/team/queue.rs",
            "Merge the two config structs into main.rs",
            "Add a test for merges_cleanly in src/git/branches.rs",
            "Create a.txt with the single line alpha and commit it",
            "Push the parsed item onto the stack in the main loop",
            "Document how the team branch is made",
            "Merge the team branch only on the user's yes in delivery.rs",
            "Fix how `git push` errors are shown in tools/git",
            "Rename fn merge to fn combine",
        ] {
            assert!(!delivers(work, &into), "{work}");
        }

        for (gate, verb) in [
            ("git -C /repo merge --ff-only team/b93c2fb9", "merge"),
            ("cargo test && git push origin main", "push"),
            ("git -c user.name=x commit -am done", "commit"),
            (
                "(cd /repo; /usr/bin/git update-ref refs/heads/main HEAD)",
                "update-ref",
            ),
            ("git branch -f main HEAD", "branch"),
            ("git checkout main", "checkout"),
        ] {
            assert_eq!(moving_gate(gate), Some(verb), "{gate}");
        }
        for check in [
            "cargo test -p core",
            "git diff --exit-code",
            "git status --porcelain | grep -q a.txt",
            "git merge-base --is-ancestor main HEAD",
            "test -f a.txt && git log -1 --format=%s | grep -q alpha",
            "git branch --list main",
            "grep -q merge src/git.rs",
        ] {
            assert_eq!(moving_gate(check), None, "{check}");
        }
    }
}
