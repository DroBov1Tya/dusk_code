//! The middle column: the shown chat's transcript with its pins' drawer on top, the cards
//! that wait for the user, the composer and the bar under it.

pub mod activity;
pub mod audio;
pub mod away;
mod bar;
pub mod composer;
pub mod dictation;
pub mod dock;
mod fireflies;
mod markdown;
pub mod messages;
mod navigation;
pub mod timing;
pub mod transcript;
mod waiting;
mod welcome;
pub mod working;

use crate::ui::Reported;
pub use bar::access_menu;
pub use bar::{mode_menu, model_menu};
use bar::{model_bar, parts, ring};
use composer::commands;
use markdown::media;
pub use markdown::{code, keys, links, pull_link};
pub use navigation::pins;
use navigation::{glide, navigator};
use waiting::approval;
pub use waiting::{proposal, queue};

use gpui_kit::{
    component::{
        ActiveTheme, IconName, Sizable,
        button::{Button, ButtonVariants},
    },
    prelude::FluentBuilder,
    *,
};

use crate::{
    ui::{Type, motion},
    workspace::Workspace,
};

pub use glide::Glide;

pub fn render(
    ws: &mut Workspace,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) -> Stateful<Div> {
    glide::step(ws, window, cx);
    composer::show_draft(ws, window, cx);
    composer::show_suggestion(ws, window, cx);
    code::show(ws.shown.as_ref(), cx);
    let theme = cx.theme();
    let danger = theme.danger;
    // The words can be selected, so the banner goes away from its own button, not from
    // a click anywhere on it, which a drag to select would end with. It fades in and
    // settles, and fades where it stands once put away.
    let notice = motion::linger(
        "chat-notice",
        ws.notice.clone(),
        (motion::OPEN, motion::CLOSE),
        window,
        cx,
    )
    .map(|shown| {
        let text = shown.value.clone();
        let permission = dusk_protocol::system::PermissionKind::named_in(&text).is_some();
        let banner = div()
            .mx_4()
            .mt_2()
            .pl_3()
            .pr_1()
            .py_1()
            .flex()
            .items_start()
            .gap_2()
            .rounded(px(crate::ui::radius::S))
            .meta()
            .text_color(danger)
            .bg(danger.opacity(0.1))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .py_1()
                    .child(gpui_kit::base::SelectableText::new("notice-text", text)),
            )
            .when(permission, |notice| {
                notice.child(
                    div()
                        .py_0p5()
                        .child(open_permissions("notice-permissions", cx)),
                )
            })
            .child(
                Button::new("notice-close")
                    .ghost()
                    .xsmall()
                    .icon(IconName::Close)
                    .tooltip("Dismiss")
                    .on_press(
                        "chat.dismiss_notice",
                        cx.listener(|ws, _, _, cx| {
                            ws.notice = None;
                            cx.notify();
                        }),
                    ),
            );
        shown.dress(div().child(banner), motion::RISE)
    });
    let body = if ws.shown.is_some() {
        messages::render(ws, window, cx).into_any_element()
    } else {
        welcome::render(ws, cx).into_any_element()
    };
    // The navigator's list is the shown chat's: it does not stay open over another.
    if ws.sent_messages().len() < 2 {
        ws.navigator_open = false;
    }
    div()
        .id("chat-page")
        .size_full()
        .flex()
        .flex_col()
        // Files and pictures dragged in from outside go with the next message.
        .drag_over::<ExternalPaths>(|style, _, _, cx| style.bg(cx.theme().primary.opacity(0.06)))
        .on_drop(cx.listener(|ws, paths: &ExternalPaths, _, cx| {
            ws.attachments.extend(paths.paths().iter().cloned());
            cx.notify();
        }))
        .children(notice)
        .children(crate::pages::schedules::report::render(ws, cx))
        .children(pins::handle(ws, cx))
        .child(
            // The transcript runs on under the top of what stands below it, so its text
            // fades out behind the box instead of ending at an edge of its own.
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .mb(px(-UNDER))
                .overflow_hidden()
                .child(motion::enter(
                    div().size_full().child(body),
                    ws.history.entered_at,
                    window,
                    cx,
                ))
                // The text fades into the page as it scrolls down under the box, instead
                // of being cut at the transcript's foot.
                .child(foot_fade(cx))
                .children(top_fade(
                    "chat-top-fade",
                    ws.list_is_shown_chat().then_some(&ws.list),
                    window,
                    cx,
                ))
                .children(fireflies::render(ws, cx))
                .children(to_bottom(ws, window, cx))
                .children(pins::drawer(ws, cx)),
        )
        .child(
            // Drawn over the transcript's foot. The text under it takes no pointer, but
            // the wheel still scrolls it.
            div()
                .flex()
                .flex_col()
                .block_mouse_except_scroll()
                // An archived chat is read: its plan, goal and requests take no answer,
                // and the bar that restores it stands where the message box was.
                .when(!ws.reads_archived(), |page| {
                    // A strip that comes fades in and settles, as a fold opens.
                    page.children(
                        dock::plan_strip(ws, window, cx)
                            .map(|strip| crate::ui::widgets::unfold("plan-strip-in", strip)),
                    )
                    .children(
                        dock::goal_strip(ws, cx)
                            .map(|strip| crate::ui::widgets::unfold("goal-strip-in", strip)),
                    )
                    // The ended team's one question, asked where the user reads its end.
                    .children(crate::pages::team::delivery_strip(ws, cx).map(composer::dock_lane))
                    .child(composer::dock_lane(approval::render(ws, window, cx)))
                })
                .child(match crate::pages::archive::restore_bar(ws, cx) {
                    Some(bar) => bar.into_any_element(),
                    None => composer::render(ws, window, cx).into_any_element(),
                })
                .child(div().h(px(12.))),
        )
}

