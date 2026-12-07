//! /model: the models of every provider.

use dusk_protocol::{
    client::MissingPlugin,
    model::{CallHealth, PlanWindow, ProviderHealth, ProviderStatus, RateLimits, reset_words},
};
use ratatui::{
    style::Style,
    text::{Line, Span},
};

use super::super::frame::selectable;
use crate::app::{
    ModelList, compact_number,
    providers::{Check, Reconnect},
};
use crate::ui::windows::{
    theme::{
        ACCENT, ELLIPSIS, HAIRLINE, NEGATIVE, OFF, ON, POSITIVE, RAISED, SUN_GLYPH, TEXT,
        TEXT_MUTED, WARNING, bold, dim, fg, thought,
    },
    wrap,
};

/// The keys the footer names, for what the list shows now.
pub fn model_hints(list: &ModelList) -> &'static str {
    match &list.view.models_of {
        _ if list.view.reconnect.is_some() => {
            "type or paste a new key  enter reconnect  esc cancel"
        }
        Some(open) if open.filter.is_some() => "type to filter  enter show/hide  esc clear",
        Some(_) => "enter/space show/hide  a show all  h hide all  / filter  esc back",
        None if list.filter.is_some() => "type to filter  enter choose  esc clear",
        // The keys of the row under the cursor; the footer has room for one set.
        None if list.on_provider_row() => {
            "enter models  x check  n new key  t on/off  d remove  / filter  esc"
        }
        None => "enter choose  / filter  c connect  r check all  d remove  esc close",
    }
}

/// How a provider's calls went since the core started; nothing when it has not been asked.
fn calls(health: Option<&ProviderHealth>) -> Span<'static> {
    let Some(entry) = health else {
        return Span::raw("");
    };
    let text = format!("  {}", entry.calls.text(dusk_protocol::system::now_ms()));
    match entry.calls {
        CallHealth::Answering { .. } => Span::styled(text, dim()),
        CallHealth::Failing { .. } => Span::styled(text, fg(NEGATIVE)),
    }
}

