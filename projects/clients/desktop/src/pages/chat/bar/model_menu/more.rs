//! The models to choose from: the user's favourites first, then every enabled provider,
//! folded, with the models the user did not hide, under a search that unfolds whatever
//! matches. Over the model bar the list ends in the `custom` section, where a model no
//! provider lists is typed.

use crate::ui::Reported;
use dusk_protocol::{
    config::{RESERVED_NAME, RESERVED_NAME_WARNING, is_reserved_name},
    model::{Model, ProviderStatus},
};
use gpui_kit::{
    component::{
        ActiveTheme, Disableable, Icon, IconName,
        button::{Button, ButtonVariants},
        input::Input,
        tooltip::Tooltip,
    },
    *,
};

use super::{FIRST, ROW, catalog_status, model_row};
use crate::pages::chat::model_bar::{picker_heading, picker_hint, picker_panel};
use crate::ui::looping::Loop;
use crate::{
    ui::{Type, brand, icons::REFRESH, widgets},
    workspace::{Picker, Workspace},
};

/// The size of the ring of a provider's limits on its row, as the plan's ring over the
/// message box.
const USAGE_RING: f32 = 16.;

/// The models of a provider More models offers: all but the hidden ones, and the one in use
/// even when hidden, so the menu never loses the current model.
pub fn shown_models<'a>(provider: &'a ProviderStatus, current: &str) -> Vec<&'a Model> {
    let Ok(models) = &provider.models else {
        return Vec::new();
    };
    models
        .iter()
        .filter(|model| {
            !provider.is_hidden(&model.id)
                || current.split_once('/') == Some((provider.name.as_str(), model.id.as_str()))
        })
        .collect()
}

/// The search typed at the top of More models, lowercased; empty when there is none.
pub fn models_query(ws: &Workspace, cx: &App) -> String {
    ws.models_search.read(cx).value().trim().to_lowercase()
}

/// Whether a provider's name holds the search, and its shown models that match: a
/// matching name keeps all of them, otherwise only the models whose id holds it.
fn matching<'a>(
    provider: &'a ProviderStatus,
    current: &str,
    query: &str,
) -> (bool, Vec<&'a Model>) {
    let name_matches = provider.name.to_lowercase().contains(query);
    let models = shown_models(provider, current)
        .into_iter()
        .filter(|model| name_matches || model.id.to_lowercase().contains(query))
        .collect();
    (name_matches, models)
}

/// The list of Settings: every enabled provider's models under a search, in a panel of
/// its own. `current` is marked as chosen; `top`, when given, is the first row, above
/// the providers (a tier's "Same as the chat").
pub fn all_models(
    ws: &Workspace,
    current: &str,
    top: Option<AnyElement>,
    max_height: f32,
    width: f32,
    cx: &mut Context<Workspace>,
) -> Div {
    picker_panel(cx)
        .w(px(width))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .pl_3()
                .pr_1()
                .h(px(ROW))
                .child(div().small().text_color(picker_hint(cx)).child("Providers"))
                .child(refresh(ws, cx)),
        )
        .child(search(ws))
        .child(list(ws, current, top, false, cx).max_h(px(max_height - 54. - ROW)))
}

/// The box that filters the list as it is typed in.
pub fn search(ws: &Workspace) -> Div {
    div()
        .px_1()
        .pb_1()
        .child(Styled::h(Input::new(&ws.models_search), px(ROW)).aria_label("Search models"))
}

/// The favourites the list shows at its top: those of a provider that is listed and
/// switched on, which hold the search when there is one.
fn favorites<'a>(ws: &Workspace, kept: &'a [String], query: &str) -> Vec<&'a String> {
    kept.iter()
        .filter(|name| {
            name.split_once('/').is_some_and(|(provider, _)| {
                ws.providers
                    .iter()
                    .any(|listed| listed.enabled && listed.name == provider)
            }) && name.to_lowercase().contains(query)
        })
        .collect()
}

