//! The rows of the later pages: the defaults of new chats and the subagent tiers on the
//! models page, the chat page, the arbiter under the approval modes, web access, the
//! secrets, the profile and snippets, the store sources, clearing the logs and the
//! danger zone; and the picker and one-line box those rows open.

use super::lines::{described, indented, manual_context_line, note, right, switch_row};
use super::{Row, SettingsWindow};
use crate::app::settings::{
    AboutRow, HIDE_KEYS_ROW, LineTarget, PickFor, REMOVE_PROVIDERS_ROW, REMOVE_WORD,
    SOURCE_FORM_ROWS,
};
use crate::app::{HitTarget, Input, SettingCategory, SettingsHit};
use crate::ui::windows::{
    theme::{
        ACCENT, DUSK, NEGATIVE, OFF, ON, POSITIVE, RAISED, TEXT, TEXT_SOFT, WARNING, bold, dim, fg,
    },
    wrap,
};
use dusk_protocol::{
    config::{ModelTier, SettingRow},
    model::Effort,
    plugin::Tier,
};
use ratatui::{
    Frame,
    layout::Rect,
    style::Style,
    text::{Line, Span},
    widgets::Paragraph,
};

/// A row of a name and a value at the right edge.
fn value_row(name: &str, value: String, style: Style, width: usize) -> Row {
    Row {
        lines: vec![right(
            vec![Span::raw(format!("  {name}"))],
            Span::styled(format!("{value}  "), style),
            width,
        )],
        switch: None,
        lead: 0,
    }
}

/// Puts heading lines over a row, outside what is selected.
fn headed(mut row: Row, mut heading: Vec<Line<'static>>) -> Row {
    row.lead += heading.len();
    heading.append(&mut row.lines);
    row.lines = heading;
    row
}

/// A blank line, then a bold title and, when there is one, a dim line under it.
fn heading(title: &str, about: &str, width: usize) -> Vec<Line<'static>> {
    let mut lines = vec![
        Line::default(),
        Line::from(Span::styled(format!("  {title}"), bold(TEXT))),
    ];
    if !about.is_empty() {
        lines.extend(indented(about, dim(), "  ", width));
    }
    lines
}

fn tier_word(tier: Tier) -> &'static str {
    match tier {
        Tier::Official => "official",
        Tier::Verified => "verified",
        Tier::Community => "community",
        Tier::Unverified => "unverified",
        Tier::Local => "local",
    }
}