/// Providers with a light for whether they answered, each followed by its models. The
/// lines, the line of the selected row, and the line of each row for the mouse.
pub fn models(
    list: &ModelList,
    health: &[ProviderHealth],
    missing: &[MissingPlugin],
    width: usize,
) -> (Vec<Line<'static>>, usize, Vec<usize>) {
    let Some(all) = &list.providers else {
        let checking = format!(" checking the providers {ELLIPSIS}");
        return (
            vec![Line::from(Span::styled(checking, thought()))],
            0,
            Vec::new(),
        );
    };
    if list.view.models_of.is_some() {
        return switches(list, width);
    }
    let mut rows = Vec::new();
    let mut lines = Vec::new();
    // Saved providers waiting for a plugin; /connect's w opens it in the Workshop.
    for entry in missing {
        let notice = format!(
            "! {} ({}); c, then w opens the Workshop",
            entry.notice,
            entry.providers.join(", ")
        );
        lines.extend(under(notice, fg(WARNING), width));
    }
    if let Some(filter) = &list.filter {
        lines.push(Line::from(vec![
            Span::styled(" / ", fg(ACCENT)),
            Span::styled(format!("{filter}\u{258F}"), bold(TEXT)),
        ]));
    }
    let mut selected_line = 0;
    let mut index = 0;
    let shown = list.shown();
    for (provider, models) in &shown {
        if !lines.is_empty() {
            lines.push(Line::default());
        }
        let (light, mut about) = match &provider.models {
            _ if !provider.enabled => ((OFF, TEXT_MUTED), "off".to_owned()),
            Ok(models) if models.len() == 1 => ((ON, POSITIVE), "1 model".to_owned()),
            Ok(models) => ((ON, POSITIVE), format!("{} models", models.len())),
            Err(_) => ((ON, NEGATIVE), "unavailable".to_owned()),
        };
        match &provider.balance {
            Some(Ok(balance)) => about.push_str(&format!(" \u{00B7} {}", balance.text())),
            Some(Err(_)) => about.push_str(" \u{00B7} balance unknown"),
            None => {}
        }
        if index == list.selected {
            selected_line = lines.len();
        }
        let removing = list.removing.as_deref() == Some(provider.name.as_str());
        rows.push(lines.len());
        lines.push(selectable(
            vec![
                Span::styled(format!(" {} ", light.0), fg(light.1)),
                Span::styled(
                    provider.name.clone(),
                    if provider.enabled { bold(TEXT) } else { dim() },
                ),
                calls(health.iter().find(|entry| entry.name == provider.name)),
            ],
            if removing {
                Span::styled("press d again to remove it".to_owned(), fg(NEGATIVE))
            } else {
                Span::styled(about, dim())
            },
            index == list.selected,
        ));
        index += 1;
        lines.extend(checked(list.view.check(&provider.name), provider, width));
        // Why a provider failed, in full under its name.
        if let Err(error) = &provider.models {
            lines.extend(
                wrap::words(vec![Span::styled(error.clone(), fg(NEGATIVE))], width, 0)
                    .into_iter()
                    .map(|spans| Line::from([vec![Span::raw("    ")], spans].concat())),
            );
        }
        if let Some(limits) = provider.limits.as_ref().filter(|_| provider.enabled) {
            // The limits per minute as words; the usage windows as bars, one a line.
            let per_minute = RateLimits {
                plan: Vec::new(),
                ..limits.clone()
            };
            if per_minute.requests.is_some() || per_minute.tokens.is_some() {
                let text = format!("Limits: {}", per_minute.text());
                lines.extend(
                    wrap::words(vec![Span::styled(text, dim())], width, 0)
                        .into_iter()
                        .map(|spans| Line::from([vec![Span::raw("    ")], spans].concat())),
                );
            }
            lines.extend(limits.plan.iter().map(window_line));
        }
        if let Some(entry) = list
            .view
            .reconnect
            .as_ref()
            .filter(|entry| entry.provider == provider.name)
        {
            lines.extend(key_box(entry, width));
            // Scrolling follows the box and its error, which sit below the selected row.
            selected_line = lines.len() - 1;
        }
        for model in models {
            let name = format!("{}/{}", provider.name, model.id);
            let mark = if list.current.as_deref() == Some(name.as_str()) {
                Span::styled(format!("    {SUN_GLYPH} "), fg(ACCENT))
            } else {
                Span::raw("      ")
            };
            let window = model
                .context_window
                .map(|window| format!("{} tokens", compact_number(window)))
                .unwrap_or_default();
            if index == list.selected {
                selected_line = lines.len();
            }
            rows.push(lines.len());
            lines.push(selectable(
                vec![mark, Span::raw(model.id.clone())],
                Span::styled(window, dim()),
                index == list.selected,
            ));
            index += 1;
        }
    }
    if list.filter.is_some() && shown.is_empty() && !all.is_empty() {
        lines.push(Line::from(Span::styled(" no models match", thought())));
    }
    if all.is_empty() {
        lines.push(Line::from(Span::styled(
            " no providers yet; c connects one",
            thought(),
        )));
    }
    (lines, selected_line, rows)
}

/// Lines indented under a provider's row, wrapped to the width.
fn under(text: String, style: Style, width: usize) -> Vec<Line<'static>> {
    wrap::words(vec![Span::styled(text, style)], width.saturating_sub(4), 0)
        .into_iter()
        .map(|spans| Line::from([vec![Span::raw("    ")], spans].concat()))
        .collect()
}

/// What the last check of a provider found, under its row. When the check failed and the
/// provider's own lines say why in full, only the kind of failure is said here.
fn checked(check: Option<&Check>, provider: &ProviderStatus, width: usize) -> Vec<Line<'static>> {
    let text = match check {
        None => return Vec::new(),
        Some(Check::Running) => return under(format!("checking {ELLIPSIS}"), thought(), width),
        Some(Check::Done(Ok(found))) => {
            return under(format!("Checked: {found}"), fg(POSITIVE), width);
        }
        Some(Check::Done(Err(_))) if provider.models.is_err() => {
            dusk_protocol::client::connect::failure_headline(provider.failure)
                .unwrap_or("It did not answer.")
                .to_owned()
        }
        Some(Check::Done(Err(error))) => error.clone(),
    };
    under(format!("Checked: {text}"), fg(NEGATIVE), width)
}

