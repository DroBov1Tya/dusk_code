//! The small windows of the chats work: a skill change's diff, the shell block to run,
//! what an update brought, and the welcome's pages. Text from skills and the changelog
//! is shown plain.

use ratatui::{
    Frame,
    layout::Rect,
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Clear, Paragraph},
};

use dusk_protocol::{
    catalog::{DiffKind, SkillDiff},
    config::{ApprovalPolicy, NO_SANDBOX},
};

use crate::app::{
    App, Panel,
    sheet::{Page, Sheet, Welcome},
    skill_line,
};
use crate::ui::windows::{
    theme::{
        ACCENT, DOT, DUSK, HAIRLINE, NEGATIVE, OFF, ON, POSITIVE, RAISED, TEXT, TEXT_MUTED,
        TEXT_SOFT, WARNING, bold, dim, fg,
    },
    wrap,
};

/// An entry of the changelog may start with where it applies, as in "GUI: the sky".
const AREA_CHARS: usize = 28;

pub fn draw(frame: &mut Frame, screen: Rect, app: &mut App) {
    let Some(Panel::Sheet(sheet)) = &mut app.panel else {
        return;
    };
    let width = screen.width.saturating_sub(4).min(92);
    let text_width = width.saturating_sub(4) as usize;
    match sheet.as_mut() {
        Sheet::SkillDiff {
            change,
            diff,
            error,
            row,
        } => {
            let mut lines = vec![
                Line::from(Span::styled(format!(" {}", skill_line(change)), bold(TEXT))),
                Line::default(),
            ];
            match (diff, error) {
                (Some(diff), _) => lines.extend(diff_lines(diff, text_width)),
                (None, Some(error)) => lines.push(Line::from(Span::styled(
                    format!(" No diff: {}", plain(error, false)),
                    fg(NEGATIVE),
                ))),
                (None, None) => lines.push(Line::from(Span::styled(" No diff to show", dim()))),
            }
            let hints = if change.can_undo && !change.undone {
                "up/down scroll  u undo, the skill as it was before  any other key closes"
            } else {
                "up/down scroll  any other key closes"
            };
            *row = framed(frame, screen, width, "skill change", hints, lines, *row).1;
        }
        Sheet::WhatsNew { from, row } => {
            let lines = whats_new(from.as_deref(), text_width);
            let hints = "up/down scroll  any other key closes";
            *row = framed(frame, screen, width, "what's new", hints, lines, *row).1;
        }
        Sheet::RunPick {
            blocks,
            selected,
            hits,
        } => {
            let mut lines = vec![
                Line::from(Span::styled(
                    " This answer has several shell blocks. Which one runs?",
                    fg(TEXT_SOFT),
                )),
                Line::default(),
            ];
            let mut rows = Vec::new();
            for (index, block) in blocks.iter().enumerate() {
                let style = if index == *selected {
                    Style::new().bg(RAISED).add_modifier(Modifier::BOLD)
                } else {
                    Style::new()
                };
                for command in block.lines() {
                    rows.push((lines.len(), index));
                    let text = wrap::clip(&format!(" $ {command}"), text_width);
                    lines.push(Line::from(Span::styled(text, fg(TEXT))).style(style));
                }
                lines.push(Line::default());
            }
            let keep = rows
                .iter()
                .find(|(_, index)| index == selected)
                .map_or(0, |(line, _)| *line);
            let hints = "up/down choose  enter run in the chat's folder  esc cancel";
            let (inner, skip) = framed(frame, screen, width, "run", hints, lines, keep);
            *hits = placed(&rows, inner, skip);
        }
        Sheet::Welcome(welcome) => {
            let (lines, rows) = welcome_lines(welcome, text_width);
            let keep = rows
                .iter()
                .find(|(_, index)| *index == welcome.selected)
                .map_or(0, |(line, _)| *line);
            let hints = match welcome.page {
                Page::Model if welcome.model.is_none() => {
                    "enter connect  n skip for now  esc skip setup"
                }
                Page::Model => "enter next  esc skip setup",
                Page::Access => "up/down choose  enter pick  n next  b back  esc skip setup",
                Page::Ready => "enter start  b back",
            };
            let skip_to = if welcome.page == Page::Access {
                keep
            } else {
                0
            };
            let (inner, skip) = framed(frame, screen, width, "welcome", hints, lines, skip_to);
            welcome.hits = placed(&rows, inner, skip);
        }
    }
}

