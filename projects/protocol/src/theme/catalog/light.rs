//! Published light themes, each from its project's own palette. Only the colours a palette
//! leaves open are derived: a deeper panel, a muted text brought up to read on the page.

use crate::theme::{Syntax, Theme};

// GitHub: `@primer/primitives` 7, `colors/light.json`.
pub const GITHUB_LIGHT: Theme = Theme {
    id: "github-light",
    name: "GitHub Light",
    dark: false,
    background: "#ffffff",
    panel: "#f6f8fa",
    surface: "#ffffff",
    raised: "#eaeef2",
    band: "#f6f8fa",
    foreground: "#1f2328",
    secondary: "#424a53",
    muted: "#656d76",
    accent: "#0969da",
    on_accent: "#ffffff",
    identity: None,
    success: "#1a7f37",
    warning: "#9a6700",
    danger: "#d1242f",
    info: "#0969da",
    syntax: Syntax {
        keyword: "#cf222e",
        function: "#6639ba",
        type_name: "#953800",
        string: "#0a3069",
        number: "#0550ae",
        comment: "#6e7781",
        operator: "#24292f",
    },
    terminal: [
        "#24292f", "#cf222e", "#116329", "#4d2d00", "#0969da", "#8250df", "#1b7c83", "#6e7781",
        "#57606a", "#a40e26", "#1a7f37", "#633c01", "#218bff", "#a475f9", "#3192aa", "#8c959f",
    ],
};

// Catppuccin: catppuccin/palette, `palette.json`.
pub const CATPPUCCIN_LATTE: Theme = Theme {
    id: "catppuccin-latte",
    name: "Catppuccin Latte",
    dark: false,
    background: "#eff1f5",
    panel: "#e6e9ef",
    surface: "#e6e9ef",
    raised: "#ccd0da",
    band: "#e8ebf0",
    foreground: "#4c4f69",
    secondary: "#5c5f77",
    muted: "#696c82",
    accent: "#8839ef",
    on_accent: "#ffffff",
    identity: None,
    success: "#40a02b",
    warning: "#fe640b",
    danger: "#d20f39",
    info: "#1e66f5",
    syntax: Syntax {
        keyword: "#8839ef",
        function: "#1e66f5",
        type_name: "#df8e1d",
        string: "#40a02b",
        number: "#fe640b",
        comment: "#7c7f93",
        operator: "#04a5e5",
    },
    terminal: [
        "#5c5f77", "#d20f39", "#40a02b", "#df8e1d", "#1e66f5", "#ea76cb", "#179299", "#acb0be",
        "#6c6f85", "#d20f39", "#40a02b", "#df8e1d", "#1e66f5", "#ea76cb", "#179299", "#bcc0cc",
    ],
};

// Gruvbox: morhetz/gruvbox, `colors/gruvbox.vim`.
pub const GRUVBOX_LIGHT: Theme = Theme {
    id: "gruvbox-light",
    name: "Gruvbox Light",
    dark: false,
    background: "#fbf1c7",
    panel: "#f2e5bc",
    surface: "#f9f5d7",
    raised: "#ebdbb2",
    band: "#faf4d3",
    foreground: "#3c3836",
    secondary: "#504945",
    muted: "#766a5f",
    accent: "#af3a03",
    on_accent: "#ffffff",
    identity: None,
    success: "#79740e",
    warning: "#b57614",
    danger: "#9d0006",
    info: "#076678",
    syntax: Syntax {
        keyword: "#9d0006",
        function: "#79740e",
        type_name: "#b57614",
        string: "#79740e",
        number: "#8f3f71",
        comment: "#928374",
        operator: "#427b58",
    },
    terminal: [
        "#fbf1c7", "#cc241d", "#98971a", "#d79921", "#458588", "#b16286", "#689d6a", "#7c6f64",
        "#928374", "#9d0006", "#79740e", "#b57614", "#076678", "#8f3f71", "#427b58", "#3c3836",
    ],
};

// Solarized: altercation/solarized.
pub const SOLARIZED_LIGHT: Theme = Theme {
    id: "solarized-light",
    name: "Solarized Light",
    dark: false,
    background: "#fdf6e3",
    panel: "#eee8d5",
    surface: "#fefaf1",
    raised: "#f4f2ea",
    band: "#fef9ee",
    foreground: "#586e75",
    secondary: "#5b7077",
    muted: "#5e7379",
    accent: "#268bd2",
    on_accent: "#ffffff",
    identity: None,
    success: "#859900",
    warning: "#b58900",
    danger: "#dc322f",
    info: "#2aa198",
    syntax: Syntax {
        keyword: "#859900",
        function: "#268bd2",
        type_name: "#b58900",
        string: "#2aa198",
        number: "#d33682",
        comment: "#93a1a1",
        operator: "#859900",
    },
    terminal: [
        "#073642", "#dc322f", "#859900", "#b58900", "#268bd2", "#d33682", "#2aa198", "#eee8d5",
        "#002b36", "#cb4b16", "#586e75", "#657b83", "#839496", "#6c71c4", "#93a1a1", "#fdf6e3",
    ],
};