impl SettingsWindow<'_> {
    /// The box of the open one-line edit under its row, with why it was refused.
    fn line_box(&self, target: LineTarget, width: usize) -> Vec<Line<'static>> {
        let Some(line) = self.view.line.as_ref().filter(|line| line.target == target) else {
            return Vec::new();
        };
        let mut lines = vec![if line.masked() {
            // A secret is drawn as one star a character, never as itself.
            let mut shown = Input::default();
            shown.set("*".repeat(line.input.text.chars().count()));
            shown.cursor = line.input.text[..line.input.cursor].chars().count();
            manual_context_line(&shown, width)
        } else {
            manual_context_line(&line.input, width)
        }];
        if let Some(error) = &line.error {
            lines.extend(indented(error, fg(NEGATIVE), "    ", width));
        }
        lines
    }

    /// Why the last request of the page failed, over its first row.
    fn with_problem(&self, mut rows: Vec<Row>, width: usize) -> Vec<Row> {
        if let (Some(problem), Some(first)) = (&self.view.pages.problem, rows.first_mut()) {
            let lines = indented(problem, fg(NEGATIVE), "  ", width);
            let row = std::mem::replace(
                first,
                Row {
                    lines: Vec::new(),
                    switch: None,
                    lead: 0,
                },
            );
            *first = headed(row, lines);
        }
        rows
    }

    /// The model and effort new chats start with.
    pub(super) fn new_chat_rows(&self, width: usize) -> Vec<Row> {
        let model = self
            .view
            .selected_model
            .clone()
            .unwrap_or_else(|| "no model chosen".to_owned());
        let model = value_row(
            "model",
            format!("{}  open >", wrap::clip(&model, width.saturating_sub(24))),
            fg(TEXT),
            width,
        );
        let model = headed(
            described(model, "    the model a new chat starts with", width),
            {
                let mut lines = vec![Line::from(Span::styled("  new chats", bold(TEXT)))];
                lines.extend(indented(
                    "each chat keeps its own model and effort; /model and /effort change them \
                     for the open chat",
                    dim(),
                    "  ",
                    width,
                ));
                lines
            },
        );
        let effort = self.view.effort.map_or("default", Effort::name);
        let effort = described(
            value_row("effort", format!("{effort}  open >"), fg(TEXT), width),
            "    how hard the model thinks",
            width,
        );
        vec![model, effort]
    }

    /// A model the provider does not list, typed as provider/model.
    pub(super) fn by_name_row(&self, width: usize) -> Row {
        let mut row = value_row("use a model by name", "open >".into(), dim(), width);
        row.lines
            .extend(self.line_box(LineTarget::ModelByName, width));
        let row = described(
            row,
            "    provider/model, for providers that don't list their models",
            width,
        );
        headed(row, vec![Line::default()])
    }

    /// The strong, default and weak models subagents may be given.
    pub(super) fn tier_rows(&self, width: usize) -> Vec<Row> {
        let mut rows: Vec<Row> = ModelTier::ALL
            .into_iter()
            .map(|tier| {
                let state = self.view.tiers.get(tier);
                let chosen = state.chosen.as_deref().unwrap_or("same as the chat");
                let mut row = value_row(
                    tier.name(),
                    wrap::clip(chosen, width.saturating_sub(14)),
                    fg(TEXT),
                    width,
                );
                if let Some(model) = state.chosen.as_deref().filter(|_| state.missing) {
                    let provider = model
                        .split_once('/')
                        .map_or(model, |(provider, _)| provider);
                    row.lines.extend(indented(
                        &format!("{provider} is not connected, so the chat's model answers"),
                        fg(WARNING),
                        "    ",
                        width,
                    ));
                }
                let hint = match tier {
                    ModelTier::Strong => SettingRow::StrongModel.hint(),
                    ModelTier::Default => SettingRow::DefaultModel.hint(),
                    ModelTier::Weak => SettingRow::WeakModel.hint(),
                };
                described(row, &format!("    {hint}"), width)
            })
            .collect();
        let first = rows.remove(0);
        rows.insert(
            0,
            headed(
                first,
                heading(
                    "subagent models",
                    "the levels an agent can give the subagents it asks; unset uses the \
                     chat's model",
                    width,
                ),
            ),
        );
        rows
    }

    /// The mode, when a chat compacts, then the economy.
    pub(super) fn chat_rows(&self, width: usize) -> Vec<Row> {
        let view = &self.view;
        let mode = described(
            value_row(
                "mode",
                format!("{}  open >", view.mode.to_lowercase()),
                fg(TEXT),
                width,
            ),
            "    what the chat may do and how it is told; Tab walks them in a chat",
            width,
        );
        let step = |name: &str, value: String, about: &str| {
            described(
                value_row(name, format!("\u{2212} {value} +"), fg(TEXT), width),
                about,
                width,
            )
        };
        let mut rows = vec![
            mode,
            step(
                "auto-compaction",
                super::rows::on_off(view.auto_compact),
                "    summarize older messages when the context fills up",
            ),
            step(
                "compact at, %",
                view.auto_compact_percent.to_string(),
                match view.auto_compact {
                    true => "    how full the context gets before it is summarized",
                    false => "    off: chats will stop when the context fills up",
                },
            ),
        ];
        rows.extend(self.economy_rows(width));
        rows
    }

    /// Auto mode's arbiter, under the approval modes.
    pub(super) fn arbiter_rows(&self, width: usize) -> Vec<Row> {
        let arbiter = &self.view.arbiter;
        let model = arbiter.model.as_deref().unwrap_or("the chat's model");
        let mut model_row = value_row(
            "arbiter model",
            wrap::clip(model, width.saturating_sub(18)),
            fg(TEXT),
            width,
        );
        model_row
            .lines
            .extend(self.line_box(LineTarget::ArbiterModel, width));
        let model_row = headed(
            described(
                model_row,
                "    judges the approvals in Auto mode; empty uses the chat's",
                width,
            ),
            heading("auto mode", "", width),
        );
        let prompt = match arbiter.prompt {
            Some(_) => "your own  open >",
            None => "default  open >",
        };
        let prompt = described(
            value_row("review prompt", prompt.into(), fg(TEXT), width),
            "    how the arbiter judges; it cannot widen what the approval mode allows",
            width,
        );
        vec![model_row, prompt]
    }

    pub(super) fn web_rows(&self, width: usize) -> Vec<Row> {
        let web = &self.view.pages.web;
        let serve = described(
            switch_row(
                vec![Span::raw("  serve the chats")],
                web.url.is_some(),
                width,
            ),
            "    opens the chats in a browser; this terminal serves them while it runs",
            width,
        );
        let others = switch_row(vec![Span::raw("  other devices")], web.others, width);
        let others = match web.others {
            true => {
                let mut row = others;
                row.lines.extend(indented(
                    "anyone on your network who holds the address can use your agents and \
                     files; the traffic is not encrypted",
                    fg(WARNING),
                    "    ",
                    width,
                ));
                row
            }
            false => described(
                others,
                "    off: only this machine. on: phones and computers on your network too",
                width,
            ),
        };
        let mut port = value_row("port", web.port.to_string(), fg(TEXT), width);
        port.lines.extend(self.line_box(LineTarget::Port, width));
        let port = described(port, "    set while the server is stopped", width);
        let mut rows = vec![serve, others, port];
        if let Some(url) = &web.url {
            let mut lines = vec![Line::from(Span::raw("  address"))];
            lines.extend(indented(url, fg(ACCENT), "    ", width));
            lines.extend(indented(
                "open it once; the part after # signs in this browser for this run. Enter \
                 copies it",
                dim(),
                "    ",
                width,
            ));
            rows.push(headed(
                Row {
                    lines,
                    switch: None,
                    lead: 0,
                },
                vec![Line::default()],
            ));
        }
        self.with_problem(rows, width)
    }

    /// Which secrets the keychain holds; never a value.
    pub(super) fn secret_rows(&self, width: usize) -> Vec<Row> {
        let hide = described(
            switch_row(
                vec![Span::raw("  hide keys in chat")],
                self.view.hide_keys,
                width,
            ),
            "    keys and tokens in messages show as their first characters; v on a selected \
             message or a click shows them",
            width,
        );
        let Some(info) = &self.view.pages.secrets else {
            return vec![hide, note("  asking the keychain...")];
        };
        let mut lead = Vec::new();
        if !info.keychain {
            let why = match info.in_config {
                true => {
                    "this install keeps its keys in its config file. Provider keys stay there, \
                     and a token cannot be kept."
                }
                false => {
                    "no system keychain was found. Provider keys stay in the private config \
                     file, and a token cannot be kept."
                }
            };
            lead.extend(indented(why, dim(), "  ", width));
        }
        if let Some(problem) = &info.problem {
            lead.extend(indented(
                &format!("the keychain did not answer: {problem}"),
                fg(NEGATIVE),
                "  ",
                width,
            ));
        }
        let removing = self.view.pages.removing;
        let mut rows: Vec<Row> = self
            .view
            .secret_rows()
            .into_iter()
            .enumerate()
            .map(|(index, secret)| {
                let (mark, color, state) = match secret.set {
                    true => (ON, POSITIVE, "set"),
                    false => (OFF, TEXT_SOFT, "not set"),
                };
                let mut row = value_row(&secret.label, format!("{mark} {state}"), fg(color), width);
                row.lines
                    .extend(self.line_box(LineTarget::Secret(secret.name.clone()), width));
                let about = match (secret.editable, secret.set) {
                    _ if removing == Some(HIDE_KEYS_ROW + 1 + index) => "    x again clears it",
                    (true, true) => "    enter replaces it, x clears it",
                    (true, false) => "    enter sets it",
                    (false, _) => "    kept with its provider",
                };
                described(row, about, width)
            })
            .collect();
        if rows.is_empty() {
            rows.push(note("  nothing kept"));
        }
        // Only true with a keychain: without one the lead says where the keys are.
        if info.keychain {
            rows.push(note(
                "  values are hidden and kept out of the config file; provider keys go with \
                 their providers",
            ));
        }
        let first = rows.remove(0);
        rows.insert(0, headed(first, lead));
        rows.insert(HIDE_KEYS_ROW, hide);
        self.with_problem(rows, width)
    }

    /// What `@me` says and its files with their send marks, then the snippets.
    pub(super) fn about_rows(&self, width: usize) -> Vec<Row> {
        let pages = &self.view.pages;
        let removing = pages.removing;
        let mut rows = Vec::new();
        for (index, row) in self.view.about_rows().into_iter().enumerate() {
            match row {
                AboutRow::Me => {
                    let mut row = value_row("what @me says", "/me  open >".into(), dim(), width);
                    match &pages.profile {
                        None => row.lines.push(Line::from(Span::styled(
                            "    reading the profile...",
                            dim(),
                        ))),
                        Some(profile) if profile.files.is_empty() => row.lines.push(Line::from(
                            Span::styled("    no files; add them in the desktop app", dim()),
                        )),
                        Some(_) => {}
                    }
                    rows.push(headed(
                        row,
                        vec![
                            Line::from(Span::styled("  @me profile", bold(TEXT))),
                            Line::from(Span::styled(
                                "  write @me in a message to send this, with the files marked \
                                 to send",
                                dim(),
                            )),
                        ],
                    ));
                }
                AboutRow::File(at) => {
                    let Some(file) = pages.profile.as_ref().and_then(|p| p.files.get(at)) else {
                        continue;
                    };
                    let name = file.path.file_name().map_or_else(
                        || file.path.display().to_string(),
                        |name| name.to_string_lossy().into_owned(),
                    );
                    let mut row = switch_row(
                        vec![
                            Span::raw(format!("    {name}")),
                            Span::styled("  send", dim()),
                        ],
                        file.send,
                        width,
                    );
                    row.lines.push(Line::from(Span::styled(
                        wrap::clip(&format!("      {}", file.path.display()), width),
                        dim(),
                    )));
                    rows.push(row);
                }
                AboutRow::Snippet(at) => {
                    let Some(snippet) = pages.snippets.as_ref().and_then(|s| s.get(at)) else {
                        continue;
                    };
                    let end = match removing == Some(index) {
                        true => "x again deletes it",
                        false => "open >",
                    };
                    let mut row =
                        value_row(&format!("@{}", snippet.name), end.into(), dim(), width);
                    let first = snippet.text.lines().next().unwrap_or("").trim();
                    row.lines.push(Line::from(Span::styled(
                        wrap::clip(&format!("    {first}"), width),
                        dim(),
                    )));
                    if at == 0 {
                        row = headed(
                            row,
                            heading(
                                "snippets",
                                "write @name in a message to bring a snippet in; /snippet name \
                                 writes one",
                                width,
                            ),
                        );
                    }
                    rows.push(row);
                }
            }
        }
        match &pages.snippets {
            None => rows.push(note("  reading the snippets...")),
            Some(snippets) if snippets.is_empty() => {
                rows.push(note("  no snippets: /snippet name writes one"))
            }
            Some(_) => {}
        }
        self.with_problem(rows, width)
    }

    /// The form that adds a repository, then the ones added.
    pub(super) fn source_rows(&self, width: usize) -> Vec<Row> {
        let pages = &self.view.pages;
        let shown = |text: &str, empty: &str| match text {
            "" => empty.to_owned(),
            text => wrap::clip(text, width.saturating_sub(16)),
        };
        let mut url = value_row(
            "address",
            shown(&pages.source_url, "https://github.com/owner/repository"),
            fg(TEXT),
            width,
        );
        url.lines
            .extend(self.line_box(LineTarget::SourceUrl, width));
        let url = headed(url, {
            let mut lines = vec![Line::from(Span::styled("  add a repository", bold(TEXT)))];
            lines.extend(indented(
                "a list of skills and plugins. With its key its items are marked \
                     Community: added by you, no key of duskcode vouches for them. Without a \
                     key the list is read unsigned and marked Unverified: only skills, packs \
                     and agents pinned to a GitHub commit are taken, never plugins. The \
                     repository sees your address each time the store is read.",
                dim(),
                "  ",
                width,
            ));
            lines
        });
        let mut key = value_row(
            "key",
            shown(&pages.source_key, "none: unverified"),
            fg(TEXT),
            width,
        );
        key.lines
            .extend(self.line_box(LineTarget::SourceKey, width));
        let key = described(key, "    its public key, base64", width);
        let mut check = value_row("check", "open >".into(), dim(), width);
        if let Some(probe) = &pages.probe {
            let until = probe.expires.get(..10).unwrap_or(&probe.expires);
            let said = match probe.unverified {
                true => format!(
                    "unsigned list of {} items, valid until {until}. Unverified: nobody vouches \
                     for them.{}",
                    probe.entries,
                    probe
                        .note
                        .as_ref()
                        .map(|note| format!(" {note}."))
                        .unwrap_or_default()
                ),
                false => format!(
                    "signed list of {} items, {} of them plugins, valid until {until}. Nobody \
                     checked them.",
                    probe.entries, probe.plugins
                ),
            };
            check
                .lines
                .extend(indented(&said, fg(WARNING), "    ", width));
        }
        let add = match pages.probe {
            Some(_) => value_row("add", "open >".into(), fg(ACCENT), width),
            None => value_row("add", "check first".into(), dim(), width),
        };
        let mut rows = vec![url, key, check, add];
        match &pages.sources {
            None => rows.push(note("  reading the repositories...")),
            Some(sources) if sources.is_empty() => rows.push(headed(
                note("  no repositories added"),
                vec![Line::default()],
            )),
            Some(sources) => {
                for (at, source) in sources.iter().enumerate() {
                    let (state, color) = match &source.error {
                        None => (format!("{} items", source.entries), POSITIVE),
                        Some(why) => (format!("refused: {why}"), NEGATIVE),
                    };
                    let end = match pages.removing == Some(SOURCE_FORM_ROWS + at) {
                        true => "x again removes it".to_owned(),
                        false => state,
                    };
                    let mut row = Row {
                        lines: vec![right(
                            vec![
                                Span::raw(format!("  {}", source.name)),
                                Span::styled(format!("  {}", tier_word(source.tier)), dim()),
                            ],
                            Span::styled(format!("{}  ", wrap::clip(&end, width / 2)), fg(color)),
                            width,
                        )],
                        switch: None,
                        lead: 0,
                    };
                    let key = match source.fingerprint.as_str() {
                        "" => "no key".to_owned(),
                        fingerprint => format!("key {fingerprint}"),
                    };
                    let about = match &source.note {
                        Some(note) => format!("{}  \u{b7}  {key}  \u{b7}  {note}", source.url),
                        None => format!("{}  \u{b7}  {key}", source.url),
                    };
                    row.lines.push(Line::from(Span::styled(
                        wrap::clip(&format!("    {about}"), width),
                        dim(),
                    )));
                    if at == 0 {
                        row = headed(row, heading("added", "", width));
                    }
                    rows.push(row);
                }
            }
        }
        self.with_problem(rows, width)
    }

    /// The first row of the system page: empty the log files.
    pub(super) fn clear_logs_row(&self, width: usize) -> Row {
        described(
            value_row("clear logs", "enter".into(), dim(), width),
            "    empties the log files; chats and pictures stay",
            width,
        )
    }

    /// What cannot be undone, apart from the rest of the advanced page.
    pub(super) fn danger_rows(&self, width: usize) -> Vec<Row> {
        let mut remove = Row {
            lines: vec![right(
                vec![Span::styled("  remove all providers", fg(NEGATIVE))],
                Span::styled("enter  ", dim()),
                width,
            )],
            switch: None,
            lead: 0,
        };
        let typing = self
            .view
            .line
            .as_ref()
            .is_some_and(|line| line.target == LineTarget::RemoveProviders);
        if typing {
            remove.lines.extend(indented(
                &format!(
                    "every provider and its API key are forgotten and the chosen model is \
                     cleared. Chats stay, but cannot go on until a provider is connected \
                     again. Type {REMOVE_WORD} to go on:"
                ),
                fg(WARNING),
                "    ",
                width,
            ));
        }
        remove
            .lines
            .extend(self.line_box(LineTarget::RemoveProviders, width));
        let remove = headed(
            described(
                remove,
                "    forgets every provider and its key; chats stay",
                width,
            ),
            vec![
                Line::default(),
                Line::from(Span::styled("  danger zone", bold(NEGATIVE))),
            ],
        );
        let uninstall = Row {
            lines: indented(
                "to remove duskcode from this computer (the programs, settings, API keys and \
                 chats), quit and run duskcode remove in a shell",
                dim(),
                "  ",
                width,
            ),
            switch: None,
            lead: 0,
        };
        vec![remove, uninstall]
    }

    /// The open picker over the list: its title and what is typed, then the options.
    pub(super) fn picker(&mut self, frame: &mut Frame, area: Rect) {
        let Some(picker) = &self.view.picker else {
            return;
        };
        let width = area.width as usize;
        let mut lines = vec![
            Line::from(Span::styled(format!("  {}", picker.title()), bold(DUSK))),
            Line::from(vec![
                Span::styled("  narrow: ", dim()),
                Span::styled(format!("{}_", picker.filter), fg(ACCENT)),
            ]),
            Line::default(),
        ];
        let shown = picker.shown();
        if picker.loading {
            lines.push(Line::from(Span::styled("  loading the models...", dim())));
        } else if shown.is_empty() {
            let empty = match picker.target {
                PickFor::Model | PickFor::Tier(_) if picker.options.is_empty() => {
                    "  connect a provider to pick its models (/connect)"
                }
                _ => "  nothing matches",
            };
            lines.push(Line::from(Span::styled(empty, dim())));
        }
        let room = (area.height as usize).saturating_sub(lines.len()).max(1);
        let top = picker.selected.saturating_sub(room.saturating_sub(1));
        let mut hits = Vec::new();
        for (index, option) in shown.iter().enumerate().skip(top).take(room) {
            let mark = match option.current {
                true => Span::styled(format!("  {ON} "), fg(ACCENT)),
                false => Span::styled(format!("  {OFF} "), dim()),
            };
            let mut spans = vec![
                mark,
                Span::styled(wrap::clip(&option.label, width.saturating_sub(6)), fg(TEXT)),
            ];
            if !option.note.is_empty() {
                let used = option.label.len() + 6;
                spans.push(Span::styled(
                    wrap::clip(&format!("  {}", option.note), width.saturating_sub(used)),
                    dim(),
                ));
            }
            let line = Line::from(spans);
            hits.push(SettingsHit {
                row: area.y + lines.len() as u16,
                left: area.x,
                right: area.right(),
                target: HitTarget::Pick(index),
            });
            lines.push(match index == picker.selected {
                true => line.style(Style::new().bg(RAISED)),
                false => line,
            });
        }
        self.view.hits.extend(hits);
        frame.render_widget(Paragraph::new(lines), area);
    }

    /// The hints while a later page's picker, box or removal is open, before the rest.
    pub(super) fn page_hints(&self) -> Option<String> {
        let view = &self.view;
        if view.search.is_some() {
            return None;
        }
        if view.picker.is_some() {
            return Some(" type to narrow  up/down choose  enter pick  esc close ".into());
        }
        if let Some(line) = &view.line {
            return Some(match &line.target {
                LineTarget::Secret(_) => {
                    " type or paste it; it is never shown  enter keep  esc cancel ".into()
                }
                LineTarget::RemoveProviders => {
                    format!(" type {REMOVE_WORD}  enter remove every provider  esc cancel ")
                }
                _ => " type  Ctrl+A select all  enter save  esc cancel ".into(),
            });
        }
        if let Some(name) = view.removing_name() {
            return Some(format!(" x again: remove {name}  any other key: keep "));
        }
        let editing_prompt = view
            .editor
            .as_ref()
            .is_some_and(|editor| editor.target == crate::app::settings::EditTarget::ArbiterPrompt);
        if editing_prompt {
            return Some(" Ctrl+S save  Ctrl+R revert  Ctrl+D default  Esc close ".into());
        }
        if view.category == Some(SettingCategory::Advanced) && view.selected == REMOVE_PROVIDERS_ROW
        {
            return Some(" enter, then type the word  esc back ".into());
        }
        None
    }
}