/// A window centred on the screen around `lines`, scrolled so line `keep` shows; the
/// inside of the window and the first line shown.
fn framed(
    frame: &mut Frame,
    screen: Rect,
    width: u16,
    title: &str,
    hints: &str,
    lines: Vec<Line<'static>>,
    keep: usize,
) -> (Rect, usize) {
    let height = (lines.len() as u16 + 2)
        .min(screen.height.saturating_sub(4))
        .max(3);
    let area = Rect {
        x: screen.x + (screen.width.saturating_sub(width)) / 2,
        y: screen.y + (screen.height.saturating_sub(height)) / 3,
        width,
        height,
    };
    let inner = height.saturating_sub(2) as usize;
    let skip = keep.min(lines.len().saturating_sub(inner));
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(fg(HAIRLINE))
        .title(Line::from(Span::styled(format!(" {title} "), bold(DUSK))))
        .title_bottom(Line::from(Span::styled(format!(" {hints} "), dim())).right_aligned());
    let inside = block.inner(area);
    frame.render_widget(Clear, area);
    frame.render_widget(
        Paragraph::new(lines).block(block).scroll((skip as u16, 0)),
        area,
    );
    (inside, skip)
}

/// The screen row of each line that stands for a choice, as drawn.
fn placed(rows: &[(usize, usize)], inner: Rect, skip: usize) -> Vec<(u16, usize)> {
    rows.iter()
        .filter(|(line, _)| *line >= skip && *line - skip < inner.height as usize)
        .map(|(line, index)| (inner.y + (line - skip) as u16, *index))
        .collect()
}

/// One accent: what was added carries it, what was removed fades and is struck.
fn diff_lines(diff: &SkillDiff, width: usize) -> Vec<Line<'static>> {
    let mut lines: Vec<Line<'static>> = diff
        .lines
        .iter()
        .map(|line| {
            let text = wrap::clip(&plain(&line.text, true).replace('\t', "    "), width);
            match line.kind {
                DiffKind::Added => Line::from(vec![
                    Span::styled(" + ", bold(ACCENT)),
                    Span::styled(text, fg(TEXT)),
                ]),
                DiffKind::Removed => Line::from(vec![
                    Span::styled(" \u{2212} ", dim()),
                    Span::styled(text, dim().add_modifier(Modifier::CROSSED_OUT)),
                ]),
                DiffKind::Same => Line::from(vec![Span::raw("   "), Span::styled(text, dim())]),
            }
        })
        .collect();
    if diff.cut {
        lines.push(Line::from(Span::styled(" More lines follow", dim())));
    }
    lines
}

/// The notes of this build since `from`, as the desktop's What's new: the version, how
/// many entries of each kind, then each kind's entries.
pub fn whats_new(from: Option<&str>, width: usize) -> Vec<Line<'static>> {
    let notes = dusk_core::app::notes_since(from);
    let updated = match from {
        Some(from) => format!("Updated from {from}"),
        None => "Updated".to_owned(),
    };
    let count = |number: usize, name: &str, color| {
        let style = if number == 0 { dim() } else { bold(color) };
        Span::styled(format!("{number} {name}"), style)
    };
    let mut lines = vec![
        Line::from(Span::styled(
            format!(" duskcode {}", dusk_core::app::VERSION),
            bold(TEXT),
        )),
        Line::from(Span::styled(format!(" {updated}"), dim())),
        Line::from(vec![
            Span::raw(" "),
            count(notes.added.len(), "new", ACCENT),
            Span::styled(format!(" {DOT} "), dim()),
            count(notes.changed.len(), "changed", WARNING),
            Span::styled(format!(" {DOT} "), dim()),
            count(notes.fixed.len(), "fixed", POSITIVE),
        ]),
    ];
    let groups = [
        ("New", &notes.added, ACCENT),
        ("Changed", &notes.changed, WARNING),
        ("Fixed", &notes.fixed, POSITIVE),
    ];
    for (name, entries, color) in groups {
        if entries.is_empty() {
            continue;
        }
        lines.push(Line::default());
        lines.push(Line::from(Span::styled(format!(" {name}"), bold(DUSK))));
        for entry in entries {
            let (area, text) = split(entry);
            let mut spans = Vec::new();
            if let Some(area) = area {
                spans.push(Span::styled(format!("{area}: "), fg(TEXT_MUTED)));
            }
            spans.push(Span::raw(text));
            for (row, spans) in wrap::words(spans, width.saturating_sub(3), 0)
                .into_iter()
                .enumerate()
            {
                let lead = if row == 0 { " \u{2022} " } else { "   " };
                lines.push(Line::from(
                    [vec![Span::styled(lead, fg(color))], spans].concat(),
                ));
            }
        }
    }
    if notes.is_empty() {
        lines.push(Line::default());
        lines.push(Line::from(Span::styled(
            " This build has no release notes yet.",
            dim(),
        )));
    }
    lines
}

