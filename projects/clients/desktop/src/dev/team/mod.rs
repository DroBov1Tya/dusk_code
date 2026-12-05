//! `fake=team|team-ended`: after `fake=chat`, the shown chat leads a team of members on a
//! plan of eight tasks, one in each status, with two fresh reviews (one approved, one
//! asking for a fix), a skipped task and the critic still to come, as the core tells it: a `Team`
//! event, `TaskChanged` for every task and the members' own events. `team-ended` is the
//! same team after it ended as stalled. The Overview and the plan strip get the answers
//! their requests would give. `fake=subagents|subagents-ended` asks three subagents in one
//! step, one done, one at work and one failed, or all ended. Made-up data only.

pub(super) mod team_sizes;

use dusk_protocol::{
    model::{ModelEvent, ToolCall},
    system::now_ms,
    thread::{
        DeliveryState, LogEntry, LogKind, Overview, PlanCounts, QueueEntry, QueueStep, Task,
        TaskDuty, TaskStatus, Team, TeamBranch, TeamDelivery, TeamEnd, TeamMember, TeamStatus,
        TeamUsed, ThreadEvent, agent_name,
    },
};
use gpui_kit::*;

use crate::workspace::Workspace;

/// A task of the made-up plan: its number, words, status, role and what else it holds.
struct Made {
    number: u32,
    text: &'static str,
    status: TaskStatus,
    role: &'static str,
    owned: bool,
    extra: serde_json::Value,
}

fn plan() -> Vec<Made> {
    use serde_json::json;
    let made = |number, text, status, role, owned, extra| Made {
        number,
        text,
        status,
        role,
        owned,
        extra,
    };
    vec![
        made(
            1,
            "Plan the cache layout",
            TaskStatus::Done,
            "architect",
            true,
            json!({ "acceptance": "A short note in docs/cache.md", "files": ["docs/cache.md"],
                    "steps": 14, "tokens": 61_000, "changes": 1 }),
        ),
        made(
            2,
            "Give Entry a deadline",
            TaskStatus::Done,
            "backend-engineer",
            true,
            json!({ "depends_on": ["t1"], "files": ["src/entry.rs"],
                    "branch": { "name": "agent/team-entry", "merge": "merged" },
                    "gate": { "kind": "command", "command": "cargo test -p cache" },
                    "result": "Status: done\nResult: Entry carries a deadline (src/entry.rs)\n\
                               Checked: cargo test -p cache, 14 passed\n\
                               Not checked: the sweep under load\nOpen: nothing",
                    "steps": 22, "tokens": 118_000, "changes": 2 }),
        ),
        made(
            3,
            "Remove expired entries in get()",
            TaskStatus::Running,
            "backend-engineer",
            true,
            json!({ "depends_on": ["t2"], "files": ["src/cache.rs"],
                    "branch": { "name": "agent/team-cache", "merge": "conflict",
                                "note": "merge conflict: the team branch conflicts with \
                                         yours in src/cache.rs",
                                "sync_attempts": 1 },
                    "brief": "get() compares the deadline with the clock and removes an entry past it.",
                    "acceptance": "Reading an expired key returns None and frees it",
                    "gate": { "kind": "command", "command": "cargo test -p cache" },
                    "attempts": 1, "reworks": 1,
                    "note": "review found 1 problem; show #t10",
                    "steps": 31, "tokens": 204_000, "changes": 1 }),
        ),
        made(
            4,
            "Write tests for expiry",
            TaskStatus::Blocked,
            "qa-engineer",
            true,
            json!({ "depends_on": ["t2"], "files": ["tests/expiry.rs"],
                    "acceptance": "Three tests: on read, by the sweep, and a live key kept",
                    "waits_on": "lead", "note": "which clock to mock: Instant or a fake clock?",
                    "attempts": 2,
                    "steps": 12, "tokens": 84_000 }),
        ),
        made(
            5,
            "Check the cache key handling",
            TaskStatus::Failed,
            "appsec-reviewer",
            true,
            json!({ "files": ["src/key.rs"], "attempts": 3, "reworks": 2, "skipped": true,
                    "retries": 1,
                    "gate": { "kind": "command", "command": "uv run pytest tests/test_key.py" },
                    "note": "gate failed, exit 127: uv: command not found | \
                             make sure uv is installed and on PATH",
                    "steps": 40, "tokens": 310_000 }),
        ),
        made(
            6,
            "Review the diff of src/cache.rs",
            TaskStatus::Review,
            "code-reviewer",
            true,
            json!({ "depends_on": ["t2"], "gate": { "kind": "user_confirmation" },
                    "steps": 9, "tokens": 52_000 }),
        ),
        made(
            7,
            "Measure memory growth",
            TaskStatus::Claimed,
            "sre-engineer",
            true,
            json!({ "depends_on": ["t3"], "steps": 0, "tokens": 0 }),
        ),
        made(
            8,
            "Write what changed",
            TaskStatus::Open,
            "docs",
            false,
            json!({ "depends_on": ["t6", "t7"], "files": ["CHANGELOG.md"] }),
        ),
        // The core's own rows: a fresh review of each task that changed files, and the
        // completeness check after the last wave.
        made(
            9,
            "Review 1 of #t2: Give Entry a deadline",
            TaskStatus::Done,
            "code-reviewer",
            true,
            json!({ "depends_on": ["t1"], "duty": "review", "review_of": "t2",
                    "result": "Verdict: approve\nChecked: read src/entry.rs, ran cargo test\n\
                               Not checked: nothing", "steps": 6, "tokens": 40_000 }),
        ),
        made(
            10,
            "Review 1 of #t3: Remove expired entries in get()",
            TaskStatus::Done,
            "code-reviewer",
            true,
            json!({ "depends_on": ["t2"], "duty": "review", "review_of": "t3",
                    "result": "Problem: high | src/cache.rs:88 | an entry past its deadline \
                               is returned once | compare before the read\nVerdict: fix\n\
                               Checked: cargo test -p cache\nNot checked: nothing",
                    "steps": 8, "tokens": 51_000 }),
        ),
        made(
            11,
            "Completeness check",
            TaskStatus::Open,
            "code-reviewer",
            false,
            json!({ "duty": "critic" }),
        ),
    ]
}

