//! A provider's usage windows drawn small: a word, a thin bar and the share for each, so
//! they sit on one line beside a balance.

use dusk_protocol::model::{PlanWindow, RateLimits, WARN_PERCENT, reset_words};
use gpui_kit::{component::ActiveTheme, *};

use crate::ui::Type;

/// A window's bar color: the accent, amber from `WARN_PERCENT` on, red once used up.
pub fn fill(percent: u8, cx: &App) -> Hsla {
    let theme = cx.theme();
    match percent {
        100.. => theme.danger,
        p if p >= WARN_PERCENT => theme.warning,
        _ => theme.primary,
    }
}

/// The empty part of a bar, as the rings draw theirs.
fn track(cx: &App) -> Hsla {
    cx.theme().muted_foreground.opacity(0.3)
}

/// "5h ▬▬ 62% · resets in 2h 10m" for every window, wrapping when the line is short;
/// none without a window.
pub fn strip(limits: &RateLimits, cx: &App) -> Option<Div> {
    (!limits.plan.is_empty()).then(|| {
        div()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap_x_4()
            .gap_y_1()
            .children(limits.plan.iter().map(|window| item(window, cx)))
    })
}

fn item(window: &PlanWindow, cx: &App) -> Stateful<Div> {
    let theme = cx.theme();
    let percent = window.used_percent.min(100);
    let color = fill(percent, cx);
    let mut said = window.name();
    if let Some(amount) = window.amount_text() {
        said.push_str(&format!(": {amount}"));
    }
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_1p5()
        .small()
        .text_color(theme.muted_foreground)
        .child(window.short())
        .child(
            div()
                .w(px(40.))
                .h(px(3.))
                .rounded_full()
                .bg(track(cx))
                .child(
                    div()
                        .h_full()
                        .w(relative(window.fraction()))
                        .rounded_full()
                        .bg(color),
                ),
        )
        .child(
            div()
                .text_color(if window.is_warning() {
                    color
                } else {
                    theme.foreground
                })
                .child(format!("{percent}%")),
        )
        .children(
            window
                .resets_in
                .map(|seconds| format!("\u{00B7} resets in {}", reset_words(seconds))),
        )
        .id(SharedString::from(format!("usage-{}", window.short())))
        .tooltip(move |gpui_window, cx| {
            gpui_kit::component::tooltip::Tooltip::new(said.clone()).build(gpui_window, cx)
        })
}
