//! The themes every client can wear: one catalogue, so a theme chosen in one client is the
//! same theme in the others. The choice is `appearance.theme` of the config, an `id` here;
//! each client spreads a theme's few colours over its own surfaces.

mod catalog;
mod color;

pub use catalog::THEMES;
pub use color::Rgb;

/// The theme a new config and an unknown id get.
pub const DEFAULT: &str = "dusk";

/// The least contrast a hairline keeps against the side columns and the page on either
/// side of it: seen at a glance, still quiet. Dusk's own themes meet it at the alpha they
/// shipped with.
pub const HAIRLINE_CONTRAST: f32 = 1.12;

/// The alpha a hairline starts from: the text colour at about 8%.
const HAIRLINE_ALPHA: u8 = 0x14;

/// The least contrast a colour of the name keeps against the page and the side columns:
/// what large, heavy letters need to be read.
pub const WORDMARK_CONTRAST: f32 = 3.;

/// A theme: its palette, in `#rrggbb`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    /// What the config keeps.
    pub id: &'static str,
    /// What the list shows.
    pub name: &'static str,
    pub dark: bool,
    /// The chat column, the page itself.
    pub background: &'static str,
    /// The side columns: the deepest surface.
    pub panel: &'static str,
    /// Cards and inputs.
    pub surface: &'static str,
    /// An active row, a hovered card.
    pub raised: &'static str,
    /// The band over the message box: a shade beside `surface`.
    pub band: &'static str,
    /// Text that is read.
    pub foreground: &'static str,
    /// Text that explains it.
    pub secondary: &'static str,
    /// Text said in passing; still reads on the background.
    pub muted: &'static str,
    /// The one accent, used rarely.
    pub accent: &'static str,
    /// Text on a fill of the accent.
    pub on_accent: &'static str,
    /// Who speaks, beside the accent's what to do: the app's name, an agent's, the mark
    /// of an agent at work. None leaves those to the accent, or in the terminal to the
    /// theme's magenta.
    pub identity: Option<&'static str>,
    pub success: &'static str,
    pub warning: &'static str,
    pub danger: &'static str,
    pub info: &'static str,
    pub syntax: Syntax,
    /// The sixteen colours a terminal program names: black, red, green, yellow, blue,
    /// magenta, cyan, white, then their bright ones.
    pub terminal: [&'static str; 16],
}

/// The colours of code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Syntax {
    pub keyword: &'static str,
    pub function: &'static str,
    pub type_name: &'static str,
    pub string: &'static str,
    pub number: &'static str,
    pub comment: &'static str,
    pub operator: &'static str,
}

/// The theme of this id; an unknown or empty one is the default, so a config written by a
/// newer build still opens.
pub fn find(id: &str) -> &'static Theme {
    THEMES
        .iter()
        .find(|theme| theme.id == id)
        .unwrap_or(&THEMES[0])
}

/// The id of a theme by the name the clients kept before the catalogue: the desktop's
/// `gui.json` and the browser's storage held "Light", "Solar Dusk" and the like, so a
/// choice made then is still worn after the upgrade. Anything else is none.
pub fn legacy(name: &str) -> Option<&'static str> {
    Some(match name {
        "Dusk" => "dusk",
        "Light" => "dusk-light",
        "Dark" => "dark",
        "Solar Dusk" => "solar-dusk",
        "Eclipse" => "eclipse",
        _ => return None,
    })
}

impl Theme {
    /// A colour of the palette; the catalogue is checked by a test, so this never fails
    /// for one of its strings and gives black for anything else.
    pub fn rgb(value: &str) -> Rgb {
        Rgb::parse(value).unwrap_or_default()
    }

