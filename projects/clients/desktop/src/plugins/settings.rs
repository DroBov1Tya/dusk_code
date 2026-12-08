//! Settings, Plugins: a tab for each plugin with settings of its own, under the Plugins
//! entry of the menu. A tab shows the settings its manifest describes, edited here and
//! kept by the core (`SettingsRequest::PluginSetting`), its actions as buttons, and the
//! parts it places under Settings with the chosen one's view.

use std::collections::HashMap;

use crate::ui::{
    Reported,
    elevation::{Elevation, Level},
};
use dusk_protocol::{
    config::{FieldKind, PluginField, PluginInfo},
    plugin::Place,
};
use gpui_kit::{
    component::{
        ActiveTheme, Disableable,
        button::Button,
        input::{Input, InputEvent, InputState},
        menu::{DropdownMenu, PopupMenuItem},
        switch::Switch,
    },
    prelude::FluentBuilder,
    *,
};

use super::{Key, place, view};
use crate::{
    ui::{
        Type,
        controls::{Fit, Height},
        size, widgets,
    },
    workspace::Workspace,
};

/// The reading width of the settings page, less its padding.
const WIDTH: f32 = 816.;

/// The text boxes of the shown tab's settings, by plugin and key, made when first drawn,
/// and why the last value typed in one was not kept.
#[derive(Default)]
pub struct Boxes {
    boxes: HashMap<(String, String), (Entity<InputState>, Subscription)>,
    problem: Option<((String, String), String)>,
}

/// The plugins with a tab, by name: those whose manifest describes settings, and those
/// that place a part under Settings.
pub fn tabs(ws: &Workspace) -> Vec<String> {
    let mut names: Vec<String> = ws
        .status
        .plugins
        .iter()
        .filter(|plugin| !plugin.fields.is_empty())
        .map(|plugin| plugin.name.clone())
        .chain(
            place::offered(ws)
                .filter(|part| part.place == Place::Settings)
                .map(|part| part.plugin.clone()),
        )
        .collect();
    names.sort();
    names.dedup();
    names
}

/// Whether any plugin has a tab, so the menu lists Plugins.
pub fn any(ws: &Workspace) -> bool {
    !tabs(ws).is_empty()
}

/// The tab shown: the one chosen, else the first.
pub fn shown_tab(ws: &Workspace) -> Option<String> {
    let tabs = tabs(ws);
    ws.plugins
        .tab
        .clone()
        .filter(|tab| tabs.contains(tab))
        .or_else(|| tabs.into_iter().next())
}

/// What a tab and the page under it call the plugin: its title, else its name.
pub fn tab_label(ws: &Workspace, name: &str) -> String {
    info(ws, name).map_or_else(|| name.to_owned(), |plugin| plugin.label().to_owned())
}

fn info<'a>(ws: &'a Workspace, name: &str) -> Option<&'a PluginInfo> {
    ws.status.plugins.iter().find(|plugin| plugin.name == name)
}

/// Before the page draws: a box for each setting of the shown tab typed as text, holding
/// its value, which Enter keeps.
pub fn settle(ws: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
    let Some(tab) = shown_tab(ws) else {
        return;
    };
    let typed: Vec<PluginField> = info(ws, &tab)
        .map(|plugin| {
            plugin
                .fields
                .iter()
                .filter(|field| typed(&field.kind))
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    let boxes = &mut ws.plugins.boxes.boxes;
    boxes.retain(|(plugin, _), _| *plugin == tab);
    for field in typed {
        let slot = (tab.clone(), field.key.clone());
        if boxes.contains_key(&slot) {
            continue;
        }
        let value = field.value.clone().unwrap_or_default();
        let input = cx.new(|cx| InputState::new(window, cx).default_value(value));
        let kept = slot.clone();
        let subscription = cx.subscribe_in(&input, window, move |ws, input, event, _, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                let value = input.read(cx).value().trim().to_owned();
                ws.set_plugin_field(kept.clone(), (!value.is_empty()).then_some(value), cx);
            }
        });
        boxes.insert(slot, (input, subscription));
    }
}