/// The rows themselves, scrolling: `top`, the favourites, the providers and, over the
/// model bar (`typed`), the `custom` section at the very end.
pub fn list(
    ws: &Workspace,
    current: &str,
    top: Option<AnyElement>,
    typed: bool,
    cx: &mut Context<Workspace>,
) -> Stateful<Div> {
    let mut scroll = div()
        .id("all-models")
        .flex()
        .flex_col()
        .overflow_y_scroll()
        // The wheel over the list moves the list, not the page under it.
        .occlude();
    let has_top = top.is_some();
    scroll = scroll.children(top);
    if ws.providers.is_empty() {
        scroll = scroll.child(widgets::muted(catalog_status(ws), cx));
    }
    let (foreground, hint) = (cx.theme().foreground, picker_hint(cx));
    let query = models_query(ws, cx);
    let searching = !query.is_empty();
    let kept = crate::ui::theme::prefs(cx).favorite_models.clone();
    let starred = favorites(ws, &kept, &query);
    let mut matched = !starred.is_empty();
    if !starred.is_empty() {
        scroll = scroll.child(picker_heading("Favorites", cx));
    }
    for name in starred {
        let (provider, id) = name.split_once('/').unwrap_or(("", name));
        let kind = ws.provider_kind(provider);
        scroll = scroll.child(model_row(
            "favorite",
            name,
            id,
            current,
            None,
            kind,
            true,
            Some(provider),
            cx,
        ));
    }
    // A provider switched off offers nothing, so it is not listed.
    for provider in ws.providers.iter().filter(|provider| provider.enabled) {
        let name = provider.name.clone();
        let pending = ws.models_pending.contains(&provider.name);
        let (name_matches, models) = matching(provider, current, &query);
        if searching && !name_matches && models.is_empty() {
            continue;
        }
        matched = true;
        let open = searching || ws.models_open.contains(&provider.name);
        let toggled = provider.name.clone();
        let count = match (&provider.models, pending) {
            (_, true) => String::from("..."),
            (Ok(_), _) => models.len().to_string(),
            (Err(_), _) => String::from("!"),
        };
        // The provider's name is the landmark of the list: larger and brighter than its
        // models, and it folds them, so two providers' models are never read as one.
        scroll = scroll.child(
            widgets::row(
                SharedString::from(format!("models-provider-{}", provider.name)),
                false,
                cx,
            )
            .role(Role::Button)
            .aria_label(provider.name.clone())
            .h(px(ROW + 4.))
            .child(widgets::icon(
                if open {
                    IconName::ChevronDown
                } else {
                    IconName::ChevronRight
                },
                hint,
            ))
            .child(widgets::icon(
                brand::provider(&provider.name, Some(provider.kind)),
                foreground,
            ))
            // The name whole: the limits are a ring beside it, their numbers and the
            // balance at the top of the unfolded section.
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .body()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(foreground)
                    .child(provider.name.clone()),
            )
            .children(provider.limits.as_ref().and_then(|limits| {
                super::super::ring::provider(&provider.name, limits, USAGE_RING, cx)
            }))
            .child(div().small().text_color(hint).child(count))
            .tooltip(move |window, cx| Tooltip::new(name.clone()).build(window, cx))
            .on_press(
                "composer.fold_provider",
                cx.listener(move |ws, _, _, cx| {
                    if !ws.models_open.remove(&toggled) {
                        ws.models_open.insert(toggled.clone());
                    }
                    cx.notify();
                }),
            ),
        );
        if !open {
            continue;
        }
        scroll = scroll.children(usage(provider, cx));
        // Its own section says it is still being asked; the others are already usable.
        if ws.models_pending.contains(&provider.name) {
            scroll = scroll.child(widgets::muted("Loading the models...", cx));
            continue;
        }
        match &provider.models {
            Ok(listed) if listed.is_empty() => {
                scroll = scroll.child(widgets::muted("No listed models", cx));
            }
            Ok(_) if models.is_empty() => {
                scroll = scroll.child(widgets::muted("Every model is hidden in Settings", cx));
            }
            Ok(_) => {
                // The digits pick from the list as it stands unfiltered, as `first_models` does,
                // and only over the model bar.
                let keyed = !searching
                    && ws.picker == Some(Picker::Model)
                    && current.split('/').next() == Some(provider.name.as_str());
                for (index, model) in models.iter().enumerate() {
                    let name = format!("{}/{}", provider.name, model.id);
                    let key = (keyed && index < FIRST).then_some(index + 1);
                    let starred = kept.contains(&name);
                    scroll = scroll.child(
                        model_row(
                            "model",
                            &name,
                            &model.id,
                            current,
                            key,
                            Some(provider.kind),
                            starred,
                            None,
                            cx,
                        )
                        .pl_6(),
                    );
                }
            }
            Err(error) => scroll = scroll.child(widgets::muted(error.clone(), cx)),
        }
    }
    if searching && !matched && !has_top {
        scroll = scroll.child(widgets::muted("No models match", cx));
    }
    if typed {
        scroll = custom(ws, scroll, cx);
    }
    scroll
}

