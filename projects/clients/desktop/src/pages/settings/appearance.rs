//! How the window looks: the theme, and the fonts with their sizes.

use crate::ui::Reported;
use gpui_kit::{
    component::{
        ActiveTheme, Colorize, IconName, Sizable,
        button::Button,
        input::Input,
        menu::{DropdownMenu, PopupMenuItem},
    },
    prelude::FluentBuilder,
    *,
};

use super::{section, section_hint_color};
use crate::{
    ui::{
        Type,
        controls::{Fit, Height},
        theme, widgets,
    },
    workspace::Workspace,
};
use dusk_protocol::config::{SettingRow, TimeFormat, bounds::MAX_IDLE_SCREEN_MINUTES};

pub fn render(ws: &mut Workspace, _: &mut Window, cx: &mut Context<Workspace>) -> Div {
    let prefs = theme::prefs(cx).clone();
    // A list in two columns: every theme's name beside a strip of its colors, the one
    // worn marked. A click wears it at once and keeps it in the core's config, which every
    // client follows.
    let mut themes = div().grid().grid_cols(2).gap_x_2().gap_y_0p5().py_1();
    for palette in theme::THEMES {
        themes = themes.child(theme_row(palette, palette.id == prefs.theme, cx));
    }
    let sizes = |current: f32, options: &'static [f32], mono: bool, cx: &mut Context<Workspace>| {
        let mut row = div().flex().flex_wrap().gap_1();
        for &size in options {
            row = row.child(
                crate::ui::controls::choice(
                    Button::new(SharedString::from(format!("size-{mono}-{size}"))).compact(),
                    size == current,
                    cx,
                )
                .label(format!("{size:.0}"))
                .on_press(
                    "settings.text_size",
                    cx.listener(move |_, _, _, cx| {
                        theme::change(cx, |prefs| {
                            if mono {
                                prefs.mono_size = size;
                            } else {
                                prefs.font_size = size;
                            }
                        });
                    }),
                ),
            );
        }
        row
    };
    let query = ws.font_search.read(cx).value().trim().to_lowercase();
    let mut fonts = div()
        .id("fonts")
        .max_h(px(236.))
        .overflow_y_scroll()
        // The wheel over the list moves the list, not the page under it.
        .occlude()
        .flex()
        .flex_col()
        .rounded(px(crate::ui::radius::S))
        .bg(cx.theme().background)
        .p_1();
    let current = prefs.font.clone();
    fonts = fonts.child(font_row("System default", None, current.is_none(), cx));
    for family in ws
        .fonts
        .iter()
        .filter(|family| query.is_empty() || family.to_lowercase().contains(&query))
        .take(200)
    {
        let chosen = current.as_deref() == Some(family.as_str());
        fonts = fonts.child(font_row(family, Some(family.clone()), chosen, cx));
    }
    let current_label = current.as_deref().unwrap_or("System default");
    let font_controls = div()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_2()
                .child(div().body().child(SettingRow::InterfaceFont.label()))
                .child(
                    div()
                        .small()
                        .text_color(section_hint_color(cx))
                        .child(current_label.to_owned()),
                ),
        )
        .child(
            Input::new(&ws.font_search)
                .fit(Height::Form)
                .large()
                .aria_label("Find a font"),
        )
        .child(fonts);
    let font_controls = super::marks::mark(ws, SettingRow::InterfaceFont, font_controls, cx);
    let themes =
        super::marks::mark(ws, SettingRow::Theme, themes, cx).rounded(px(crate::ui::radius::S));
    div()
        .flex()
        .flex_col()
        .gap_4()
        .child(section("Theme", "", cx).child(themes))
        .child(section("Interface", "", cx).child(interface_row(ws, cx)))
        .child(
            section("Atmosphere", "", cx)
                .child(type_size(
                    ws,
                    SettingRow::Sky,
                    div().child(
                        gpui_kit::component::switch::Switch::new("appearance-sky")
                            .checked(prefs.sky)
                            .on_click(cx.listener(|_, on: &bool, _, cx| {
                                crate::ui::reported::report("settings.sky", cx);
                                let on = *on;
                                theme::change(cx, move |prefs| prefs.sky = on);
                            })),
                    ),
                    cx,
                ))
                .child(type_size(
                    ws,
                    SettingRow::Mist,
                    div().child(
                        gpui_kit::component::switch::Switch::new("appearance-fog")
                            .checked(prefs.fog)
                            .on_click(cx.listener(|_, on: &bool, _, cx| {
                                crate::ui::reported::report("settings.fog", cx);
                                let on = *on;
                                theme::change(cx, move |prefs| prefs.fog = on);
                            })),
                    ),
                    cx,
                ))
                .child(type_size(
                    ws,
                    SettingRow::IdleMinutes,
                    super::behavior::stepper(
                        ws,
                        "idle-minutes",
                        u64::from(ws.status.idle_screen_minutes),
                        (0, u64::from(MAX_IDLE_SCREEN_MINUTES)),
                        super::behavior::Limit::IdleMinutes,
                        cx,
                    ),
                    cx,
                ))
                .child(type_size(
                    ws,
                    SettingRow::Fireflies,
                    div().child(
                        gpui_kit::component::switch::Switch::new("appearance-fireflies")
                            .checked(prefs.fireflies)
                            .on_click(cx.listener(|_, on: &bool, _, cx| {
                                crate::ui::reported::report("settings.fireflies", cx);
                                let on = *on;
                                theme::change(cx, move |prefs| prefs.fireflies = on);
                            })),
                    ),
                    cx,
                ))
                .child(type_size(
                    ws,
                    SettingRow::ReduceMotion,
                    div().child(
                        gpui_kit::component::switch::Switch::new("appearance-reduce-motion")
                            .checked(prefs.reduce_motion)
                            .on_click(cx.listener(|_, on: &bool, _, cx| {
                                crate::ui::reported::report("settings.reduce_motion", cx);
                                let on = *on;
                                theme::change(cx, move |prefs| prefs.reduce_motion = on);
                            })),
                    ),
                    cx,
                )),
        )
        .child(
            // Kept in the core's config, so the browser client follows the same switch.
            section("Chat", "", cx)
                .child(type_size(
                    ws,
                    SettingRow::EditDiffs,
                    div().child(
                        gpui_kit::component::switch::Switch::new("appearance-edit-diffs")
                            .checked(ws.status.edit_diffs)
                            .on_click(cx.listener(|ws, on: &bool, _, cx| {
                                crate::ui::reported::report("settings.edit_diffs", cx);
                                ws.set_config("appearance.edit_diffs", on.to_string(), cx)
                            })),
                    ),
                    cx,
                ))
                .child(type_size(
                    ws,
                    SettingRow::AnswerTime,
                    div().child(
                        gpui_kit::component::switch::Switch::new("appearance-answer-time")
                            .checked(ws.status.answer_time)
                            .on_click(cx.listener(|ws, on: &bool, _, cx| {
                                crate::ui::reported::report("settings.answer_time", cx);
                                ws.set_config("appearance.answer_time", on.to_string(), cx)
                            })),
                    ),
                    cx,
                ))
                .child(type_size(
                    ws,
                    SettingRow::MessageTime,
                    div().child(
                        gpui_kit::component::switch::Switch::new("appearance-message-time")
                            .checked(ws.status.message_time)
                            .on_click(cx.listener(|ws, on: &bool, _, cx| {
                                crate::ui::reported::report("settings.message_time", cx);
                                ws.set_config("appearance.message_time", on.to_string(), cx)
                            })),
                    ),
                    cx,
                ))
                .child(type_size(
                    ws,
                    SettingRow::TimeFormat,
                    time_format(ws, cx),
                    cx,
                ))
                .child(type_size(
                    ws,
                    SettingRow::ComposerGlow,
                    div().child(
                        gpui_kit::component::switch::Switch::new("appearance-composer-glow")
                            .checked(ws.status.composer_glow)
                            .on_click(cx.listener(|ws, on: &bool, _, cx| {
                                crate::ui::reported::report("settings.composer_glow", cx);
                                ws.set_config("appearance.composer_glow", on.to_string(), cx)
                            })),
                    ),
                    cx,
                ))
                .child(type_size(
                    ws,
                    SettingRow::LinkPreviews,
                    div().child(
                        gpui_kit::component::switch::Switch::new("appearance-link-previews")
                            .checked(ws.status.link_previews)
                            .on_click(cx.listener(|ws, on: &bool, _, cx| {
                                crate::ui::reported::report("settings.link_previews", cx);
                                ws.set_config("appearance.link_previews", on.to_string(), cx)
                            })),
                    ),
                    cx,
                )),
        )
        .child(
            section("Typography", "", cx)
                .child(type_size(
                    ws,
                    SettingRow::InterfaceSize,
                    sizes(prefs.font_size, theme::FONT_SIZES, false, cx),
                    cx,
                ))
                .child(type_size(
                    ws,
                    SettingRow::CodeSize,
                    sizes(prefs.mono_size, theme::MONO_SIZES, true, cx),
                    cx,
                ))
                .child(font_controls),
        )
}

