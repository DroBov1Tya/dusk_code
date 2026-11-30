//! The look: dusk, after the sun has set. The chrome is ink and three greys of text,
//! with two accents from the evening sky: amber, the last light at the horizon, where
//! something needs the eye (work going on, the choice under the cursor), and a dark
//! violet above it for names and headings. Green and red only
//! say done and failed. Colour beyond that is kept for the moments that are content:
//! the agents' figures, code, the context gauge and the idle screen. Main text keeps
//! the terminal's own colour, so light and dark terminals both read well.
//!
//! Another theme of the catalogue is put on at the end of each frame: every cell drawn in
//! one of the colours below takes that theme's colour of the same role, and the terminal's
//! own background and text take the theme's. The views keep naming the roles here.

use std::sync::OnceLock;

use dusk_protocol::{
    theme::{self as themes, Theme},
    thread::Tone,
};
use ratatui::{
    buffer::Buffer,
    style::{Color, Modifier, Style},
};

/// The rail and status bar, the deepest surface.
pub const DEEP: Color = Color::Rgb(17, 20, 27);
/// Behind the message box and windows.
pub const SURFACE: Color = Color::Rgb(22, 26, 35);
/// A step up: the browsed entry, a message card, buttons, queued messages.
pub const RAISED: Color = Color::Rgb(30, 35, 46);
/// Borders and separators, quiet hairlines.
pub const HAIRLINE: Color = Color::Rgb(46, 52, 66);
/// Text marked with the mouse.
pub const SELECTED: Color = Color::Rgb(48, 58, 80);

/// The three roles of text: what is read, what explains it, and what is said in passing.
pub const TEXT: Color = Color::Rgb(230, 232, 238);
pub const TEXT_SOFT: Color = Color::Rgb(163, 169, 184);
pub const TEXT_MUTED: Color = Color::Rgb(122, 130, 150);

/// The accent: the last light at the horizon, for what needs the eye now.
pub const ACCENT: Color = Color::Rgb(232, 168, 90);
/// The sky above it: names and headings, the modes that are not MAIN.
pub const DUSK: Color = Color::Rgb(128, 108, 204);
/// Done and failed, toned to sit with the ink.
pub const POSITIVE: Color = Color::Rgb(76, 195, 138);
pub const NEGATIVE: Color = Color::Rgb(229, 72, 77);
/// The Workshop's Verified tier, a sky blue beside the amber of Official.
pub const INFO: Color = Color::Rgb(110, 168, 236);
/// A label that warns: the Dark palette's yellow, lighter than the accent's amber.
pub const WARNING: Color = Color::Rgb(224, 176, 80);
/// The lines of a fenced block.
pub const CODE: Color = Color::Rgb(206, 196, 240);

// Glyphs, written as escapes to keep the sources ASCII.
pub const SUN_GLYPH: &str = "\u{25D2}";
pub const FOLDED: &str = "\u{25B8}";
pub const UNFOLDED: &str = "\u{25BE}";
pub const USER_BAR: &str = "\u{258E}";
pub const GUTTER: &str = "\u{2502}";
pub const CODE_BAR: &str = "\u{258F}";
pub const TOOL: &str = "\u{25C6}";
pub const DONE: &str = "\u{2713}";
pub const FAILED: &str = "\u{2717}";
pub const DOT: &str = "\u{00B7}";
pub const BULLET: &str = "\u{2022}";
pub const ELLIPSIS: &str = "\u{2026}";
pub const ON: &str = "\u{25CF}";
pub const OFF: &str = "\u{25CB}";
pub const SPINNER: [&str; 6] = [
    "\u{25C7}\u{00B7}  ",
    "\u{25C7}\u{00B7}\u{00B7} ",
    "\u{25C7}\u{00B7}\u{00B7}\u{00B7}",
    "\u{25C6}\u{00B7}\u{00B7}\u{00B7}",
    "\u{25C6}\u{00B7}\u{00B7} ",
    "\u{25C6}\u{00B7}  ",
];

/// The mark of a step, by the kind of work its tool does: a prompt for a command, lines
/// for reading, plus and minus for an edit. An unknown tool keeps the diamond.
pub fn step_glyph(tool: &str) -> &'static str {
    match tool {
        "run_command" | "jobs" => "\u{276F}",
        "read_file" | "read_history" => "\u{2261}",
        "search_files" => "\u{2299}",
        "plan_edit" => "\u{00B1}",
        "screenshot" | "screen" | "click" | "type_text" | "press_keys" | "scroll"
        | "window_session" => "\u{25A3}",
        "ask_agent" | "agent_state" | "message_parent" => "\u{25C8}",
        "ask_user" => "?",
        "display_image" | "display_audio" => "\u{25A8}",
        "load_skill" => "\u{2726}",
        "remember" => "\u{2756}",
        "tasks" | "goal" => "\u{2263}",
        "name_session" => "\u{00B6}",
        _ => TOOL,
    }
}

