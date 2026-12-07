//! The subagent models on the LLM page: the strong, default and weak models an agent may
//! give the subagents it asks, each one of the connected providers' models or the chat's
//! own. The core keeps them and says in the status which one lost its provider.

use crate::ui::Reported;
use dusk_protocol::config::{ModelTier, SettingRow, TierState};
use gpui_kit::{
    component::{ActiveTheme, IconName, button::Button},
    prelude::FluentBuilder,
    *,
};

use super::super::{list, setting};
use crate::pages::chat::model_menu::models_query;
use crate::ui::controls::{Fit, Height};
use crate::{
    ui::{Type, size, widgets},
    workspace::{Picker, Workspace},
};

/// What an unset tier shows: the subagent answers on the model of the chat that asks.
const SAME: &str = "Same as the chat";

pub fn render(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_3()
        .child(super::super::ai::section(
            "Subagent models",
            "The levels an agent can give the subagents it asks. A level left unset uses the chat's model.",
            cx,
        ))
        .child(list(
            ModelTier::ALL.map(|tier| row(ws, tier, ws.status.model_tiers.get(tier), cx)),
            cx,
        ))
}

fn row(ws: &Workspace, tier: ModelTier, state: &TierState, cx: &mut Context<Workspace>) -> Div {
    let row = match tier {
        ModelTier::Strong => SettingRow::StrongModel,
        ModelTier::Default => SettingRow::DefaultModel,
        ModelTier::Weak => SettingRow::WeakModel,
    };
    let missing = state.chosen.as_deref().filter(|_| state.missing);
    let warning = cx.theme().warning;
    let note = missing.map(|model| {
        let provider = model
            .split_once('/')
            .map_or(model, |(provider, _)| provider);
        div().small().text_color(warning).child(format!(
            "{provider} is not connected, so the chat's model answers"
        ))
    });
    setting(ws, row, cx).child(
        div()
            .flex()
            .flex_col()
            .items_end()
            .gap_1()
            .flex_shrink_0()
            .max_w(px(300.))
            .child(picker(ws, tier, state, cx))
            .children(note),
    )
}

/// The tier's model on a button; its list, the one the model for new chats is picked
/// from with its search, offers the chat's model first.
fn picker(
    ws: &Workspace,
    tier: ModelTier,
    state: &TierState,
    cx: &mut Context<Workspace>,
) -> impl IntoElement {
    let label = state.chosen.clone().unwrap_or_else(|| SAME.to_owned());
    let current = state.chosen.clone().unwrap_or_default();
    let picker = Picker::Tier(tier);
    let query = models_query(ws, cx);
    let top = same_matches(&query)
        .then(|| first_row("model-tier-same", SAME, state.chosen.is_none(), cx).into_any_element());
    let button = Button::new(SharedString::from(format!("tier-{}", tier.name())))
        .fit(Height::Form)
        .outline()
        .label(label)
        .dropdown_caret(true)
        .tooltip(format!("The {} subagent model", tier.name()))
        .when(state.missing, |button| button.icon(IconName::TriangleAlert))
        .on_press(
            "settings.model_tier",
            cx.listener(move |ws, _, window, cx| {
                let chosen = ws.status.model_tiers.get(tier).chosen.clone();
                ws.toggle_models_list(picker, chosen.as_deref(), window, cx);
            }),
        );
    div()
        .relative()
        .max_w_full()
        .child(button)
        .children(super::default_model::models_list(
            ws, picker, &current, top, cx,
        ))
}

/// Whether "Same as the chat" stays in the list under the search.
pub fn same_matches(query: &str) -> bool {
    SAME.to_lowercase().contains(query)
}

/// The row above the providers in a list that may name no model, picking `None`: a
/// tier's, where the subagent answers on the model of the chat that asks, or a scheduled
/// task's.
pub fn first_row(
    id: &'static str,
    label: &'static str,
    chosen: bool,
    cx: &mut Context<Workspace>,
) -> Stateful<Div> {
    let accent = cx.theme().primary;
    widgets::row(id, chosen, cx)
        .role(Role::Button)
        .aria_label(label)
        .when(chosen, |row| row.aria_description("Selected model"))
        .h(px(size::ROW))
        .flex_none()
        .child(div().flex_1().min_w_0().truncate().child(label))
        .when(chosen, |row| {
            row.child(widgets::icon(IconName::Check, accent))
        })
        .on_press(
            "settings.model_tier_same",
            cx.listener(|ws, _, window, cx| {
                ws.leave_models_search(window, cx);
                ws.choose_listed_model(None, cx);
            }),
        )
}

impl Workspace {
    /// Saves a tier's model, `None` for the chat's; the status the core sends after
    /// shows it.
    pub fn set_model_tier(
        &mut self,
        tier: ModelTier,
        model: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.core.call(
            cx,
            move |client| async move { client.settings().model_tier(tier, model.as_deref()).await },
            |ws, result, cx| {
                if let Err(error) = result {
                    ws.fail(error, cx);
                }
            },
        );
    }
}
