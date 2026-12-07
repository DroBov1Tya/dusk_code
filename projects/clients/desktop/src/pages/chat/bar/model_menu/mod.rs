//! The menu over the model bar, opened by the model's own name under the message box:
//! the models to choose from (`more`: the favourites, each provider's, and the `custom`
//! section at the end) and, fixed at its foot, the effort (`efforts`, with its `slider`).
//! The keys that work while it is open live apart (`keys`).

mod efforts;
mod keys;
mod more;
mod slider;

pub use efforts::{EFFORTS, EffortPick};
pub use more::{all_models, models_query};
pub use slider::Drag as EffortDrag;

use crate::ui::Reported;
use dusk_protocol::config::ProviderKind;
use gpui_kit::{
    component::{
        ActiveTheme, IconName, Sizable,
        button::{Button, ButtonVariants},
        tooltip::Tooltip,
    },
    prelude::FluentBuilder,
    *,
};

use super::model_bar::{picker_hint, picker_panel};
use crate::{
    ui::{Type, brand, icons, motion, widgets},
    workspace::{Picker, Workspace},
};

/// How many models of the provider in use the menu gives a digit key.
pub const FIRST: usize = 6;
const WIDTH: f32 = 344.;
pub const ROW: f32 = 36.;
/// The room the menu's own rows take around the list: its heading, the search, the line
/// over the effort and the effort itself.
const AROUND: f32 = 2. * ROW + 126.;

pub fn render(
    ws: &Workspace,
    shown: &motion::Shown<Picker>,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) -> Div {
    let viewport = window.viewport_size();
    let current = ws.chat_model().unwrap_or_default();
    let max_height = (viewport.height.as_f32() - 165.).clamp(300., 640.);
    let chat_width = ws.chat_width(window, cx);
    let composer_width = chat_width.min(super::super::composer::WIDTH);
    let rem = window.rem_size().as_f32();
    // Account for the centered composer and the padding, Send and optional
    // Agents button to the right of the Models anchor.
    let agents = if ws.shown_chat().is_some_and(|chat| !chat.agents.is_empty()) {
        super::super::composer::AGENTS_BUTTON + rem * 0.5
    } else {
        0.
    };
    let reach = (chat_width + composer_width) / 2. - rem * 4.5 - agents - 10.;
    let width = reach.clamp(240., WIDTH);
    // The panel's padding and the effort's own stand between its edge and the slider.
    let inner = width - rem - 10.;
    let popup = picker_panel(cx)
        .id("model-menu")
        .occlude()
        .w(px(width))
        .child(models_heading(ws, cx))
        .child(more::search(ws))
        .child(more::list(ws, &current, None, true, cx).max_h(px(max_height - AROUND)))
        .child(separator(cx))
        .child(efforts::render(ws, inner, window, cx));
    div().absolute().bottom(px(36.)).right_0().child(
        anchored()
            .anchor(Anchor::BottomRight)
            .snap_to_window_with_margin(Edges::all(px(8.)))
            .child(shown.dress(
                // Closed and leaving, it hears no click: one beside it is not its own.
                popup.when(!shown.leaving, |popup| {
                    popup.on_mouse_down_out(cx.listener(|ws, _, window, cx| {
                        ws.picker = None;
                        ws.picker_closed = Some(std::time::Instant::now());
                        // Typing goes on in the message, not in the hidden search.
                        ws.leave_models_search_after_click(window, cx);
                        cx.notify();
                    }))
                }),
                motion::RISE,
            )),
    )
}

pub fn catalog_status(ws: &Workspace) -> &'static str {
    if ws.models_loading {
        "Loading the models..."
    } else {
        "No providers are available"
    }
}

fn models_heading(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    // The way to a new provider from where a model is chosen: the settings' own card.
    let connect = Button::new("models-connect")
        .ghost()
        .small()
        .icon(IconName::Settings)
        .tooltip("Connect a provider")
        .on_press(
            "composer.connect_provider",
            cx.listener(|ws, _, _, cx| {
                ws.picker = None;
                ws.modal = Some(crate::modal::Modal::ConnectProvider);
                cx.notify();
            }),
        );
    div()
        .flex()
        .items_center()
        .gap_1()
        .pl_3()
        .pr_1()
        .h(px(ROW))
        .child(
            div()
                .body()
                .font_weight(FontWeight::SEMIBOLD)
                .flex_1()
                .child("Models"),
        )
        .child(more::refresh(ws, cx))
        .child(connect)
}