pub fn fg(color: Color) -> Style {
    Style::new().fg(color)
}

pub fn dim() -> Style {
    fg(TEXT_MUTED)
}

pub fn thought() -> Style {
    fg(TEXT_MUTED).add_modifier(Modifier::ITALIC)
}

pub fn bold(color: Color) -> Style {
    fg(color).add_modifier(Modifier::BOLD)
}

/// A label in the agent's text, on the raised surface in the colour of its tone. The
/// model names only the tone; the colours are the theme's.
pub fn tone(tone: Tone) -> Style {
    let on = Style::new().bg(RAISED);
    match tone {
        Tone::Neutral => on.fg(TEXT_SOFT),
        Tone::Info => on.fg(DUSK),
        Tone::Success => on.fg(POSITIVE),
        Tone::Warning => on.fg(WARNING),
        Tone::Danger => on.fg(NEGATIVE),
        Tone::Accent => on.fg(ACCENT).add_modifier(Modifier::BOLD),
    }
}

/// `NO_COLOR` is set and not empty, as no-color.org has it; read once.
pub fn no_color() -> bool {
    static NO_COLOR: OnceLock<bool> = OnceLock::new();
    *NO_COLOR.get_or_init(|| std::env::var_os("NO_COLOR").is_some_and(|value| !value.is_empty()))
}

/// How full something is, from quiet ink through the amber to red at the end: `at`
/// runs from 0 to 1.
pub fn dusk(at: f64) -> Color {
    const STOPS: [(f64, (u8, u8, u8)); 4] = [
        (0.0, (122, 130, 150)),
        (0.5, (163, 169, 184)),
        (0.8, (232, 168, 90)),
        (1.0, (229, 72, 77)),
    ];
    let at = at.clamp(0.0, 1.0);
    let upper = STOPS
        .iter()
        .position(|&(stop, _)| stop >= at)
        .unwrap_or(STOPS.len() - 1);
    let (end, to) = STOPS[upper.max(1)];
    let (start, from) = STOPS[upper.max(1) - 1];
    let mix = (at - start) / (end - start);
    let channel = |a: u8, b: u8| (a as f64 + (b as f64 - a as f64) * mix).round() as u8;
    Color::Rgb(
        channel(from.0, to.0),
        channel(from.1, to.1),
        channel(from.2, to.2),
    )
}

/// The text colour of a tone the protocol names, such as a task's status: no surface.
pub fn tone_fg(tone: Tone) -> Color {
    match tone {
        Tone::Neutral => TEXT_MUTED,
        Tone::Info => DUSK,
        Tone::Success => POSITIVE,
        Tone::Warning => WARNING,
        Tone::Danger => NEGATIVE,
        Tone::Accent => ACCENT,
    }
}

/// The roles a theme recolours, in the order of `roles`.
const ROLES: [Color; 15] = [
    DEEP, SURFACE, RAISED, HAIRLINE, SELECTED, TEXT, TEXT_SOFT, TEXT_MUTED, ACCENT, DUSK, POSITIVE,
    NEGATIVE, INFO, WARNING, CODE,
];

/// A colour of the catalogue as the terminal draws it.
pub fn rgb(value: &str) -> Color {
    let color = Theme::rgb(value);
    Color::Rgb(color.r, color.g, color.b)
}

/// The theme's colour for each of `ROLES`. The names and headings take the theme's own
/// magenta, the colour beside its accent; code its colour of names; hairlines and the marked text are its text
/// mixed into its page, as each theme leaves them open.
fn roles(theme: &Theme) -> [Color; 15] {
    let page = Theme::rgb(theme.background);
    let mixed = |value: &str, amount: f32| {
        let color = page.mix(Theme::rgb(value), amount);
        Color::Rgb(color.r, color.g, color.b)
    };
    [
        rgb(theme.panel),
        rgb(theme.surface),
        rgb(theme.raised),
        mixed(theme.foreground, 0.2),
        mixed(theme.accent, 0.3),
        rgb(theme.foreground),
        rgb(theme.secondary),
        rgb(theme.muted),
        rgb(theme.accent),
        rgb(theme.terminal[5]),
        rgb(theme.success),
        rgb(theme.danger),
        rgb(theme.info),
        rgb(theme.warning),
        rgb(theme.syntax.function),
    ]
}