/// The box for a new key, as stars, with why the last try failed.
fn key_box(entry: &Reconnect, width: usize) -> Vec<Line<'static>> {
    let mut lines = under(
        "New API key; left empty, the saved key is used again. Its chats stay.".to_owned(),
        dim(),
        width,
    );
    let at = entry.input.text[..entry.input.cursor].chars().count();
    let total = entry.input.text.chars().count();
    let mut value = "*".repeat(at);
    value.push('\u{258F}');
    value.push_str(&"*".repeat(total - at));
    let room = width.saturating_sub(6).max(1);
    let shown: String = value
        .chars()
        .skip(value.chars().count().saturating_sub(room))
        .collect();
    lines.push(Line::from(vec![
        Span::raw("    "),
        Span::styled(format!(" {shown} "), fg(ACCENT).bg(RAISED)),
    ]));
    if let Some(error) = &entry.error {
        lines.extend(under(error.clone(), fg(NEGATIVE), width));
    }
    lines
}

/// One provider's models, each with a switch for whether the model list offers it.
fn switches(list: &ModelList, width: usize) -> (Vec<Line<'static>>, usize, Vec<usize>) {
    let Some(open) = &list.view.models_of else {
        return (Vec::new(), 0, Vec::new());
    };
    let status = list.status(&open.provider);
    let total = status
        .and_then(|status| status.models.as_ref().ok())
        .map_or(0, Vec::len);
    let shown = status
        .and_then(|status| status.models.as_ref().ok())
        .map_or(0, |models| {
            models
                .iter()
                .filter(|model| status.is_some_and(|status| !status.is_hidden(&model.id)))
                .count()
        });
    let mut lines = vec![Line::from(vec![
        Span::styled(format!(" {}", open.provider), bold(TEXT)),
        Span::styled(format!("  {shown} of {total} in the model list"), dim()),
    ])];
    lines.extend(
        wrap::words(
            vec![Span::styled(
                "A hidden model stays usable by name; the one in use stays listed.".to_owned(),
                dim(),
            )],
            width,
            1,
        )
        .into_iter()
        .map(Line::from),
    );
    if let Some(filter) = &open.filter {
        lines.push(Line::from(vec![
            Span::styled(" / ", fg(ACCENT)),
            Span::styled(format!("{filter}\u{258F}"), bold(TEXT)),
        ]));
    }
    lines.push(Line::default());
    let models = list.switches();
    let (mut rows, mut selected_line) = (Vec::new(), lines.len());
    for (index, model) in models.iter().enumerate() {
        let on = status.is_some_and(|status| !status.is_hidden(&model.id));
        let switch = match on {
            true => Span::styled(format!(" {ON} shown "), fg(POSITIVE)),
            false => Span::styled(format!(" {OFF} hidden"), dim()),
        };
        if index == open.selected {
            selected_line = lines.len();
        }
        rows.push(lines.len());
        lines.push(selectable(
            vec![
                switch,
                Span::raw("  "),
                Span::styled(model.id.clone(), if on { fg(TEXT) } else { dim() }),
            ],
            Span::raw(""),
            index == open.selected,
        ));
    }
    if models.is_empty() {
        lines.push(Line::from(Span::styled(" no models match", thought())));
    }
    (lines, selected_line, rows)
}

/// Cells of a usage window's bar.
const WINDOW_BAR: usize = 10;

/// "    5h   ━━━━━━──── 62% · resets in 2h 10m": the bar amber from the warning share on,
/// red once used up.
fn window_line(window: &PlanWindow) -> Line<'static> {
    let percent = window.used_percent.min(100);
    let color = match percent {
        100.. => NEGATIVE,
        _ if window.is_warning() => WARNING,
        _ => ACCENT,
    };
    let filled = (window.fraction() * WINDOW_BAR as f32).round() as usize;
    let mut spans = vec![
        Span::raw("    "),
        Span::styled(format!("{:<6}", window.short()), dim()),
        Span::styled(crate::ui::sidebar::GAUGE.repeat(filled), fg(color)),
        Span::styled(
            crate::ui::sidebar::GAUGE.repeat(WINDOW_BAR.saturating_sub(filled)),
            fg(HAIRLINE),
        ),
        Span::styled(
            format!(" {percent}%"),
            if window.is_warning() {
                fg(color)
            } else {
                fg(TEXT)
            },
        ),
    ];
    if let Some(seconds) = window.resets_in {
        spans.push(Span::styled(
            format!(" \u{00B7} resets in {}", reset_words(seconds)),
            dim(),
        ));
    }
    if let Some(amount) = window.amount_text() {
        spans.push(Span::styled(format!(" \u{00B7} {amount}"), dim()));
    }
    Line::from(spans)
}