/// The top of an unfolded provider's section: its balance and a bar for each window of
/// its limits, with when it resets. None when it reported neither.
fn usage(provider: &ProviderStatus, cx: &App) -> Option<Div> {
    let balance = provider
        .balance
        .as_ref()
        .and_then(|balance| balance.as_ref().ok())
        .map(|balance| {
            div()
                .small()
                .text_color(picker_hint(cx))
                .child(format!("Balance: {}", balance.text()))
        });
    let strip = provider
        .limits
        .as_ref()
        .and_then(|limits| crate::ui::usage::strip(limits, cx));
    (balance.is_some() || strip.is_some()).then(|| {
        div()
            .flex()
            .flex_col()
            .flex_none()
            .gap_1()
            .pl_6()
            .pr_2()
            .py_1()
            .children(balance)
            .children(strip)
    })
}

/// The `custom` section, folded: unfolded, the box where a model no provider lists is
/// typed as `provider/model`. The section's name is why no provider and no model may be
/// named so; a name typed here that is says it at once.
fn custom(ws: &Workspace, scroll: Stateful<Div>, cx: &mut Context<Workspace>) -> Stateful<Div> {
    let (foreground, hint, danger) = (cx.theme().foreground, picker_hint(cx), cx.theme().danger);
    let open = ws.custom_open;
    let scroll = scroll.child(
        widgets::row("models-custom", false, cx)
            .role(Role::Button)
            .aria_label("Custom model")
            .aria_expanded(open)
            .h(px(ROW + 4.))
            .flex_none()
            .child(widgets::icon(
                if open {
                    IconName::ChevronDown
                } else {
                    IconName::ChevronRight
                },
                hint,
            ))
            .child(widgets::icon(
                brand::provider(RESERVED_NAME, None),
                foreground,
            ))
            .child(
                div()
                    .flex_1()
                    .body()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(foreground)
                    .child(RESERVED_NAME),
            )
            .on_press(
                "composer.fold_custom_model",
                cx.listener(|ws, _, window, cx| {
                    ws.custom_open = !ws.custom_open;
                    if ws.custom_open {
                        ws.model_input
                            .update(cx, |input, cx| input.focus(window, cx));
                    }
                    cx.notify();
                }),
            ),
    );
    if !open {
        return scroll;
    }
    let reserved = ws.typed_reserved(ws.model_input.read(cx).value().trim());
    scroll
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap_2()
                .pl_6()
                .pr_1()
                .py_1()
                .child(
                    div().flex_1().min_w_0().child(
                        Styled::h(Input::new(&ws.model_input), px(ROW))
                            .aria_label("Custom model (provider/model)"),
                    ),
                )
                .child(
                    Button::new("use-custom-model")
                        .h(px(ROW))
                        .outline()
                        .label("Use")
                        .disabled(reserved)
                        .on_press(
                            "composer.use_custom_model",
                            cx.listener(|ws, _, _, cx| ws.use_typed_model(cx)),
                        ),
                ),
        )
        .children(reserved.then(|| {
            div()
                .flex_none()
                .pl_6()
                .pr_2()
                .pb_1()
                .small()
                .text_color(danger)
                .child(RESERVED_NAME_WARNING)
        }))
}