/// A model's row: the maker's mark, the name, the digit that picks it, its star and the
/// check of the chosen one. `section` tells the favourites' row of a model from its
/// provider's, which the same list may show both; `note` is a quiet word after the name,
/// the provider's on a favourite.
#[allow(clippy::too_many_arguments)]
pub fn model_row(
    section: &'static str,
    name: &str,
    label: &str,
    current: &str,
    key: Option<usize>,
    kind: Option<ProviderKind>,
    starred: bool,
    note: Option<&str>,
    cx: &mut Context<Workspace>,
) -> Stateful<Div> {
    let (muted, foreground) = (picker_hint(cx), cx.theme().foreground);
    let accent = cx.theme().primary;
    let chosen = name == current;
    let target = name.to_owned();
    let tooltip = target.clone();
    let group = SharedString::from(format!("{section}-row-{name}"));
    // The star shows on a favourite, and on any row under the pointer. It is a button of
    // its own: the row under it is not chosen.
    let star = {
        let favorite = target.clone();
        div()
            .flex_none()
            .when(!starred, |star| {
                star.opacity(0.)
                    .group_hover(group.clone(), |star| star.opacity(1.))
            })
            .child(
                Button::new(SharedString::from(format!("{section}-star-{name}")))
                    .ghost()
                    .xsmall()
                    .icon(
                        icons::filled("icons/star.svg", starred).text_color(if starred {
                            accent
                        } else {
                            muted
                        }),
                    )
                    .tooltip(if starred {
                        "Remove from favorites"
                    } else {
                        "Add to favorites"
                    })
                    .on_press(
                        "composer.favorite_model",
                        cx.listener(move |ws, _, _, cx| {
                            cx.stop_propagation();
                            ws.toggle_favorite(&favorite, cx);
                        }),
                    ),
            )
    };
    widgets::row(SharedString::from(format!("{section}-{name}")), chosen, cx)
        .group(group)
        .role(Role::Button)
        .aria_label(target.clone())
        .when(chosen, |row| row.aria_description("Selected model"))
        .h(px(ROW))
        .flex_none()
        .tooltip(move |window, cx| Tooltip::new(tooltip.clone()).build(window, cx))
        .child(widgets::icon(brand::model(name, kind), foreground))
        .child(div().flex_1().min_w_0().truncate().child(label.to_owned()))
        .children(note.map(|note| {
            div()
                .max_w(relative(0.4))
                .truncate()
                .small()
                .text_color(muted)
                .child(note.to_owned())
        }))
        .when(!chosen && key.is_some(), |row| {
            row.child(
                div()
                    .meta()
                    .text_color(muted)
                    .px_1p5()
                    .rounded_sm()
                    .bg(cx.theme().background)
                    .child(key.unwrap_or_default().to_string()),
            )
        })
        .child(star)
        .when(chosen, |row| {
            row.child(widgets::icon(IconName::Check, accent))
        })
        .on_press(
            "composer.pick_model",
            cx.listener(move |ws, _, window, cx| {
                ws.leave_models_search(window, cx);
                ws.choose_listed_model(Some(target.clone()), cx);
            }),
        )
}

fn separator(cx: &App) -> Div {
    div()
        .h(px(1.))
        .flex_none()
        .mx_2()
        .my_1()
        .bg(cx.theme().border)
}

impl Workspace {
    /// Opens the models over the model bar as the model's name does, or closes them: the
    /// provider in use unfolded, the search empty and taking the keys.
    pub(crate) fn toggle_models(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let current = self.chat_model();
        self.effort_drag = None;
        self.toggle_models_list(Picker::Model, current.as_deref(), window, cx);
        // Closed, the hidden search gives the keys back to the message.
        if self.picker.is_none() {
            self.leave_models_search_after_click(window, cx);
        }
    }
}