    /// The colour of a hairline, `#rrggbbaa`: the text colour at low alpha, the divider
    /// between the columns and the page and around cards. Some themes keep the page so
    /// close to the side columns that the line drawn at 8% melts into the page beside it;
    /// those get the least alpha that keeps `HAIRLINE_CONTRAST` against both.
    pub fn hairline(&self) -> String {
        let (text, page, panel) = (
            Self::rgb(self.foreground),
            Self::rgb(self.background),
            Self::rgb(self.panel),
        );
        let seen = |alpha: u8| {
            let amount = f32::from(alpha) / 255.;
            let (on_panel, on_page) = (panel.mix(text, amount), page.mix(text, amount));
            [
                on_panel.contrast(panel),
                on_panel.contrast(page),
                on_page.contrast(page),
            ]
            .iter()
            .all(|ratio| *ratio >= HAIRLINE_CONTRAST)
        };
        // A theme no alpha up to a quarter can serve keeps the quarter; the test of the
        // catalogue makes sure none needs it.
        let alpha = (HAIRLINE_ALPHA..=0x40)
            .find(|alpha| seen(*alpha))
            .unwrap_or(0x40);
        format!("{}{alpha:02x}", self.foreground)
    }

    /// The sunset the name "Dusk" is written in, as `count` colours from its first letter
    /// to its last: the default theme's amber, through its rose, into its iris. They are
    /// the same on every theme, as a name is, except where one would fade into the page
    /// (a light theme): there it is darkened, its hue kept, by the least amount that keeps
    /// `WORDMARK_CONTRAST` against the page and the side columns.
    pub fn sunset(&self, count: usize) -> Vec<Rgb> {
        let dusk = find(DEFAULT);
        let stops = [
            dusk.accent,
            dusk.danger,
            dusk.identity.unwrap_or(dusk.accent),
        ]
        .map(Self::rgb);
        let (page, panel) = (Self::rgb(self.background), Self::rgb(self.panel));
        // On a dark page the three read as they are; only a light one asks for less light.
        let dark = Rgb::default();
        let reads = |color: Rgb| {
            color.contrast(page) >= WORDMARK_CONTRAST && color.contrast(panel) >= WORDMARK_CONTRAST
        };
        (0..count)
            .map(|step| {
                // Where the colour lies between the first stop and the last, 0 to 2.
                let at = step as f32 * 2. / count.saturating_sub(1).max(1) as f32;
                let color = match at < 1. {
                    true => stops[0].mix(stops[1], at),
                    false => stops[1].mix(stops[2], at - 1.),
                };
                (0..=32u8)
                    .map(|toward| color.mix(dark, f32::from(toward) / 32.))
                    .find(|color| reads(*color))
                    .unwrap_or(color)
            })
            .collect()
    }