/// The thread of the member that holds task `number`; its name comes from it.
fn member_thread(number: u32) -> String {
    format!(
        "0190f1c2-7a3b-7c4d-8e5f-{:012x}",
        u64::from(number) * 0x9e37_79b9
    )
}

fn task(made: &Made, now: i64) -> Task {
    let mut json = serde_json::json!({
        "task_id": format!("t{}", made.number), "description": made.text,
        "done": made.status == TaskStatus::Done, "status": made.status.name(),
        "created_at": now - 3_400_000, "updated_at": now - 60_000 * i64::from(made.number),
        "items": [], "role": made.role, "phase": "expiry", "attempts": u32::from(made.owned),
        "model": made.owned.then_some("chatgpt/gpt-5.5"),
    });
    if made.owned {
        let thread_id = member_thread(made.number);
        json["owner"] =
            serde_json::json!({ "name": agent_name(&thread_id), "thread_id": thread_id });
    }
    if let (Some(json), Some(extra)) = (json.as_object_mut(), made.extra.as_object()) {
        json.extend(extra.clone());
    }
    serde_json::from_value(json).expect("a made-up task reads back")
}

fn team(lead: &str, ended: bool, plan: &[Made]) -> Team {
    let members = plan
        .iter()
        .filter(|made| made.owned)
        .rev()
        .map(|made| {
            let thread_id = member_thread(made.number);
            TeamMember {
                name: agent_name(&thread_id),
                thread_id,
                role: Some(made.role.into()),
                model: Some("chatgpt/gpt-5.5".into()),
                task_id: format!("t{}", made.number),
                // As the core writes it: the start of the task's text.
                summary: made.text.chars().take(60).collect(),
                status: made.status,
            }
        })
        .collect();
    let (status, used) = match ended {
        false => (
            TeamStatus::Running,
            TeamUsed {
                at_once: 2,
                steps: 182,
                tokens: 1_240_000,
                minutes: 23,
            },
        ),
        true => (
            TeamStatus::Ended(TeamEnd::Stalled),
            TeamUsed {
                at_once: 0,
                steps: 400,
                tokens: 2_310_000,
                minutes: 57,
            },
        ),
    };
    Team {
        thread_id: lead.into(),
        status,
        at_once: 3,
        used,
        members,
        started_at: Some(now_ms() - if ended { 60 } else { 23 } * 60_000),
        ended_at: ended.then(|| now_ms() - 3 * 60_000),
        winding_since: None,
        branch: Some(branch(ended)),
        goal: "Expired cache entries are gone on read and by the sweep; cargo test -p cache \
               passes"
            .into(),
    }
}

