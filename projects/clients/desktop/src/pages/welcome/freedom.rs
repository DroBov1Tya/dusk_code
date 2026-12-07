//! The freedom page: how much the agent does on its own, as one choice of three. A
//! preset sets the whole group of safety settings at once and its card says exactly
//! which; the most open one stands beside the others, described as plainly. Customize
//! unfolds the settings themselves. Nothing is picked for the user: the card marked at
//! first is the one today's settings already are.

use crate::ui::Reported;
use dusk_protocol::{
    client::Switch as CoreSwitch,
    config::{Preset, PresetSettings, SettingRow},
};
use gpui_kit::{
    component::{ActiveTheme, Icon, IconName, Sizable, switch::Switch},
    prelude::FluentBuilder,
    *,
};

use super::access::{self, Place};
use crate::{
    pages::settings::{line, list},
    ui::{
        Type,
        controls::{Mark, mark},
        widgets::{self, Focusable},
    },
    workspace::Workspace,
};

/// The group as it stands now, and whether a plugin confines commands. The
/// defaults stand in until the settings come.
fn current(ws: &Workspace) -> (PresetSettings, bool) {
    let settings = PresetSettings {
        approvals: ws.status.approvals,
        hide_keys: ws.status.hide_keys,
        record_changes: ws.settings.as_ref().is_none_or(|s| s.record_changes),
    };
    let sandbox = ws.settings.as_ref().is_none_or(|settings| settings.sandbox);
    (settings, sandbox)
}

pub fn render(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    let muted = cx.theme().muted_foreground;
    let (now, sandbox) = current(ws);
    let chosen = Preset::matching(now, sandbox);
    let heading = div()
        .flex()
        .flex_col()
        .gap_1()
        .child(div().title().child("How much freedom?"))
        .child(div().body().text_color(muted).child(
            "One choice sets how new chats work. It is your machine and your call; \
             every option is a fine one.",
        ));
    let cards = Preset::ALL.map(|preset| card(preset, sandbox, chosen == Some(preset), cx));
    let open = ws.welcome.customize;
    let custom = chosen.is_none();
    let toggle = div()
        .id("welcome-customize")
        .flex()
        .flex_row()
        .items_center()
        .gap_1()
        .small()
        .text_color(muted)
        .cursor_pointer()
        .hover(|link| link.opacity(0.8))
        .child(match custom {
            true => "Custom: the settings below match no preset",
            false => "Customize...",
        })
        .child(
            Icon::new(match open {
                true => IconName::ChevronUp,
                false => IconName::ChevronDown,
            })
            .small(),
        )
        .on_press(
            "welcome.customize",
            cx.listener(|ws, _, _, cx| {
                ws.welcome.customize = !ws.welcome.customize;
                cx.notify();
            }),
        );
    div()
        .flex()
        .flex_col()
        .gap_4()
        .child(heading)
        .child(list(cards, cx))
        .child(toggle)
        .when(open, |page| {
            page.child(widgets::unfold(
                "welcome-customize-body",
                single(ws, now, cx),
            ))
        })
        .child(div().small().text_color(muted).child(
            "Change it any time in Settings, under Safety, or for one chat with the \
             access button in the message box.",
        ))
}

/// A preset to pick: the ring, its name, what working with it is like, and each
/// setting it sets with the value it gets.
fn card(preset: Preset, sandbox: bool, on: bool, cx: &mut Context<Workspace>) -> Div {
    let theme = cx.theme();
    let (muted, hover) = (theme.muted_foreground, theme.list_hover);
    let sets = preset
        .settings(sandbox)
        .lines()
        .map(|(name, value)| format!("{name}: {value}"))
        .join("  ·  ");
    let text = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .gap_0p5()
        .child(div().body().child(preset.title()))
        .child(div().small().text_color(muted).child(preset.about()))
        .child(div().meta().text_color(muted.opacity(0.8)).child(sets));
    let row = div()
        .id(SharedString::from(format!("welcome-preset-{preset:?}")))
        .flex()
        .flex_row()
        .items_start()
        .gap_3()
        .px_4()
        .py_3()
        .cursor_pointer()
        .hover(move |row| row.bg(hover))
        .focusable_row(cx)
        .child(div().pt_0p5().child(mark(Mark::Radio, on, cx)))
        .child(text)
        .when(!on, |row| {
            row.on_press(
                "welcome.preset",
                cx.listener(move |ws, _, _, cx| ws.choose_preset(preset, cx)),
            )
        });
    div().child(row)
}

/// The settings a preset sets, one by one: the four approval modes and the two switches.
fn single(ws: &Workspace, now: PresetSettings, cx: &mut Context<Workspace>) -> Div {
    let switch = |row: SettingRow, on: bool, switch: CoreSwitch, cx: &mut Context<Workspace>| {
        line(row.label(), row.hint(), cx).child(
            Switch::new(SharedString::from(format!("welcome-{}", row.label())))
                .checked(on)
                .on_click(cx.listener(move |ws, on: &bool, _, cx| {
                    crate::ui::reported::report("welcome.switch", cx);
                    ws.switch(switch.clone(), *on, cx)
                })),
        )
    };
    let switches = [
        switch(
            SettingRow::HideKeys,
            now.hide_keys,
            CoreSwitch::HideKeys,
            cx,
        ),
        switch(
            SettingRow::RecordChanges,
            now.record_changes,
            CoreSwitch::RecordChanges,
            cx,
        ),
    ];
    div()
        .flex()
        .flex_col()
        .gap_3()
        .child(list(access::choices(ws, Place::Welcome, cx), cx))
        .child(list(switches, cx))
}

impl Workspace {
    /// Saves a preset: the core sets its whole group in one write.
    fn choose_preset(&mut self, preset: Preset, cx: &mut Context<Self>) {
        self.core.call(
            cx,
            move |client| async move { client.settings().preset(preset).await },
            |ws, result, cx| match result {
                Ok(()) => ws.load_settings(cx),
                Err(error) => ws.fail(error, cx),
            },
        );
    }
}