/// How times in the chat are written, on a button that opens the formats.
fn time_format(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    let current = ws.status.time_format;
    let workspace = cx.weak_entity();
    let button = Button::new("appearance-time-format")
        .fit(Height::Form)
        .outline()
        .label(current.label())
        .dropdown_caret(true)
        .tooltip("How times in the chat are written")
        .dropdown_menu(move |mut menu, _, _| {
            for format in TimeFormat::ALL {
                let workspace = workspace.clone();
                menu = menu.item(
                    PopupMenuItem::new(format.label())
                        .checked(format == current)
                        .on_click(move |_, _, cx| {
                            crate::ui::reported::report("settings.time_format", cx);
                            let _ = workspace.update(cx, |ws, cx| {
                                ws.set_config(
                                    "appearance.time_format",
                                    format.name().to_owned(),
                                    cx,
                                )
                            });
                        }),
                );
            }
            menu
        });
    div().child(button)
}

/// The interface the app opens with: the chosen one on a button that opens the list of
/// them. It is this app's own choice, not a row of the core's config.
fn interface_row(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_2()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(div().body().child("Interface"))
                .child(
                    div()
                        .small()
                        .text_color(section_hint_color(cx))
                        .child("The window Dusk Code opens with: its own, or one a plugin brings."),
                ),
        )
        .child(crate::interface::picker::button(ws, cx))
}