/// Where an entry applies, when it says so, and the entry without the code marks.
fn split(entry: &str) -> (Option<String>, String) {
    let plain = entry.replace('`', "");
    match plain.split_once(": ") {
        Some((area, text)) if area.len() <= AREA_CHARS && !area.contains('.') => {
            let mut chars = text.chars();
            let text = match chars.next() {
                Some(first) => first.to_uppercase().chain(chars).collect(),
                None => String::new(),
            };
            (Some(area.to_owned()), text)
        }
        _ => (None, plain),
    }
}

/// The welcome's page, and the line each approval mode starts on.
pub fn welcome_lines(welcome: &Welcome, width: usize) -> (Vec<Line<'static>>, Vec<(usize, usize)>) {
    let dots: Vec<Span> = Page::ALL
        .iter()
        .map(|page| match *page == welcome.page {
            true => Span::styled(format!("{ON} "), fg(ACCENT)),
            false => Span::styled(format!("{OFF} "), dim()),
        })
        .collect();
    let mut lines = vec![
        Line::from([vec![Span::raw(" ")], dots].concat()),
        Line::default(),
    ];
    let mut rows = Vec::new();
    let text = |lines: &mut Vec<Line<'static>>, words: &str, style: Style| {
        for spans in wrap::words(vec![Span::styled(words.to_owned(), style)], width, 0) {
            lines.push(Line::from([vec![Span::raw(" ")], spans].concat()));
        }
    };
    match welcome.page {
        Page::Model => {
            text(&mut lines, "duskcode", bold(TEXT));
            text(
                &mut lines,
                "An agent that works in your projects, on the model you choose.",
                fg(TEXT_SOFT),
            );
            lines.push(Line::default());
            text(&mut lines, "Connect a model", bold(TEXT));
            match &welcome.model {
                Some(model) => text(
                    &mut lines,
                    &format!("Your chats will use {model}."),
                    fg(POSITIVE),
                ),
                None => text(
                    &mut lines,
                    "Enter opens the connect form: sign in with ChatGPT, give an API key, \
                     or name a server on this machine such as Ollama.",
                    dim(),
                ),
            }
        }
        Page::Access => {
            text(
                &mut lines,
                "How much may the agent do on its own?",
                bold(TEXT),
            );
            text(&mut lines, "This is the default for new chats.", dim());
            for (index, policy) in ApprovalPolicy::ALL.into_iter().enumerate() {
                lines.push(Line::default());
                rows.push((lines.len(), index));
                let usable = welcome.usable(policy);
                let chosen = welcome.chosen == policy;
                let mark = if chosen { ON } else { OFF };
                let row_style = if index == welcome.selected {
                    Style::new().bg(RAISED)
                } else {
                    Style::new()
                };
                let mut title = vec![
                    Span::styled(
                        format!(" {mark} "),
                        fg(if chosen { ACCENT } else { TEXT_MUTED }),
                    ),
                    Span::styled(policy.title(), if usable { bold(TEXT) } else { dim() }),
                ];
                if policy == ApprovalPolicy::FullAccess {
                    title.push(Span::styled(
                        "  Recommended if you don't want to be asked",
                        fg(ACCENT),
                    ));
                }
                lines.push(Line::from(title).style(row_style));
                let about = if usable { policy.about() } else { NO_SANDBOX };
                for spans in wrap::words(
                    vec![Span::styled(about.to_owned(), dim())],
                    width.saturating_sub(3),
                    0,
                ) {
                    lines.push(Line::from([vec![Span::raw("    ")], spans].concat()));
                }
            }
            lines.push(Line::default());
            text(
                &mut lines,
                "Change it any time in the settings (Ctrl+O), under Safety, or for one chat \
                 with /access.",
                dim(),
            );
        }
        Page::Ready => {
            text(&mut lines, "You are ready", bold(TEXT));
            let model = match &welcome.model {
                Some(model) => format!("Your chats will use {model}."),
                None => "Connect a model any time with /connect.".to_owned(),
            };
            text(&mut lines, &model, fg(TEXT_SOFT));
            text(
                &mut lines,
                &format!("New chats start in {} mode.", welcome.chosen.title()),
                fg(TEXT_SOFT),
            );
            text(
                &mut lines,
                "Tools can be switched on or off later in the settings (Ctrl+O).",
                dim(),
            );
        }
    }
    (lines, rows)
}

/// Text from a skill file or an agent: no control or bidi characters, which could move or
/// hide what the row says. `tabs`: a tab stays, for indentation.
fn plain(text: &str, tabs: bool) -> String {
    text.chars()
        .filter(|c| {
            (!c.is_control() || (tabs && *c == '\t'))
                && !matches!(*c as u32, 0x200B..=0x200F | 0x202A..=0x202E | 0x2066..=0x2069)
        })
        .collect()
}
