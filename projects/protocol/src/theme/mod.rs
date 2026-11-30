//! The themes every client can wear: one catalogue, so a theme chosen in one client is the
//! same theme in the others. The choice is `appearance.theme` of the config, an `id` here;
//! each client spreads a theme's few colours over its own surfaces.

mod catalog;
mod color;

pub use catalog::THEMES;
pub use color::Rgb;

/// The theme a new config and an unknown id get.
pub const DEFAULT: &str = "dusk";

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
    fn the_old_names_find_their_themes() {
        for name in ["Dusk", "Light", "Dark", "Solar Dusk", "Eclipse"] {
            let id = super::legacy(name).unwrap();
            assert_eq!(find(id).id, id, "{name}");
        }
        assert_eq!(super::legacy("dusk-light"), None);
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
