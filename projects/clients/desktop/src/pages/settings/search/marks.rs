//! A settings row under its shared name: a dot when it differs from the default, a reset
//! that comes up on hover, and the light a search hit leaves on it. The page's own reset
//! sits beside its title and asks once before it acts.

use crate::ui::Reported;
use dusk_protocol::config::SettingRow;
use gpui_kit::{
    component::{
        ActiveTheme,
        button::{Button, ButtonVariants},
    },
    prelude::FluentBuilder,
    *,
};

use super::super::SettingsPage;
use crate::ui::controls::{Fit, Height};
use crate::{ui::Type, workspace::Workspace};

/// Whether the row's value differs from the default, as the core last said.
pub fn changed(ws: &Workspace, row: SettingRow) -> bool {
    let (Some(settings), Some(key)) = (ws.settings.as_ref(), row.key()) else {
        return false;
    };
    settings.changed.iter().any(|changed| changed == key)
}

/// The row's name with the dot of a changed value, and its line under it.
pub fn names(ws: &Workspace, row: SettingRow, hint: &str, cx: &App) -> Div {
    let theme = cx.theme();
    let dot = changed(ws, row).then(|| {
        div()
            .id(SharedString::from(format!("changed-{row:?}")))
            .size(px(6.))
            .rounded_full()
            .bg(theme.primary)
            .tooltip(|window, cx| {
                gpui_kit::component::tooltip::Tooltip::new("Changed from the default")
                    .build(window, cx)
            })
    });
    div()
        .flex()
        .flex_col()
        .gap_0p5()
        .min_w_0()
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .child(div().body().child(row.label()))
                .children(dot),
        )
        .when(!hint.is_empty(), |names| {
            names.child(
                div()
                    .small()
                    .text_color(theme.muted_foreground)
                    .child(hint.to_owned()),
            )
        })
}

/// The row's reset, seen while the pointer is over the row; none while it holds the default.
pub fn reset(ws: &Workspace, row: SettingRow, cx: &mut Context<Workspace>) -> Option<Div> {
    let key = row.key().filter(|_| changed(ws, row))?;
    let group = group(row);
    Some(
        div()
            .flex_none()
            .opacity(0.)
            .group_hover(group, |button| button.opacity(1.))
            .child(
                Button::new(SharedString::from(format!("reset-{row:?}")))
                    .fit(Height::Compact)
                    .ghost()
                    .label("Reset")
                    .tooltip("Back to the default")
                    .on_press(
                        "settings.reset",
                        cx.listener(move |ws, _, _, cx| {
                            ws.reset_settings(vec![key.to_owned()], cx)
                        }),
                    ),
            ),
    )
}

/// Lights the row a search opened and lets the page scroll to it; the group lets its
/// reset come up on hover.
pub fn mark(ws: &Workspace, row: SettingRow, line: Div, cx: &App) -> Div {
    let lit = ws.settings_find.focus == Some(row);
    let accent = cx.theme().primary;
    line.group(group(row)).when(lit, |line| {
        // An empty mark at the row's top, so the controls added after still go in the
        // row itself.
        line.relative().bg(accent.opacity(0.08)).child(
            div()
                .id("settings-lit")
                .absolute()
                .top_0()
                .left_0()
                .size_0()
                .anchor_scroll(Some(ws.settings_find.anchor.clone())),
        )
    })
}

fn group(row: SettingRow) -> SharedString {
    SharedString::from(format!("setting-{row:?}"))
}

/// A setting row as `super::super::line` draws one, under the row's shared name and line.
pub fn setting(ws: &Workspace, row: SettingRow, cx: &mut Context<Workspace>) -> Div {
    setting_hinted(ws, row, row.hint(), cx)
}

/// As `setting`, with a line that says more than the shared one, such as the value now.
pub fn setting_hinted(
    ws: &Workspace,
    row: SettingRow,
    hint: &str,
    cx: &mut Context<Workspace>,
) -> Div {
    let line = div()
        .flex()
        .flex_row()
        .items_center()
        .gap_4()
        .min_h(px(56.))
        .px_4()
        .py_2p5()
        .child(names(ws, row, hint, cx).flex_1())
        .children(reset(ws, row, cx));
    mark(ws, row, line, cx)
}

/// The page's reset beside its title, while a row on it differs from the default. The
/// first click asks; the second removes the keys from the settings file.
pub fn page_reset(ws: &Workspace, page: SettingsPage, cx: &mut Context<Workspace>) -> Option<Div> {
    let changed: Vec<String> = SettingRow::page_keys(page)
        .into_iter()
        .filter(|key| {
            ws.settings
                .as_ref()
                .is_some_and(|settings| settings.changed.contains(key))
        })
        .collect();
    if changed.is_empty() {
        return None;
    }
    let muted = cx.theme().muted_foreground;
    let asking = ws.settings_find.confirm == Some(page);
    let body = div().flex().flex_row().items_center().gap_2().flex_none();
    Some(if asking {
        let count = match changed.len() {
            1 => "1 setting".to_owned(),
            count => format!("{count} settings"),
        };
        body.child(
            div()
                .small()
                .text_color(muted)
                .child(format!("Reset {count} to the default?")),
        )
        .child(
            Button::new("page-reset-cancel")
                .fit(Height::Form)
                .ghost()
                .label("Cancel")
                .on_press(
                    "settings.reset_page_cancel",
                    cx.listener(|ws, _, _, cx| {
                        ws.settings_find.confirm = None;
                        cx.notify();
                    }),
                ),
        )
        .child(
            Button::new("page-reset-confirm")
                .fit(Height::Form)
                .danger()
                .label("Reset")
                .on_press(
                    "settings.reset_page_confirm",
                    cx.listener(move |ws, _, _, cx| {
                        ws.settings_find.confirm = None;
                        ws.reset_settings(changed.clone(), cx);
                    }),
                ),
        )
    } else {
        body.child(
            Button::new("page-reset")
                .fit(Height::Form)
                .ghost()
                .label("Reset page")
                .tooltip("Every changed setting on this page back to its default")
                .on_press(
                    "settings.reset_page",
                    cx.listener(move |ws, _, _, cx| {
                        ws.settings_find.confirm = Some(page);
                        cx.notify();
                    }),
                ),
        )
    })
}

impl Workspace {
    pub fn reset_settings(&mut self, keys: Vec<String>, cx: &mut Context<Self>) {
        self.core.call(
            cx,
            move |client| async move { client.settings().reset(keys).await },
            |ws, result, cx| match result {
                Ok(()) => ws.load_settings(cx),
                Err(error) => ws.fail(error, cx),
            },
        );
    }
}