/// How far the transcript reaches under what stands below it: the room above the box and
/// its rounded corners, with a little to spare. The last row stands above it.
pub(crate) const UNDER: f32 = 24.;
/// How tall the fade is, from nothing at the top of what stands below the transcript: so
/// the text reads down to there and is gone by the middle of the box's corners. Under it
/// the page's colour stands solid to the transcript's foot.
const FADE: f32 = 14.;

/// The fade at the transcript's foot, under what stands below it.
fn foot_fade(cx: &App) -> Div {
    let background = cx.theme().background;
    div()
        .absolute()
        .left_0()
        .right_0()
        .bottom_0()
        .h(px(UNDER))
        .flex()
        .flex_col()
        .child(div().h(px(FADE)).bg(linear_gradient(
            0.,
            linear_color_stop(background, 0.),
            linear_color_stop(background.opacity(0.), 1.),
        )))
        .child(div().flex_1().bg(background))
}

/// How tall the fade at the top of the transcript is.
const TOP_FADE: f32 = 14.;

/// The mirror of the foot's fade: text scrolled up past the transcript's top dissolves
/// into the page's colour instead of being cut at a hard line. It is there only while
/// something is scrolled above, fades in and out as the top is left and reached, and
/// takes no pointer, so the wheel and clicks pass through. The chat's transcript and a
/// subagent's chat share it; it starts under whatever stands pinned above the list.
pub fn top_fade(
    id: &'static str,
    list: Option<&ListState>,
    window: &mut Window,
    cx: &mut App,
) -> Option<Div> {
    let scrolled = list.is_some_and(|list| list.scroll_px_offset_for_scrollbar().y < px(-1.));
    let shown = motion::toward(id, f32::from(scrolled), motion::OPEN, window, cx);
    if shown <= 0. {
        return None;
    }
    let background = cx.theme().background;
    Some(
        div()
            .absolute()
            .left_0()
            .right_0()
            .top_0()
            .h(px(TOP_FADE))
            .bg(linear_gradient(
                180.,
                linear_color_stop(background.opacity(shown), 0.),
                linear_color_stop(background.opacity(0.), 1.),
            )),
    )
}

/// A round button over the composer while the chat is scrolled up: one click goes
/// to the newest message and follows the chat again. It fades in and out.
fn to_bottom(ws: &Workspace, window: &mut Window, cx: &mut Context<Workspace>) -> Option<Div> {
    // The list keeps the last chat's rows while a new chat or one being opened is shown.
    let far = ws.list_is_shown_chat() && far_from_end(&ws.list);
    let shown = motion::linger(
        "to-bottom",
        far.then_some(()),
        (motion::OPEN, motion::CLOSE),
        window,
        cx,
    )?;
    let button = end_button("to-bottom", cx.listener(|ws, _, _, cx| ws.glide_to_end(cx)))
        // Over the box, not under it: the transcript runs on under the box's top.
        .bottom(px(12. + UNDER));
    Some(shown.dress(button, motion::RISE))
}

/// The round button at the foot of a list that is read well above its end, and nothing
/// while it is read near it. The chat's transcript and a subagent's chat share it.
pub fn to_end_button(
    id: &'static str,
    list: &ListState,
    to_end: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Option<Div> {
    far_from_end(list).then(|| end_button(id, to_end))
}

/// Whether a list is read well above its end.
fn far_from_end(list: &ListState) -> bool {
    const SHOWN_PAST: f32 = 240.;
    let max = list.max_offset_for_scrollbar().y;
    let scrolled = -list.scroll_px_offset_for_scrollbar().y;
    max - scrolled >= px(SHOWN_PAST)
}

fn end_button(
    id: &'static str,
    to_end: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    div()
        .absolute()
        .bottom(px(12.))
        .left_0()
        .right_0()
        .flex()
        .justify_center()
        .child(
            Button::new(id)
                .rounded(gpui_kit::component::button::ButtonRounded::Size(px(999.)))
                .icon(IconName::ArrowDown)
                .tooltip("To the newest message")
                .on_press("chat.to_end", to_end),
        )
}

/// The way to the Permissions page, beside an error that names a missing permission.
pub fn open_permissions(id: impl Into<ElementId>, cx: &mut Context<Workspace>) -> Button {
    Button::new(id)
        .outline()
        .xsmall()
        .label("Open Permissions")
        .on_press(
            "chat.open_permissions",
            cx.listener(|ws, _, _, cx| {
                cx.stop_propagation();
                ws.notice = None;
                ws.open_permissions(cx);
            }),
        )
}