/// Whether a setting is edited in a text box.
fn typed(kind: &FieldKind) -> bool {
    matches!(kind, FieldKind::Text | FieldKind::Url | FieldKind::Number)
}

pub fn render(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    let Some(tab) = shown_tab(ws) else {
        return widgets::muted("No plugin adds settings.", cx);
    };
    let theme = cx.theme();
    let muted = theme.muted_foreground;
    let mut page = div().flex().flex_col().gap_4();
    if let Some(plugin) = info(ws, &tab) {
        page = page.child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(div().title().child(plugin.label().to_owned()))
                .when(!plugin.description.is_empty(), |about| {
                    about.child(
                        div()
                            .small()
                            .text_color(muted)
                            .child(plugin.description.clone()),
                    )
                })
                .children(
                    plugin
                        .problem
                        .clone()
                        .map(|problem| div().small().text_color(theme.warning).child(problem)),
                ),
        );
        if !plugin.fields.is_empty() {
            let rows = plugin
                .fields
                .iter()
                .map(|field| field_row(ws, &tab, plugin.enabled, field, cx));
            page = page.child(crate::pages::settings::list(rows.collect::<Vec<_>>(), cx));
        }
    }
    page.children(parts(ws, &tab, cx))
}

/// One setting: its name, what it is for, and how it is edited.
fn field_row(
    ws: &Workspace,
    plugin: &str,
    on: bool,
    field: &PluginField,
    cx: &mut Context<Workspace>,
) -> Div {
    let theme = cx.theme();
    let slot = (plugin.to_owned(), field.key.clone());
    let id = |what: &str| SharedString::from(format!("plugin-field-{what}:{plugin}/{}", field.key));
    let control: AnyElement = match &field.kind {
        FieldKind::Toggle => {
            let kept = slot.clone();
            Switch::new(id("switch"))
                .checked(field.value.as_deref() == Some("true"))
                .on_click(cx.listener(move |ws, on: &bool, _, cx| {
                    crate::ui::reported::report("settings.plugin_setting", cx);
                    ws.set_plugin_field(kept.clone(), Some(on.to_string()), cx);
                }))
                .into_any_element()
        }
        FieldKind::Select { options } => {
            let (options, chosen) = (options.clone(), field.value.clone());
            let workspace = cx.weak_entity();
            let kept = slot.clone();
            Button::new(id("select"))
                .fit(Height::Form)
                .outline()
                .label(chosen.clone().unwrap_or_else(|| "Choose".to_owned()))
                .dropdown_caret(true)
                .dropdown_menu(move |mut menu, _, _| {
                    for option in &options {
                        let (workspace, kept, value) =
                            (workspace.clone(), kept.clone(), option.clone());
                        let item = PopupMenuItem::new(option.clone())
                            .checked(chosen.as_ref() == Some(option))
                            .on_click(move |_, _, cx| {
                                crate::ui::reported::report("settings.plugin_setting", cx);
                                let (kept, value) = (kept.clone(), value.clone());
                                let _ = workspace.update(cx, |ws, cx| {
                                    ws.set_plugin_field(kept, Some(value), cx)
                                });
                            });
                        menu = menu.item(item);
                    }
                    menu
                })
                .into_any_element()
        }
        // A plugin's program runs only while the plugin is on.
        FieldKind::Action => {
            let pressed = (plugin.to_owned(), field.key.clone());
            Button::new(id("action"))
                .fit(Height::Form)
                .outline()
                .label(field.title.clone())
                .disabled(!on)
                .on_press(
                    "settings.plugin_action",
                    cx.listener(move |ws, _, window, cx| {
                        ws.press_plugin_button(pressed.clone(), None, window, cx)
                    }),
                )
                .into_any_element()
        }
        FieldKind::Text | FieldKind::Url | FieldKind::Number => {
            match ws.plugins.boxes.boxes.get(&slot) {
                Some((input, _)) => div()
                    .w(px(300.))
                    .child(
                        Input::new(input)
                            .fit(Height::Form)
                            .aria_label(field.title.clone()),
                    )
                    .into_any_element(),
                None => div().into_any_element(),
            }
        }
    };
    let problem = ws
        .plugins
        .boxes
        .problem
        .as_ref()
        .filter(|(at, _)| *at == slot)
        .map(|(_, problem)| {
            div()
                .small()
                .text_color(theme.danger)
                .child(problem.clone())
        });
    // An action's name is on its button; its row says what it does.
    let title = match field.kind {
        FieldKind::Action => None,
        _ => Some(match field.required {
            true => format!("{} (required)", field.title),
            false => field.title.clone(),
        }),
    };
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_4()
        .min_h(px(56.))
        .px_4()
        .py_2p5()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_0p5()
                .children(title.map(|title| div().body().child(title)))
                .children(
                    field
                        .description
                        .clone()
                        .map(|text| div().small().text_color(theme.muted_foreground).child(text)),
                )
                .children(problem),
        )
        .child(div().flex_none().child(control))
}