    /// The few colours a list shows of the theme, from the page to its accents.
    pub fn swatches(&self) -> [&'static str; 5] {
        [
            self.background,
            self.foreground,
            self.accent,
            self.success,
            self.danger,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::{DEFAULT, THEMES, Theme, find};

    fn all_colors(theme: &Theme) -> Vec<&'static str> {
        let s = theme.syntax;
        let mut colors = vec![
            theme.background,
            theme.panel,
            theme.surface,
            theme.raised,
            theme.band,
            theme.foreground,
            theme.secondary,
            theme.muted,
            theme.accent,
            theme.on_accent,
            theme.success,
            theme.warning,
            theme.danger,
            theme.info,
            s.keyword,
            s.function,
            s.type_name,
            s.string,
            s.number,
            s.comment,
            s.operator,
        ];
        colors.extend(theme.identity);
        colors.extend(theme.terminal);
        colors
    }

    #[test]
    fn every_color_parses_and_ids_are_unique() {
        assert_eq!(THEMES[0].id, DEFAULT);
        for theme in THEMES {
            for value in all_colors(theme) {
                assert!(super::Rgb::parse(value).is_some(), "{}: {value}", theme.id);
            }
            assert_eq!(THEMES.iter().filter(|t| t.id == theme.id).count(), 1);
        }
        assert_eq!(find("no such theme").id, DEFAULT);
        assert_eq!(find("").id, DEFAULT);
    }

    #[test]
    fn the_sunset_is_dusk_darks_own_and_reads_on_every_theme() {
        let dusk = find(DEFAULT);
        let own = [dusk.accent, dusk.danger, dusk.identity.unwrap()].map(Theme::rgb);
        assert_eq!(dusk.sunset(3), own);
        for theme in THEMES {
            let (page, panel) = (Theme::rgb(theme.background), Theme::rgb(theme.panel));
            for count in [1, 3, 4] {
                let colors = theme.sunset(count);
                assert_eq!(colors.len(), count);
                for color in colors {
                    let least = color.contrast(page).min(color.contrast(panel));
                    assert!(
                        least >= super::WORDMARK_CONTRAST,
                        "{}: {} at {least}",
                        theme.id,
                        color.hex()
                    );
                }
            }
        }
    }

    #[test]
    fn the_old_names_find_their_themes() {
        for name in ["Dusk", "Light", "Dark", "Solar Dusk", "Eclipse"] {
            let id = super::legacy(name).unwrap();
            assert_eq!(find(id).id, id, "{name}");
        }
        assert_eq!(super::legacy("dusk-light"), None);
    }

    #[test]
    fn a_hairline_is_seen_beside_the_columns_and_the_page() {
        for theme in THEMES {
            let line = theme.hairline();
            let alpha = u8::from_str_radix(&line[7..], 16).unwrap();
            assert!(alpha < 0x40, "{} needs a heavy hairline: {line}", theme.id);
            let (text, page, panel) = (
                Theme::rgb(theme.foreground),
                Theme::rgb(theme.background),
                Theme::rgb(theme.panel),
            );
            let amount = f32::from(alpha) / 255.;
            let (on_panel, on_page) = (panel.mix(text, amount), page.mix(text, amount));
            for (ratio, what) in [
                (on_panel.contrast(panel), "on the column"),
                (on_panel.contrast(page), "beside the page"),
                (on_page.contrast(page), "on the page"),
            ] {
                assert!(
                    ratio >= super::HAIRLINE_CONTRAST,
                    "{} hairline {what}: {ratio:.3}",
                    theme.id
                );
            }
        }
        // Dusk's own themes keep the line they shipped with; Dusk Dark's side columns
        // sit a step further below its page, so its line is a shade heavier.
        for id in ["dusk-light", "dark", "solar-dusk", "eclipse"] {
            let theme = find(id);
            assert_eq!(theme.hairline(), format!("{}14", theme.foreground), "{id}");
        }
        assert_eq!(find("dusk").hairline(), "#e5dbcd16");
    }

    #[test]
    fn text_reads_on_every_surface() {
        for theme in THEMES {
            let contrast = |a: &str, b: &str| Theme::rgb(a).contrast(Theme::rgb(b));
            for surface in [theme.background, theme.surface] {
                let ratio = contrast(theme.foreground, surface);
                assert!(ratio >= 4.5, "{} text on {surface}: {ratio:.2}", theme.id);
            }
            // Solarized's own base2 and base1 meet just under 4.5; the side columns and a
            // hovered row carry short labels, where 4 still reads.
            for surface in [theme.panel, theme.raised] {
                let ratio = contrast(theme.foreground, surface);
                assert!(ratio >= 4.0, "{} text on {surface}: {ratio:.2}", theme.id);
            }
            // Dusk's Eclipse sits just under 4.5 and is kept as it shipped.
            let ratio = contrast(theme.muted, theme.background);
            assert!(ratio >= 4.3, "{} muted text: {ratio:.2}", theme.id);
            let ratio = contrast(theme.accent, theme.background);
            assert!(ratio >= 3.0, "{} accent: {ratio:.2}", theme.id);
            let ratio = contrast(theme.on_accent, theme.accent);
            assert!(ratio >= 3.0, "{} text on the accent: {ratio:.2}", theme.id);
            assert_eq!(
                theme.dark,
                Theme::rgb(theme.background).luminance() < 0.2,
                "{} dark",
                theme.id
            );
        }
    }
}
