//! The rows of each category of the settings list.

use super::lines::{
    agent_row, described, indented, manual_context_line, mcp_row, mcp_tool_row, memory_size_row,
    note, right, skill_row, switch_row,
};
use super::{Row, SettingsWindow};
use crate::app::{McpRow, SettingCategory};
use crate::ui::windows::{
    theme::{
        ACCENT, DUSK, FAILED, HAIRLINE, NEGATIVE, OFF, ON, TEXT, TEXT_SOFT, WARNING, bold, dim, fg,
        rgb,
    },
    wrap,
};
use dusk_protocol::{
    config::{ApprovalPolicy, ContextPolicy, ContextPreset, NO_SANDBOX, SearchHit, SettingRow},
    release::Channel,
    theme::THEMES,
    thread::short_size,
};
use ratatui::{
    style::Style,
    text::{Line, Span},
};

impl SettingsWindow<'_> {
    /// The theme worn, changed with left and right.
    fn theme_row(&self, width: usize) -> Row {
        let worn = dusk_protocol::theme::find(&self.view.theme);
        let line = right(
            vec![Span::raw("  theme")],
            Span::styled(format!("\u{2212} {} +  ", worn.name), fg(TEXT)),
            width,
        );
        let about = "    every client wears it; enter on one below, or left and right here";
        described(
            Row {
                lines: vec![line],
                switch: None,
                lead: 0,
            },
            about,
            width,
        )
    }

    /// A theme of the list: a strip of its colours and its name, the one worn marked.
    fn theme_choice(&self, theme: &dusk_protocol::theme::Theme) -> Row {
        let worn = dusk_protocol::theme::find(&self.view.theme).id == theme.id;
        let (mark, name) = if worn {
            (
                Span::styled(ON, fg(ACCENT)),
                Span::styled(theme.name, bold(TEXT)),
            )
        } else {
            (
                Span::styled(OFF, dim()),
                Span::styled(theme.name, fg(TEXT_SOFT)),
            )
        };
        let mut spans = vec![Span::raw("    "), mark, Span::raw(" ")];
        spans.extend(
            theme
                .swatches()
                .into_iter()
                .map(|color| Span::styled("\u{2588}\u{2588}", fg(rgb(color)))),
        );
        spans.extend([Span::raw("  "), name]);
        Row {
            lines: vec![Line::from(spans)],
            switch: None,
            lead: 0,
        }
    }

    /// The rows of the list: the search's hits while it is open, else the category's,
    /// a changed one with a dot before its name.
    pub(super) fn rows(&self, width: usize) -> Vec<Row> {
        if let Some(input) = &self.view.search {
            let hits = self.view.hits();
            if hits.is_empty() && !input.text.trim().is_empty() {
                return vec![Row {
                    lines: vec![Line::from(Span::styled("  Nothing found", dim()))],
                    switch: None,
                    lead: 0,
                }];
            }
            return hits
                .into_iter()
                .map(|hit| {
                    let place = match hit {
                        SearchHit::Page(page) => page.group().label(),
                        SearchHit::Row(row) => row.page().label(),
                    };
                    Row {
                        lines: vec![right(
                            vec![Span::raw(format!("  {}", hit.label().to_lowercase()))],
                            Span::styled(format!("{}  ", place.to_lowercase()), dim()),
                            width,
                        )],
                        switch: None,
                        lead: 0,
                    }
                })
                .collect();
        }
        let mut rows = self.category_rows(width);
        for (index, row) in rows.iter_mut().enumerate() {
            if !self.view.marked(index) {
                continue;
            }
            let Some(line) = row.lines.get_mut(row.lead) else {
                continue;
            };
            // The name starts after two spaces; the dot takes the first.
            if let Some(first) = line.spans.first_mut()
                && let Some(rest) = first.content.strip_prefix("  ")
            {
                let rest = Span::styled(format!(" {rest}"), first.style);
                *first = Span::styled("\u{2022}", fg(ACCENT));
                line.spans.insert(1, rest);
            }
        }
        rows
    }

    fn category_rows(&self, width: usize) -> Vec<Row> {
        match self.view.category {
            // The group's name stands beside its first category, as the other apps head
            // each group of their menus.
            None => SettingCategory::ALL
                .iter()
                .enumerate()
                .map(|(index, category)| {
                    let group = category.page().group();
                    let first =
                        index == 0 || SettingCategory::ALL[index - 1].page().group() != group;
                    let label = if first {
                        group.label().to_lowercase()
                    } else {
                        String::new()
                    };
                    Row {
                        lines: vec![right(
                            vec![
                                Span::styled(format!("  {label:<11}"), dim()),
                                Span::raw(category.name()),
                            ],
                            Span::styled("open > ", dim()),
                            width,
                        )],
                        switch: None,
                        lead: 0,
                    }
                })
                .collect(),
            Some(SettingCategory::Models) => self.model_rows(width),
            Some(SettingCategory::Chat) => self.chat_rows(width),
            Some(SettingCategory::WebAccess) => self.web_rows(width),
            Some(SettingCategory::Secrets) => self.secret_rows(width),
            Some(SettingCategory::AboutMe) => self.about_rows(width),
            Some(SettingCategory::StoreSources) => self.source_rows(width),
            Some(SettingCategory::Agents) => self.agent_rows(width),
            Some(SettingCategory::Tools) => self.tool_rows(width),
            Some(SettingCategory::Personalize) => {
                let about = "    keeps what you ask it to remember in MEMORY.md; the size is \
                             memory.max_chars in config.yml";
                vec![
                    described(
                        switch_row(vec![Span::raw("  memory")], self.view.memory.enabled, width),
                        about,
                        width,
                    ),
                    memory_size_row(
                        "  memory size, characters",
                        self.view.memory.max_chars,
                        self.view.memory.enabled,
                        width,
                    ),
                    described(
                        switch_row(
                            vec![Span::raw("  work history")],
                            self.view.work_history.enabled,
                            width,
                        ),
                        "    facts of the project in this folder, apart from your own memory",
                        width,
                    ),
                    memory_size_row(
                        "  work history size, characters",
                        self.view.work_history.max_chars,
                        self.view.work_history.enabled,
                        width,
                    ),
                    described(
                        switch_row(
                            vec![Span::raw("  skill fixes")],
                            self.view.skill_nudges,
                            width,
                        ),
                        "    after you correct the agent, it may propose a small fix to the skill \
                         it used",
                        width,
                    ),
                ]
            }
            Some(SettingCategory::Limits) => self.limit_rows(width),
            Some(SettingCategory::VersionControl) => {
                let shown = match self.view.branch_prefix.as_str() {
                    "" => "none".to_owned(),
                    prefix => prefix.to_owned(),
                };
                let mut lines = vec![right(
                    vec![Span::raw("  branch prefix")],
                    Span::styled(format!("{shown}  "), fg(TEXT)),
                    width,
                )];
                if let Some(input) = &self.view.branch_input {
                    lines.push(manual_context_line(input, width));
                }
                let row = Row {
                    lines,
                    switch: None,
                    lead: 0,
                };
                let about =
                    "    the start of the branch names it creates, such as dusk/; empty adds none";
                vec![described(row, about, width)]
            }
            Some(SettingCategory::Appearance) => {
                let minutes = match self.view.idle_screen_minutes {
                    0 => "off".to_owned(),
                    minutes => format!("{minutes} min"),
                };
                let line = right(
                    vec![Span::raw("  idle screen")],
                    Span::styled(format!("\u{2212} {minutes} +  "), fg(TEXT)),
                    width,
                );
                let row = Row {
                    lines: vec![line],
                    switch: None,
                    lead: 0,
                };
                let about = "    an animation after this long with no input and no work; 0 is off";
                let mut rows = vec![described(row, about, width), self.theme_row(width)];
                rows.extend(THEMES.iter().map(|theme| self.theme_choice(theme)));
                rows
            }
            Some(SettingCategory::System) => {
                let mut rows = vec![self.clear_logs_row(width)];
                rows.extend(self.system_rows(width));
                rows
            }
            Some(SettingCategory::Access) => {
                let mut rows: Vec<Row> = ApprovalPolicy::ALL
                    .into_iter()
                    .map(|policy| self.access_row(policy, width))
                    .collect();
                rows.extend(self.arbiter_rows(width));
                rows
            }
            Some(SettingCategory::Advanced) => {
                let logs = "    off: no log files and no traces are written or sent, from now on";
                let sent = self.view.traces_endpoint.as_deref().unwrap_or("none");
                let mut lines = vec![right(
                    vec![Span::raw("  traces to")],
                    Span::styled(format!("{sent}  "), fg(TEXT)),
                    width,
                )];
                if let Some(input) = &self.view.traces_input {
                    lines.push(manual_context_line(input, width));
                }
                let traces = Row {
                    lines,
                    switch: None,
                    lead: 0,
                };
                let mut rows = vec![
                    described(
                        switch_row(vec![Span::raw("  logs")], self.view.logging, width),
                        logs,
                        width,
                    ),
                    described(
                        traces,
                        "    an OpenTelemetry collector, from the next start; empty sends none",
                        width,
                    ),
                    described(
                        switch_row(
                            vec![Span::raw("  keep reasoning")],
                            self.view.record_reasoning,
                            width,
                        ),
                        "    chats keep the model's reasoning and tool calls; off, only answers",
                        width,
                    ),
                    described(
                        switch_row(
                            vec![Span::raw("  record file changes")],
                            self.view.record_changes,
                            width,
                        ),
                        "    files a command changes are noted with their diffs, for /files",
                        width,
                    ),
                ];
                rows.extend(self.danger_rows(width));
                rows
            }
            Some(SettingCategory::Notifications) => vec![
                described(
                    switch_row(
                        vec![Span::raw("  notifications")],
                        self.view.notifications,
                        width,
                    ),
                    "    tell when a turn ends or a question waits; for every app",
                    width,
                ),
                described(
                    switch_row(
                        vec![Span::raw("  bell")],
                        self.view.sound_notifications,
                        width,
                    ),
                    "    ring the terminal bell with each one",
                    width,
                ),
            ],
            Some(SettingCategory::Updates) => {
                let dev = self.view.update_channel == Channel::Dev;
                let about = "    on: every tag, pre-releases too; off: full releases only. \
                             /update and duskcode --update follow it";
                let checked = match self.checked.map(|at| at.elapsed().as_secs() / 60) {
                    None => "not checked yet".to_owned(),
                    Some(0) => "checked just now".to_owned(),
                    Some(1) => "checked 1 min ago".to_owned(),
                    Some(minutes) => format!("checked {minutes} min ago"),
                };
                let check = Row {
                    lines: vec![right(
                        vec![Span::raw("  check for updates")],
                        Span::styled(format!("{checked}  open >  "), dim()),
                        width,
                    )],
                    switch: None,
                    lead: 0,
                };
                vec![
                    described(
                        switch_row(vec![Span::raw("  dev channel")], dev, width),
                        about,
                        width,
                    ),
                    described(
                        check,
                        "    asks GitHub for the newest release and shows how to install it",
                        width,
                    ),
                ]
            }
            Some(SettingCategory::Skills) => {
                let mut rows: Vec<Row> = self
                    .view
                    .skills
                    .iter()
                    .map(|skill| skill_row(skill, self.view.editor.is_none(), width))
                    .collect();
                if rows.is_empty() {
                    rows.push(note("  no skills: add folders with a SKILL.md to skills/"));
                }
                rows
            }
            Some(SettingCategory::Mcp) => {
                let mut rows: Vec<Row> = self
                    .view
                    .mcp_rows()
                    .into_iter()
                    .map(|row| match row {
                        McpRow::Server(server) => {
                            mcp_row(server, self.view.mcp_open.contains(&server.name), width)
                        }
                        McpRow::Tool(_, tool) => mcp_tool_row(tool, width),
                    })
                    .collect();
                if rows.is_empty() {
                    rows.push(note("  no MCP servers: press n to add one"));
                }
                rows
            }
        }
    }

    /// An approval mode as a radio row, its text as the welcome has it; Full access warns.
    fn access_row(&self, policy: ApprovalPolicy, width: usize) -> Row {
        let active = self.view.approvals == policy;
        let usable = policy != ApprovalPolicy::Sandbox || self.view.sandbox;
        let name = match (policy, active) {
            (ApprovalPolicy::FullAccess, _) => fg(WARNING),
            (_, true) => fg(TEXT),
            _ => Style::new(),
        };
        let mut lines = vec![Line::from(vec![
            Span::styled(
                format!("  {} ", if active { ON } else { OFF }),
                fg(if active { ACCENT } else { HAIRLINE }),
            ),
            Span::styled(policy.title(), if usable { name } else { dim() }),
        ])];
        let about = if usable { policy.about() } else { NO_SANDBOX };
        lines.extend(indented(about, dim(), "    ", width));
        Row {
            lines,
            switch: None,
            lead: 0,
        }
    }

    /// What new chats start with (model, effort), the context window of that model, a
    /// model by name, the subagent tiers and the providers, each group under a heading.
    pub(super) fn model_rows(&self, width: usize) -> Vec<Row> {
        let mut rows = self.new_chat_rows(width);
        let policies = [
            ContextPolicy::Auto,
            ContextPolicy::Fixed(ContextPreset::K128),
            ContextPolicy::Fixed(ContextPreset::K256),
            ContextPolicy::Fixed(ContextPreset::K512),
            ContextPolicy::Fixed(ContextPreset::M1),
        ];
        let names = ["Auto (the model's window)", "128k", "256k", "512k", "1M"];
        let mut context: Vec<Row> = policies
            .into_iter()
            .zip(names)
            .map(|(policy, name)| {
                let active = self.view.context_policy == Some(policy);
                Row {
                    lines: vec![Line::from(vec![
                        Span::styled(
                            format!("  {} ", if active { ON } else { OFF }),
                            fg(if active { ACCENT } else { HAIRLINE }),
                        ),
                        Span::styled(
                            format!("context {name}"),
                            if active { fg(TEXT) } else { Style::new() },
                        ),
                    ])],
                    switch: None,
                    lead: 0,
                }
            })
            .collect();
        let manual = match &self.view.manual_context {
            Some(_) => "manual tokens:".into(),
            None => match self.view.context_policy {
                Some(ContextPolicy::Manual(tokens)) => format!("manual: {tokens} tokens"),
                _ => "manual token count...".into(),
            },
        };
        let active = matches!(self.view.context_policy, Some(ContextPolicy::Manual(_)));
        let mut manual_lines = vec![Line::from(vec![
            Span::styled(
                format!("  {} ", if active { ON } else { OFF }),
                fg(if active { ACCENT } else { HAIRLINE }),
            ),
            Span::styled(
                format!("context {manual}"),
                fg(if self.view.manual_context.is_some() {
                    ACCENT
                } else {
                    TEXT_SOFT
                }),
            ),
        ])];
        if let Some(input) = &self.view.manual_context {
            manual_lines.push(manual_context_line(input, width));
        }
        context.push(Row {
            lines: manual_lines,
            switch: None,
            lead: 0,
        });
        let title = match self.view.selected_model.as_deref() {
            Some(model) => format!(
                "  context window of {}",
                wrap::clip(model, width.saturating_sub(22))
            ),
            None => "  context window: choose a model first".to_owned(),
        };
        let mut heading = vec![
            Line::default(),
            Line::from(Span::styled(title, bold(TEXT))),
            Line::from(Span::styled(
                format!(
                    "  effective input limit: {} tokens (model window is the ceiling)",
                    self.view.effective_limit
                ),
                fg(TEXT_SOFT),
            )),
        ];
        if let Some(error) = &self.view.model_error {
            heading.extend(indented(error, fg(NEGATIVE), "  ", width));
        }
        context[0].lead = heading.len();
        heading.append(&mut context[0].lines);
        context[0].lines = heading;
        rows.extend(context);
        rows.push(self.by_name_row(width));
        rows.extend(self.tier_rows(width));
        rows.push(Row {
            lines: vec![
                Line::default(),
                Line::from(vec![
                    Span::raw("  providers  "),
                    Span::styled("connect, check or remove  open >", dim()),
                ]),
            ],
            switch: None,
            lead: 1,
        });
        rows
    }

    /// How many agents work at once and how long a model call may take.
    pub(super) fn limit_rows(&self, width: usize) -> Vec<Row> {
        let row = |name: &str, value: String, about: &str| {
            let line = right(
                vec![Span::raw(format!("  {name}"))],
                Span::styled(format!("\u{2212} {value} +  "), fg(TEXT)),
                width,
            );
            let row = Row {
                lines: vec![line],
                switch: None,
                lead: 0,
            };
            described(row, about, width)
        };
        vec![
            row(
                "concurrent agents",
                self.view.max_agents_at_work.to_string(),
                "    subagents at work across all threads",
            ),
            row(
                "model timeout, s",
                self.view.model_timeout_seconds.to_string(),
                "    silence a model call waits out before it is given up",
            ),
            row(
                "tries per call",
                self.view.max_attempts.to_string(),
                "    attempts of one call that wrote nothing, the first included",
            ),
            row(
                "teams",
                on_off(self.view.teams),
                "    in TEAM mode a plan runs as a team of agents; off, it stays a task list",
            ),
            row(
                "team members at once",
                self.view.team_at_once.to_string(),
                "    members of one team at work together, never more than concurrent agents",
            ),
            row(
                "wait for the provider",
                on_off(self.view.wait_for_provider),
                "    when a provider is busy or out of reach, wait and go on instead of failing",
            ),
            row(
                "resume within, min",
                (self.view.resume_within_seconds / 60).to_string(),
                "    a turn cut off by a restart goes on by itself if this recent; older asks",
            ),
        ]
    }

    /// The switches that keep a chat's context small, under a heading of their own; each
    /// line under its name wraps, since it says what the switch costs.
    pub(super) fn economy_rows(&self, width: usize) -> Vec<Row> {
        let view = &self.view;
        let saved = [
            (SettingRow::DropOldOutputs, on_off(view.drop_old_outputs)),
            (SettingRow::DropKeepTurns, view.drop_keep_turns.to_string()),
            (SettingRow::StubResults, on_off(view.stub_results)),
            (SettingRow::ShapeOutput, on_off(view.shape_output)),
            (SettingRow::CompactEarly, on_off(view.compact_early)),
            (SettingRow::StablePrefix, on_off(view.stable_prefix)),
        ];
        let mut rows: Vec<Row> = saved
            .into_iter()
            .map(|(setting, value)| {
                let mut lines = vec![right(
                    vec![Span::raw(format!("  {}", setting.label().to_lowercase()))],
                    Span::styled(format!("\u{2212} {value} +  "), fg(TEXT)),
                    width,
                )];
                lines.extend(indented(setting.hint(), dim(), "    ", width));
                Row {
                    lines,
                    switch: None,
                    lead: 0,
                }
            })
            .collect();
        let mut heading = vec![
            Line::default(),
            Line::from(Span::styled("  economy", bold(TEXT))),
        ];
        rows[0].lead = heading.len();
        heading.append(&mut rows[0].lines);
        rows[0].lines = heading;
        rows
    }

    /// The limit first, then the tree, then what is wrong with the agents folder.
    pub(super) fn agent_rows(&self, width: usize) -> Vec<Row> {
        let mut rows = vec![Row {
            lines: vec![right(
                vec![Span::raw("  concurrent agents")],
                Span::styled(
                    format!("\u{2212} {} +  ", self.view.max_agents_at_work),
                    fg(TEXT),
                ),
                width,
            )],
            switch: None,
            lead: 0,
        }];
        rows.extend(self.view.agents.iter().map(|agent| agent_row(agent, width)));
        for problem in &self.view.problems {
            rows.push(Row {
                lines: vec![Line::from(Span::styled(
                    format!("  {FAILED} {}: {}", problem.node, problem.reason),
                    fg(NEGATIVE),
                ))],
                switch: None,
                lead: 0,
            });
        }
        for skipped in &self.view.skipped {
            rows.push(note(&format!("  {}: {}", skipped.node, skipped.reason)));
        }
        if self.view.agents.len() <= 2 {
            rows.push(note(
                "  add folders with an AGENT.md to agents/ for expert agents",
            ));
        }
        rows
    }

    /// `left`, clipped to leave room for an on/off switch at the right edge.
    /// Tools grouped by kind, each group under its name.
    pub(super) fn tool_rows(&self, width: usize) -> Vec<Row> {
        let mut rows = Vec::new();
        let mut kind = None;
        for (index, tool) in self.view.tools.iter().enumerate() {
            let mut row = switch_row(
                vec![Span::raw(format!("    {}", tool.name))],
                tool.enabled,
                width,
            );
            // The selected tool says what the model is told it does.
            if index == self.view.selected && !tool.description.trim().is_empty() {
                row.lines
                    .extend(indented(tool.description.trim(), dim(), "      ", width));
            }
            if kind != Some(tool.kind) {
                kind = Some(tool.kind);
                let gap = if rows.is_empty() {
                    vec![]
                } else {
                    vec![Line::default()]
                };
                row.lead = gap.len() + 1;
                let heading =
                    Line::from(Span::styled(format!("  {}", tool.kind.name()), bold(DUSK)));
                row.lines = [gap, vec![heading], row.lines].concat();
            }
            rows.push(row);
        }
        rows
    }

    /// The process first, then what the records take on disk.
    pub(super) fn system_rows(&self, width: usize) -> Vec<Row> {
        let Some((report, _)) = &self.view.system else {
            return vec![note("  reading...")];
        };
        let value = |left: &str, value: String| Row {
            lines: vec![right(
                vec![Span::raw(format!("    {left}"))],
                Span::styled(format!("{value}  "), fg(TEXT)),
                width,
            )],
            switch: None,
            lead: 0,
        };
        let heading = |text: &str| Row {
            lines: vec![
                Line::default(),
                Line::from(Span::styled(format!("  {text}"), bold(DUSK))),
            ],
            switch: None,
            lead: 0,
        };
        let mut rows = vec![heading("application")];
        match report.total() {
            Some(process) => {
                rows.push(value("memory in use", short_size(process.resident_bytes)));
                rows.push(value(
                    "processor",
                    format!("{:.1}% of a core", process.cpu_percent),
                ));
            }
            None => rows.push(note("    ps is not available here")),
        }
        let database = report.database_bytes + report.wal_bytes;
        rows.push(heading("records on disk"));
        rows.push(value("database", short_size(database)));
        rows.push(value(
            "  of it, write-ahead log",
            short_size(report.wal_bytes),
        ));
        rows.push(value("image cards", short_size(report.artifacts_bytes)));
        rows.push(value("logs", short_size(report.logs_bytes)));
        rows.push(value(
            "threads / messages",
            format!("{} / {}", report.threads, report.messages),
        ));
        rows
    }
}

pub(super) fn on_off(on: bool) -> String {
    match on {
        true => "on".into(),
        false => "off".into(),
    }
}