/// The parts `plugin` places under Settings, a row each, and the chosen one's view.
fn parts(ws: &Workspace, plugin: &str, cx: &mut Context<Workspace>) -> Option<Div> {
    let theme = cx.theme();
    let (foreground, muted) = (theme.foreground, theme.muted_foreground);
    let parts: Vec<_> = place::offered(ws)
        .filter(|part| part.place == Place::Settings && part.plugin == plugin)
        .collect();
    if parts.is_empty() {
        return None;
    }
    let mut rows = div().flex().flex_col().gap_0p5();
    for part in parts {
        let key = Key::of(part);
        let chosen = ws.plugins.settings.as_ref() == Some(&key);
        rows = rows.child(
            widgets::row(
                ElementId::Name(format!("plugin-settings:{}", key.pin()).into()),
                chosen,
                cx,
            )
            .h(px(size::ROW))
            .child(place::icon(part, size::ICON, foreground))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .body()
                    .child(part.title.clone()),
            )
            .child(div().meta().text_color(muted).child(part.plugin.clone()))
            .on_press(
                "settings.plugin_part",
                cx.listener(move |ws, _, _, cx| ws.open_plugin_part(key.clone(), cx)),
            ),
        );
    }
    let shown = ws
        .plugins
        .settings
        .as_ref()
        .filter(|key| key.plugin == plugin)
        .map(|key| {
            let room = view::Room {
                width: WIDTH - 40.,
                height: f32::INFINITY,
            };
            div()
                .flex()
                .flex_col()
                .gap_3()
                .p_5()
                .rounded(px(crate::ui::radius::L))
                .elevation(Level::Raised, cx)
                .child(
                    div()
                        .body()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(super::title(ws, key)),
                )
                .child(view::render(ws, key, room, cx))
        });
    Some(div().flex().flex_col().gap_4().child(rows).children(shown))
}

impl Workspace {
    /// Keeps a plugin's setting, or with none puts it back to its default, and says why
    /// when the core refuses it.
    fn set_plugin_field(
        &mut self,
        (plugin, key): (String, String),
        value: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.plugins.boxes.problem = None;
        let slot = (plugin.clone(), key.clone());
        let fits = info(self, &plugin)
            .and_then(|info| info.fields.iter().find(|field| field.key == key))
            .is_none_or(|field| {
                value
                    .as_deref()
                    .is_none_or(|value| field.kind.accepts(value))
            });
        if !fits {
            self.plugins.boxes.problem =
                Some((slot, "That is not a value for this setting.".into()));
            cx.notify();
            return;
        }
        self.core.call(
            cx,
            move |client| async move {
                client
                    .settings()
                    .plugin_setting(&plugin, &key, value.as_deref())
                    .await
            },
            move |ws, result, cx| {
                if let Err(error) = result {
                    ws.plugins.boxes.problem = Some((slot, format!("{error:#}")));
                }
                cx.notify();
            },
        );
    }
}