/// The terminal shows 24-bit colour, as it says in `COLORTERM`; read once.
fn truecolor() -> bool {
    static TRUECOLOR: OnceLock<bool> = OnceLock::new();
    *TRUECOLOR.get_or_init(|| {
        std::env::var("COLORTERM")
            .is_ok_and(|value| matches!(value.as_str(), "truecolor" | "24bit"))
    })
}

/// Puts the theme `id` on a drawn frame, and brings its colours to the 256 of the xterm
/// palette on a terminal without 24-bit colour. The default theme is the look above, so
/// it changes nothing on a terminal that has it. With `NO_COLOR` nothing is painted.
pub fn recolor(buffer: &mut Buffer, id: &str) {
    if no_color() {
        return;
    }
    let theme = themes::find(id);
    let worn = (theme.id != themes::DEFAULT).then(|| (roles(theme), theme));
    let full = truecolor();
    if worn.is_none() && full {
        return;
    }
    let shade = |color: Color, own: Option<Color>| -> Color {
        let color = match (&worn, color) {
            (Some(_), Color::Reset) => own.unwrap_or(color),
            (Some((roles, _)), color) => ROLES
                .iter()
                .position(|role| *role == color)
                .map_or(color, |at| roles[at]),
            (None, color) => color,
        };
        if full { color } else { indexed(color) }
    };
    let (text, page) = match &worn {
        Some((_, theme)) => (Some(rgb(theme.foreground)), Some(rgb(theme.background))),
        None => (None, None),
    };
    for cell in &mut buffer.content {
        cell.fg = shade(cell.fg, text);
        cell.bg = shade(cell.bg, page);
    }
}

/// The nearest of the xterm palette's 256 colours: its 6x6x6 cube or its grey ramp.
fn indexed(color: Color) -> Color {
    let Color::Rgb(r, g, b) = color else {
        return color;
    };
    const LEVELS: [u8; 6] = [0, 95, 135, 175, 215, 255];
    let step = |c: u8| {
        LEVELS
            .iter()
            .enumerate()
            .min_by_key(|(_, level)| (i32::from(**level) - i32::from(c)).abs())
            .map_or(0, |(at, _)| at)
    };
    let (ri, gi, bi) = (step(r), step(g), step(b));
    let distance = |x: (u8, u8, u8)| {
        let d = |a: u8, b: u8| (i32::from(a) - i32::from(b)).pow(2);
        d(x.0, r) + d(x.1, g) + d(x.2, b)
    };
    let cube = (LEVELS[ri], LEVELS[gi], LEVELS[bi]);
    let average = (u32::from(r) + u32::from(g) + u32::from(b)) / 3;
    let grey_at = (average.saturating_sub(3) / 10).min(23) as u8;
    let grey = 8 + 10 * grey_at;
    if distance((grey, grey, grey)) < distance(cube) {
        Color::Indexed(232 + grey_at)
    } else {
        Color::Indexed(16 + 36 * ri as u8 + 6 * gi as u8 + bi as u8)
    }
}

#[cfg(test)]
mod tests {
    use super::{ACCENT, Buffer, Color, TEXT, indexed, recolor};
    use ratatui::layout::Rect;

    #[test]
    fn a_theme_takes_every_role_and_the_terminals_own_colours() {
        let mut buffer = Buffer::empty(Rect::new(0, 0, 2, 1));
        buffer.content[0].fg = ACCENT;
        buffer.content[1].fg = TEXT;
        recolor(&mut buffer, "github-light");
        let github = dusk_protocol::theme::find("github-light");
        let expect = |value: &str| super::rgb(value);
        // Indexed on a test machine without COLORTERM, so compare after the same step.
        let same = |a: Color, b: Color| a == b || a == indexed(b);
        assert!(same(buffer.content[0].fg, expect(github.accent)));
        assert!(same(buffer.content[1].fg, expect(github.foreground)));
        assert!(same(buffer.content[0].bg, expect(github.background)));
    }

    #[test]
    fn the_xterm_palette_holds_its_own_colours() {
        assert_eq!(indexed(Color::Rgb(0, 0, 0)), Color::Indexed(16));
        assert_eq!(indexed(Color::Rgb(255, 255, 255)), Color::Indexed(231));
        assert_eq!(indexed(Color::Rgb(95, 135, 175)), Color::Indexed(67));
        assert_eq!(indexed(Color::Rgb(128, 128, 128)), Color::Indexed(244));
    }
}
