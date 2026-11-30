//! The palettes, in the order of the list: Dusk's own first, then the published themes,
//! dark beside its light, and Dusk's older moods last.

mod dark;
mod dusk;
mod light;

use super::Theme;

pub const THEMES: &[Theme] = &[
    dusk::DUSK,
    dusk::DUSK_LIGHT,
    dark::GITHUB_DARK,
    light::GITHUB_LIGHT,
    dark::DRACULA,
    dark::CATPPUCCIN_MOCHA,
    dark::CATPPUCCIN_MACCHIATO,
    dark::CATPPUCCIN_FRAPPE,
    light::CATPPUCCIN_LATTE,
    dark::TOKYO_NIGHT,
    dark::NORD,
    dark::GRUVBOX_DARK,
    light::GRUVBOX_LIGHT,
    dark::SOLARIZED_DARK,
    light::SOLARIZED_LIGHT,
    dark::ONE_DARK,
    dark::ROSE_PINE,
    dusk::DARK,
    dusk::SOLAR_DUSK,
    dusk::ECLIPSE,
];
