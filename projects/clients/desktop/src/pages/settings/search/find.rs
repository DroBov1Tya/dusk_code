//! The search over the settings menu: the pages and rows whose name or line holds what is
//! typed, from the protocol's list, and the row a hit opened, lit and scrolled to.

use crate::ui::Reported;
use dusk_protocol::config::{SearchHit, SettingRow, search};
use gpui_kit::{
    component::{
        ActiveTheme, IconName,
        input::{Input, InputEvent, InputState},
    },
    *,
};

use super::super::SettingsPage;
use crate::{
    ui::{
        Type,
        controls::{Fit, Height},
        widgets,
    },
    workspace::Workspace,
};

pub struct SettingsFind {
    pub query: Entity<InputState>,
    /// The row a hit opened, lit until another page is opened.
    pub focus: Option<SettingRow>,
    /// The page's scroll, and the place of the lit row in it.
    pub scroll: ScrollHandle,
    pub anchor: ScrollAnchor,
    /// The lit row is scrolled to once it has been drawn.
    pending: bool,
    /// The page whose reset waits for a second click.
    pub confirm: Option<SettingsPage>,
}

impl SettingsFind {
    pub fn new(window: &mut Window, cx: &mut Context<Workspace>) -> Self {
        let query = cx.new(|cx| InputState::new(window, cx).placeholder("Search settings"));
        cx.subscribe_in(&query, window, |ws, _, event: &InputEvent, window, cx| {
            if let InputEvent::PressEnter { .. } = event
                && let Some(hit) = hits(ws, cx).first().copied()
            {
                ws.open_hit(hit, window, cx);
            }
            cx.notify();
        })
        .detach();
        let scroll = ScrollHandle::new();
        Self {
            query,
            focus: None,
            anchor: ScrollAnchor::for_handle(scroll.clone()),
            scroll,
            pending: false,
            confirm: None,
        }
    }

    /// Scrolls to the lit row on the next frame, once this one has placed it.
    pub fn settle(&mut self, window: &mut Window, cx: &mut App) {
        if std::mem::take(&mut self.pending) {
            self.anchor.scroll_to(window, cx);
        }
    }
}

/// The hits on what this app shows.
pub fn hits(ws: &Workspace, cx: &App) -> Vec<SearchHit> {
    let query = ws.settings_find.query.read(cx).value().to_string();
    search(&query)
        .into_iter()
        .filter(|hit| super::super::listed(ws, hit.page()))
        .collect()
}

/// The search field, and under it the hits while something is typed; `None` under the
/// field leaves the menu as it is.
pub fn field(ws: &Workspace, cx: &mut Context<Workspace>) -> (Div, Option<Div>) {
    let field = div().px_1().pb_2().child(
        Input::new(&ws.settings_find.query)
            .fit(Height::Form)
            .cleanable(true)
            .prefix(widgets::icon(IconName::Search, cx.theme().muted_foreground)),
    );
    let typed = !ws.settings_find.query.read(cx).value().trim().is_empty();
    if !typed {
        return (field, None);
    }
    let found = hits(ws, cx);
    let (muted, hover) = (cx.theme().muted_foreground, cx.theme().list_hover);
    let mut list = div().flex().flex_col().gap_1();
    if found.is_empty() {
        list = list.child(
            div()
                .px_2()
                .small()
                .text_color(muted)
                .child("Nothing found"),
        );
    }
    for (index, hit) in found.into_iter().enumerate() {
        let place = match hit {
            SearchHit::Page(page) => page.group().label(),
            SearchHit::Row(row) => row.page().label(),
        };
        // A row as `widgets::row`, but as tall as its two lines.
        let item = div()
            .id(SharedString::from(format!("settings-hit-{index}")))
            .mx_1()
            .px_2()
            .py_1p5()
            .rounded(px(crate::ui::radius::M))
            .cursor_pointer()
            .hover(move |row| row.bg(hover))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .min_w_0()
                    .child(div().truncate().child(hit.label()))
                    .child(div().meta().text_color(muted).child(place)),
            )
            .on_press(
                "settings.search_result",
                cx.listener(move |ws, _, window, cx| ws.open_hit(hit, window, cx)),
            );
        list = list.child(item);
    }
    (field, Some(list))
}

impl Workspace {
    /// Opens the page of a hit; a row on it is lit and scrolled to.
    pub fn open_hit(&mut self, hit: SearchHit, _window: &mut Window, cx: &mut Context<Self>) {
        let page = hit.page();
        if self.settings_page != page {
            self.settings_page = page;
            self.load_page(page, cx);
        }
        let find = &mut self.settings_find;
        find.confirm = None;
        find.focus = match hit {
            SearchHit::Row(row) => Some(row),
            SearchHit::Page(_) => None,
        };
        find.pending = find.focus.is_some();
        if find.focus.is_none() {
            find.scroll.set_offset(point(px(0.), px(0.)));
        }
        cx.notify();
    }
}