fn theme_row(
    palette: &'static theme::Palette,
    chosen: bool,
    cx: &mut Context<Workspace>,
) -> Stateful<Div> {
    let accent = cx.theme().primary;
    let id = palette.id;
    let strip = palette
        .swatches()
        .into_iter()
        .fold(
            div().flex().flex_shrink_0().rounded_sm().overflow_hidden(),
            |strip, color| strip.child(div().w(px(12.)).h(px(18.)).bg(hex(color))),
        )
        .border_1()
        .border_color(cx.theme().border);
    widgets::row(SharedString::from(format!("theme-{id}")), chosen, cx)
        .h(px(36.))
        .child(strip)
        .child(div().flex_1().truncate().child(palette.name))
        .when(chosen, |row| {
            row.child(widgets::icon(IconName::Check, accent))
        })
        .on_press(
            "settings.theme",
            cx.listener(move |ws, _, _, cx| ws.wear_theme(id, cx)),
        )
}

impl Workspace {
    /// Wears a theme at once and keeps it in the core's config, which every client
    /// follows; an unknown id wears the default.
    pub fn wear_theme(&mut self, id: &str, cx: &mut Context<Self>) {
        let id = dusk_protocol::theme::find(id).id;
        theme::change(cx, |prefs| prefs.theme = id.to_owned());
        self.set_config("appearance.theme", id.to_owned(), cx);
    }

    /// Sets a key of the core's config; the status brings the new value back.
    pub(super) fn set_config(&mut self, key: &'static str, value: String, cx: &mut Context<Self>) {
        self.core.call(
            cx,
            move |client| async move { client.settings().config(key, &value).await },
            |ws, result, cx| {
                if let Err(error) = result {
                    ws.fail(error, cx);
                }
            },
        );
    }
}

fn type_size(ws: &Workspace, row: SettingRow, control: Div, cx: &mut Context<Workspace>) -> Div {
    let line = div()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_2()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(div().body().child(row.label()))
                        .children(
                            super::marks::changed(ws, row)
                                .then(|| div().size(px(6.)).rounded_full().bg(cx.theme().primary)),
                        ),
                )
                .child(
                    div()
                        .small()
                        .text_color(section_hint_color(cx))
                        .child(row.hint()),
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .children(super::marks::reset(ws, row, cx))
                .child(control),
        );
    super::marks::mark(ws, row, line, cx).rounded(px(crate::ui::radius::S))
}

fn font_row(
    label: &str,
    family: Option<String>,
    chosen: bool,
    cx: &mut Context<Workspace>,
) -> Stateful<Div> {
    let accent = cx.theme().primary;
    let shown = family.clone();
    // A fixed height: a decorative face would otherwise make its row shorter or taller.
    widgets::row(SharedString::from(format!("font-{label}")), chosen, cx)
        .h(px(36.))
        .child(
            div()
                .flex_1()
                .truncate()
                .when_font(shown)
                .child(label.to_owned()),
        )
        .when(chosen, |row| {
            row.child(widgets::icon(IconName::Check, accent))
        })
        .on_press(
            "settings.font",
            cx.listener(move |_, _, _, cx| {
                let family = family.clone();
                theme::change(cx, |prefs| prefs.font = family);
            }),
        )
}

trait WhenFont {
    fn when_font(self, family: Option<String>) -> Self;
}

impl WhenFont for Div {
    fn when_font(self, family: Option<String>) -> Self {
        match family {
            Some(family) => self.font_family(family),
            None => self,
        }
    }
}

fn hex(color: &str) -> Hsla {
    Hsla::parse_hex(color).unwrap_or_default()
}