/// The team branch: tasks in its merge queue while the team runs, the one question
/// once it ended.
fn branch(ended: bool) -> TeamBranch {
    let entry = |id: &str, step| QueueEntry {
        task_id: id.into(),
        step,
    };
    TeamBranch {
        name: "dusk/team/5f3c9a2e".into(),
        into: "main".into(),
        queue: match ended {
            false => vec![
                entry("t6", QueueStep::Gating),
                entry("t7", QueueStep::Waiting),
                entry("t3", QueueStep::Resolving),
                entry("t4", QueueStep::Held),
            ],
            true => Vec::new(),
        },
        delivery: ended.then(|| TeamDelivery {
            state: DeliveryState::PendingApproval,
            commits: 9,
            files: 6,
            tasks: vec!["t1".into(), "t2".into(), "t6".into()],
            note: String::new(),
        }),
    }
}

/// What each member does now, as its own events say.
fn member_events(made: &Made) -> Vec<ThreadEvent> {
    let tool = |name: &str, arguments: serde_json::Value| {
        ThreadEvent::ToolStarted(ToolCall {
            id: format!("call-{name}"),
            name: name.into(),
            arguments,
        })
    };
    let started = ThreadEvent::Model(ModelEvent::Text("Reading the task.".into()));
    match made.status {
        TaskStatus::Running => vec![
            started,
            tool(
                "run_command",
                serde_json::json!({ "command": "cargo test -p cache" }),
            ),
        ],
        TaskStatus::Claimed => vec![started],
        TaskStatus::Failed => vec![ThreadEvent::Failed("the gate failed twice".into())],
        _ => vec![started, ThreadEvent::Idle],
    }
}

pub fn fake(ws: &mut Workspace, value: &str, cx: &mut Context<Workspace>) {
    let ended = value == "team-ended";
    let now = now_ms();
    let Some(lead) = ws.shown.clone() else {
        eprintln!("fake=team needs a shown chat: fake=chat first");
        return;
    };
    let mut made = plan();
    // The end gave the tasks at work back: they are open and owned by no one, so their
    // members drop off the roster, as the core sends it.
    if ended {
        for made in &mut made {
            if made.status.at_work() {
                made.status = TaskStatus::Open;
                made.owned = false;
            }
        }
    }
    let team = team(&lead, ended, &made);
    let tasks: Vec<Task> = made.iter().map(|made| task(made, now)).collect();
    if let Some(chat) = ws.chats.get_mut(&lead) {
        chat.tasks.clear();
        // The lead's call that set the team to work: the chat's card of the run.
        chat.apply(ThreadEvent::ToolStarted(ToolCall {
            id: "call-run".into(),
            name: "tasks".into(),
            arguments: serde_json::json!({ "action": "run" }),
        }));
        chat.apply(ThreadEvent::ToolFinished {
            call_id: "call-run".into(),
            result: dusk_protocol::tools::ToolResult::text("The team started.".into()),
        });
        for task in &tasks {
            chat.apply(ThreadEvent::TaskChanged(Box::new(task.clone())));
        }
        for made in made.iter().filter(|made| made.owned) {
            // The core announces each member as it gives it its task.
            let task_id = format!("t{}", made.number);
            chat.apply(ThreadEvent::SubagentStarted {
                call_id: dusk_protocol::thread::team_call_id(&task_id),
                thread_id: member_thread(made.number),
                agent: made.role.into(),
                task: made.text.into(),
                effort: None,
                model: Some("chatgpt/gpt-5.5".into()),
                task_id: Some(task_id),
            });
            for event in member_events(made) {
                chat.apply(ThreadEvent::Subagent {
                    thread_id: member_thread(made.number),
                    event: Box::new(event),
                });
            }
        }
        chat.apply(ThreadEvent::Team(team.clone()));
    }
    // The core counts the lead's work only.
    let mut counts = PlanCounts::default();
    for task in tasks.iter().filter(|task| task.duty == TaskDuty::Work) {
        let count = match task.status {
            TaskStatus::Open => &mut counts.open,
            TaskStatus::Claimed => &mut counts.claimed,
            TaskStatus::Running => &mut counts.running,
            TaskStatus::Blocked => &mut counts.blocked,
            TaskStatus::Review => &mut counts.review,
            TaskStatus::Done => &mut counts.done,
            TaskStatus::Failed => &mut counts.failed,
        };
        *count += 1;
    }
    let line = |minutes: i64, kind, text: &str| LogEntry {
        at: now - minutes * 60_000,
        kind,
        text: dusk_protocol::thread::Line::new(text).expect("a short log line"),
    };
    let mut log = vec![
        line(
            9,
            LogKind::Failed,
            "Task #5 failed: Check the cache key handling",
        ),
        line(21, LogKind::Done, "Task #2 done: Give Entry a deadline"),
        line(23, LogKind::Started, "Team started"),
    ];
    if ended {
        log.insert(
            0,
            line(0, LogKind::Stopped, "Team ended (steps) after 57m 0s"),
        );
    }
    ws.dock.counts = Some((lead.clone(), counts));
    ws.overview.chat = Some(lead);
    ws.overview.overview = Some(Overview {
        log,
        ..Overview::default()
    });
    ws.overview.plan = Some(counts);
    ws.overview.team = Some(team);
    cx.notify();
}