/// Asks every provider for its models again, for a model added since the list came.
pub fn refresh(ws: &Workspace, cx: &mut Context<Workspace>) -> AnyElement {
    let hint = picker_hint(cx);
    match ws.models_loading {
        // The same arrows turn while the providers answer.
        true => div()
            .size(px(crate::ui::size::CONTROL))
            .flex()
            .items_center()
            .justify_center()
            .child(
                Icon::default()
                    .path(REFRESH)
                    .text_color(hint)
                    .looping(std::time::Duration::from_millis(900), |icon, delta| {
                        icon.rotate(percentage(delta))
                    }),
            )
            .into_any_element(),
        false => Button::new("models-refresh")
            .ghost()
            .icon(Icon::default().path(REFRESH))
            .tooltip("Ask the providers for their models again")
            .on_press(
                "composer.refresh_models",
                cx.listener(|ws, _, _, cx| ws.load_models(cx)),
            )
            .into_any_element(),
    }
}

impl Workspace {
    /// The kind of API the listed provider `name` speaks, once the providers are listed.
    pub fn provider_kind(&self, name: &str) -> Option<dusk_protocol::config::ProviderKind> {
        self.providers
            .iter()
            .find(|listed| listed.name == name)
            .map(|listed| listed.kind)
    }

    /// Whether `name`, typed as `provider/model`, uses the reserved name: as its model,
    /// or as a provider that is not one an older config already names so.
    pub fn typed_reserved(&self, name: &str) -> bool {
        match name.split_once('/') {
            Some((provider, model)) => {
                is_reserved_name(model)
                    || (is_reserved_name(provider) && self.provider_kind(provider).is_none())
            }
            None => is_reserved_name(name),
        }
    }

    /// Stars a model, or takes its star away; the favourites are kept with the look.
    pub fn toggle_favorite(&mut self, name: &str, cx: &mut Context<Self>) {
        let name = name.to_owned();
        crate::ui::theme::change(cx, move |prefs| {
            match prefs.favorite_models.iter().position(|kept| *kept == name) {
                Some(at) => {
                    prefs.favorite_models.remove(at);
                }
                None => prefs.favorite_models.push(name),
            }
        });
        cx.notify();
    }

    /// The model the open list marks as chosen: a tier's, the one new chats start with,
    /// or the shown chat's.
    pub fn listed_current(&self) -> String {
        match self.picker {
            Some(Picker::Tier(tier)) => self.status.model_tiers.get(tier).chosen.clone(),
            Some(Picker::DefaultModel) => self.status.model.clone(),
            Some(Picker::Schedule) => Some(self.schedule_model()),
            _ => self.chat_model(),
        }
        .unwrap_or_default()
    }

    /// A pick from the list goes where the list was opened for: a tier takes it, `None`
    /// being the chat's model, and so does a scheduled task, `None` being the chosen
    /// model; otherwise the chat or new chats do.
    pub fn choose_listed_model(&mut self, name: Option<String>, cx: &mut Context<Self>) {
        match self.picker {
            Some(Picker::Tier(tier)) => {
                self.picker = None;
                self.set_model_tier(tier, name, cx);
                cx.notify();
            }
            Some(Picker::Schedule) => {
                self.picker = None;
                self.set_schedule_model(name, cx);
            }
            _ => {
                if let Some(name) = name {
                    self.choose_model(name, cx);
                }
            }
        }
    }

    /// Enter in the search picks its first match, the row at the top of the list.
    pub fn choose_first_match(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let query = models_query(self, cx);
        if query.is_empty() {
            return;
        }
        let first = match self.picker {
            Some(Picker::Tier(_)) if crate::pages::settings::tiers::same_matches(&query) => {
                Some(None)
            }
            Some(Picker::Schedule) if crate::pages::schedules::editor::chosen_matches(&query) => {
                Some(None)
            }
            Some(_) => {
                let current = self.listed_current();
                self.providers
                    .iter()
                    .filter(|provider| provider.enabled)
                    // A provider still being asked lists no rows yet.
                    .filter(|provider| !self.models_pending.contains(&provider.name))
                    .find_map(|provider| {
                        let (_, models) = matching(provider, &current, &query);
                        let model = models.first()?;
                        Some(Some(format!("{}/{}", provider.name, model.id)))
                    })
            }
            None => None,
        };
        let Some(first) = first else {
            return;
        };
        self.leave_models_search(window, cx);
        self.choose_listed_model(first, cx);
    }
}
