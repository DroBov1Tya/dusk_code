//! The effort, at the foot of the models: how hard the model thinks. The level's name
//! stands large over the model's, and under them the slider with a mark for each level
//! the model tells apart. Off and the provider's own default are no marks: each has a
//! small button in a corner.

use crate::ui::Reported;
use dusk_protocol::model::Effort;
use gpui_kit::{
    component::{
        ActiveTheme, IconName, Selectable, Sizable,
        button::{Button, ButtonVariants},
    },
    *,
};

use super::slider;
use crate::pages::chat::model_bar::picker_hint;
use crate::{
    ui::{Type, widgets},
    workspace::Workspace,
};

/// Every level the settings offer for new chats, default first; a model takes a level it
/// does not know as the nearest it does.
pub const EFFORTS: &[&str] = &["default", "off", "low", "medium", "high", "xhigh", "max"];

/// An effort picked here and not yet told back by the core: shown meanwhile, so the thumb
/// does not go back to the old level and then out again.
pub struct EffortPick {
    thread: Option<String>,
    picked: Option<Effort>,
    /// The effort the chat had when it was picked: once the core tells another, the pick
    /// has been answered, or overtaken.
    from: Option<Effort>,
}

/// A level's name as the menu writes it; none is the provider's own default.
pub fn title(effort: Option<Effort>) -> &'static str {
    match effort {
        None => "Default",
        Some(Effort::Off) => "Off",
        Some(Effort::Low) => "Low",
        Some(Effort::Medium) => "Medium",
        Some(Effort::High) => "High",
        Some(Effort::Xhigh) => "Extra high",
        Some(Effort::Max) => "Max",
        Some(Effort::Ultra) => "Ultra",
    }
}

/// The mark the thumb stands on for `effort`: its own, or the nearest for a level the
/// model does not mark; none for Off and the default, which are no marks.
pub fn mark(effort: Option<Effort>, levels: &[Effort]) -> Option<usize> {
    let effort = effort
        .filter(|effort| *effort != Effort::Off)?
        .nearest(levels)?;
    levels.iter().position(|level| *level == effort)
}

pub fn render(ws: &Workspace, width: f32, window: &mut Window, cx: &mut Context<Workspace>) -> Div {
    let (accent, hint) = (cx.theme().primary, picker_hint(cx));
    let levels = ws.effort_levels();
    let set = ws.shown_effort();
    // While the thumb is held the name is the level under it.
    let live = ws.held_effort(levels).map(Some).unwrap_or(set);
    let model = ws.chat_model().unwrap_or_default();
    let model = model.rsplit('/').next().unwrap_or_default().to_owned();
    let corner = |id: &'static str, icon: IconName, tip: &'static str, level: Option<Effort>| {
        Button::new(id)
            .ghost()
            .small()
            .icon(icon)
            .selected(set == level)
            .tooltip(tip)
            .on_press(
                "composer.pick_effort",
                cx.listener(move |ws, _, _, cx| ws.pick_effort(level, cx)),
            )
    };
    let head = div()
        .flex()
        .flex_row()
        .items_start()
        .child(corner(
            "effort-off",
            IconName::Ban,
            "Off: answer without thinking",
            Some(Effort::Off),
        ))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .items_center()
                .child(
                    div()
                        .title()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(match live {
                            None | Some(Effort::Off) => hint,
                            Some(_) => accent,
                        })
                        .child(title(live)),
                )
                .child(
                    div()
                        .max_w_full()
                        .truncate()
                        .small()
                        .text_color(hint)
                        .child(if model.is_empty() {
                            "No model chosen yet".to_owned()
                        } else {
                            model
                        }),
                ),
        )
        .child(corner(
            "effort-default",
            IconName::Undo,
            "Default: leave the effort to the model",
            None,
        ));
    let body = if levels.len() < 2 {
        widgets::muted("This model takes no level of effort", cx).into_any_element()
    } else {
        slider::render(ws, levels, mark(set, levels), width, window, cx).into_any_element()
    };
    div()
        .flex()
        .flex_col()
        .gap_2()
        .px_1()
        .pt_1()
        .pb_1()
        .child(head)
        .child(body)
}

impl Workspace {
    /// The levels the shown chat's model tells apart, for the slider's marks: by the kind
    /// of its provider once the providers are listed, every level before that.
    pub(super) fn effort_levels(&self) -> &'static [Effort] {
        let model = self.chat_model().unwrap_or_default();
        let Some((provider, id)) = model.split_once('/') else {
            return &Effort::LEVELS;
        };
        match self.providers.iter().find(|listed| listed.name == provider) {
            Some(listed) => Effort::levels(listed.kind, id),
            None => &Effort::LEVELS,
        }
    }

    /// The effort to show: the one just picked here until the core tells its own.
    pub fn shown_effort(&self) -> Option<Effort> {
        let told = self.chat_effort();
        match &self.effort_pick {
            Some(pick) if pick.thread == self.shown && pick.from == told => pick.picked,
            _ => told,
        }
    }

    /// Sets the effort from the menu, which stays open: it is shown at once and the core
    /// is told.
    pub(super) fn pick_effort(&mut self, level: Option<Effort>, cx: &mut Context<Self>) {
        let from = self.chat_effort();
        if self.shown_effort() == level {
            return;
        }
        self.effort_pick = (from != level).then(|| EffortPick {
            thread: self.shown.clone(),
            picked: level,
            from,
        });
        self.choose_effort(level.map_or("default", Effort::name), cx);
    }
}

#[cfg(test)]
mod tests {
    use super::{Effort, mark, title};

    #[test]
    fn the_thumb_stands_on_the_level_or_the_nearest_the_model_marks() {
        use Effort::{High, Low, Max, Medium, Off, Xhigh};
        let all = Effort::LEVELS;
        assert_eq!(mark(Some(Low), &all), Some(0));
        assert_eq!(mark(Some(Max), &all), Some(4));
        // A level above the model's last mark stands on the last one.
        assert_eq!(mark(Some(Xhigh), &[Low, Medium, High]), Some(2));
        // Off and the default are no marks: the thumb is not shown.
        assert_eq!(mark(Some(Off), &all), None);
        assert_eq!(mark(None, &all), None);
        assert_eq!(mark(Some(High), &[]), None);
    }

    #[test]
    fn no_level_is_named_minimal() {
        for effort in Effort::ALL {
            assert_ne!(title(Some(effort)).to_lowercase(), "minimal");
        }
        assert!(!super::EFFORTS.contains(&"minimal"));
    }
}