/// `fake=subagents|subagents-ended`: the shown chat asks three subagents in one step, as
/// the core tells it; they started 40 seconds ago.
pub fn subagents(ws: &mut Workspace, value: &str, cx: &mut Context<Workspace>) {
    let ended = value == "subagents-ended";
    let Some(chat) = ws.shown.clone().and_then(|id| ws.chats.get_mut(&id)) else {
        eprintln!("fake=subagents needs a shown chat: fake=chat first");
        return;
    };
    let asked = [
        ("Read the cache module", ThreadEvent::Idle),
        (
            "Measure memory growth",
            match ended {
                true => ThreadEvent::Idle,
                false => ThreadEvent::Model(ModelEvent::Text("Measuring".into())),
            },
        ),
        (
            "Check the cache key handling",
            ThreadEvent::Failed("the provider is unavailable".into()),
        ),
    ];
    for (index, (task, _)) in asked.iter().enumerate() {
        chat.apply(ThreadEvent::ToolStarted(ToolCall {
            id: format!("ask-{index}"),
            name: "ask_agent".into(),
            arguments: serde_json::json!({ "task": task }),
        }));
    }
    for (index, (task, last)) in asked.into_iter().enumerate() {
        let thread_id = format!("0000010{index}-fake");
        chat.apply(ThreadEvent::SubagentStarted {
            call_id: format!("ask-{index}"),
            thread_id: thread_id.clone(),
            agent: "general".into(),
            task: task.into(),
            effort: None,
            model: Some("chatgpt/gpt-5.5".into()),
            task_id: None,
        });
        chat.apply(ThreadEvent::ToolFinished {
            call_id: format!("ask-{index}"),
            result: dusk_protocol::tools::ToolResult::text("sent".into()),
        });
        let started = ThreadEvent::Model(ModelEvent::Text("Reading the task.".into()));
        for event in [started, last] {
            chat.apply(ThreadEvent::Subagent {
                thread_id: thread_id.clone(),
                event: Box::new(event),
            });
        }
        if let Some(agent) = chat.agents.get_mut(&thread_id) {
            agent.started_at -= 40_000;
        }
    }
    cx.notify();
}

/// `fake=agent-approvals`: after `fake=subagents`, the agents' context fill and
/// compactions, and three requests for approval open at once: one of the chat's own and
/// two of the subagent at work, lifted into the chat as the core's wrapped events are.
pub fn agent_approvals(ws: &mut Workspace, cx: &mut Context<Workspace>) {
    use dusk_protocol::{
        thread::{Compaction, ThreadTokens},
        tools::{ApprovalRequest, Request},
    };
    let Some(chat) = ws.shown.clone().and_then(|id| ws.chats.get_mut(&id)) else {
        eprintln!("fake=agent-approvals needs fake=subagents first");
        return;
    };
    let agents: Vec<String> = chat.agents.keys().cloned().collect();
    for (index, thread_id) in agents.iter().enumerate() {
        let wrap = |event| ThreadEvent::Subagent {
            thread_id: thread_id.clone(),
            event: Box::new(event),
        };
        let tokens = ThreadTokens {
            context: 38_000 + 61_000 * index as u64,
            ..ThreadTokens::default()
        };
        chat.apply(wrap(ThreadEvent::Tokens {
            tokens,
            limit: 272_000,
        }));
        for compaction in 0..index {
            chat.apply(wrap(ThreadEvent::CompactionFinished(Compaction {
                compaction_id: compaction as i64,
                thread_id: thread_id.clone(),
                through_sequence: 10,
                summary: "so far".into(),
                summary_tokens: 400,
            })));
        }
    }
    let command = |id, command: &str| {
        ThreadEvent::Approval(ApprovalRequest {
            id,
            request: Request::Command {
                command: command.into(),
            },
            session: Some("uv".into()),
            steps: Vec::new(),
            diff: None,
        })
    };
    chat.apply(command(1, "git push origin agent/cache-fix"));
    if let Some(working) = agents.get(1) {
        for (id, line) in [
            (2, "uv run pytest -q tests/cache"),
            (3, "uv pip install fakeredis"),
        ] {
            chat.apply(ThreadEvent::Subagent {
                thread_id: working.clone(),
                event: Box::new(command(id, line)),
            });
        }
    }
    ws.approval_shown = Some(2);
    cx.notify();
}
