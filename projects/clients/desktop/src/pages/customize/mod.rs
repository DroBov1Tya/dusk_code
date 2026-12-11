//! The Customize page, in the middle column: connectors (the MCP servers), skills,
//! plugins, tools and the agents' graph, each a tab, with one search over the open tab. The core saves
//! every switch; this page only asks.

mod card;
mod graph;
mod mcp;
pub mod plugins;
mod skills;
mod tools;

use crate::ui::Reported;
use crate::ui::elevation::{Elevation, Level};
use dusk_protocol::client::{Answer, Command, Switch as CoreSwitch};
use gpui_kit::{
    component::{ActiveTheme, button::Button, input::Input, switch::Switch},
    prelude::FluentBuilder,
    *,
};

use crate::{
    ui::{
        Type,
        controls::{Fit, Height},
        widgets,
    },
    workspace::Workspace,
};
use plugins::Scope;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Shelf {
    Connectors,
    Skills,
    Plugins,
    Tools,
    Agents,
}

impl Shelf {
    /// The Workshop the shelf has; Tools has none, since the store lists no tools.
    pub fn scope(self) -> Option<Scope> {
        match self {
            Self::Connectors => Some(Scope::Connectors),
            Self::Skills => Some(Scope::Skills),
            Self::Plugins => Some(Scope::Plugins),
            Self::Agents => Some(Scope::Agents),
            Self::Tools => None,
        }
    }

    /// The shelf whose Workshop `scope` is.
    pub fn of(scope: Scope) -> Self {
        match scope {
            Scope::Connectors => Self::Connectors,
            Scope::Skills => Self::Skills,
            Scope::Plugins => Self::Plugins,
            Scope::Agents => Self::Agents,
        }
    }
}

pub fn render(
    ws: &mut Workspace,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) -> Stateful<Div> {
    let Some(settings) = ws.settings.clone() else {
        return div()
            .id("customize")
            .child(widgets::muted("Loading...", cx));
    };
    ws.ensure_store(cx);
    // The Skills shelf groups by pack; the Workshop reads them otherwise.
    if ws.shelf == Shelf::Skills && ws.workshop.packs.is_none() && !ws.workshop.packs_asked {
        ws.workshop.packs_asked = true;
        ws.load_packs(cx);
    }
    let counts = [
        (Shelf::Connectors, "Connectors", settings.mcp.len()),
        (Shelf::Skills, "Skills", settings.skills.len()),
        (
            Shelf::Plugins,
            "Plugins",
            ws.status
                .plugins
                .iter()
                .filter(|plugin| plugin.supports(dusk_protocol::plugin::Client::Gui))
                .count(),
        ),
        (Shelf::Tools, "Tools", settings.tools.len()),
        (Shelf::Agents, "Agents", 0),
    ];
    // The shelves as one segmented control: one of them is always chosen.
    let mut tabs = segments(cx);
    for (shelf, label, count) in counts {
        tabs = tabs.child(
            segment(label, label, count, ws.shelf == shelf, cx).on_press(
                "customize.shelf",
                cx.listener(move |ws, _, _, cx| {
                    ws.shelf = shelf;
                    if shelf == Shelf::Skills {
                        ws.load_packs(cx);
                    }
                    cx.notify();
                }),
            ),
        );
    }
    let query = ws.shelf_search.read(cx).value().trim().to_lowercase();
    let scope = ws.shelf.scope();
    // The Workshop is a page of its own: its title row with the way back to Installed,
    // then its toolbar, search included, and its sections.
    if let Some(scope) = ws.discovering() {
        return div()
            .id("customize")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&ws.shelf_scroll)
            .child(
                div()
                    .px_8()
                    .py_8()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(plugins::workshop::switch(ws, scope, cx))
                    .child(plugins::workshop::render(ws, &query, window, cx)),
            );
    }
    let mut body = match ws.shelf {
        Shelf::Connectors => mcp::render(&settings, &ws.mcp_restarting, &query, cx),
        Shelf::Skills => skills::installed(ws, &settings, &query, cx),
        Shelf::Plugins => plugins::installed(ws, &query, cx),
        Shelf::Tools => tools::render(&settings, &query, cx),
        Shelf::Agents => graph::render(ws, &settings.agents, cx),
    };
    // Every shelf with a Workshop has its switch over what it shows.
    if let Some(scope) = scope {
        body = div()
            .flex()
            .flex_col()
            .gap_4()
            .child(plugins::workshop::switch(ws, scope, cx))
            .child(body);
    }
    div()
        .id("customize")
        .size_full()
        .overflow_y_scroll()
        .track_scroll(&ws.shelf_scroll)
        .child(
            div()
                .px_8()
                .py_8()
                .flex()
                .flex_col()
                .child(crate::ui::page_title(
                    "Customize",
                    "What the agents can reach: servers, skills, plugins, tools and other agents.",
                    cx,
                ))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap_3()
                        .pb_4()
                        .child(tabs)
                        .child(div().flex_1())
                        // The agents' graph has nothing to search.
                        .when(ws.shelf != Shelf::Agents, |row| {
                            row.child(
                                div()
                                    .w(px(280.))
                                    .child(Input::new(&ws.shelf_search).fit(Height::Form)),
                            )
                        }),
                )
                .child(body),
        )
}

/// The frame of a segmented control: its segments side by side on the muted surface.
pub fn segments(cx: &App) -> Div {
    div()
        .flex()
        .flex_row()
        .flex_wrap()
        .gap_0p5()
        .p_0p5()
        .rounded(px(crate::ui::radius::M))
        .bg(cx.theme().muted)
}

/// One segment: its label and, when there is one, its count; raised while chosen. The
/// caller adds the click.
pub fn segment(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    count: usize,
    active: bool,
    cx: &App,
) -> Stateful<Div> {
    let theme = cx.theme();
    let (foreground, muted, raised) = (theme.foreground, theme.muted_foreground, theme.accent);
    div()
        .id(ElementId::Name(id.into()))
        .flex()
        .flex_row()
        .items_baseline()
        .gap_1p5()
        .px_3()
        .py_1()
        .rounded(px(crate::ui::radius::S))
        .cursor_pointer()
        .small()
        .font_weight(FontWeight::MEDIUM)
        .when(active, |tab| tab.bg(raised))
        .text_color(if active { foreground } else { muted })
        .child(label.into())
        .when_some((count > 0).then_some(count), |tab, count| {
            tab.child(div().meta().text_color(muted).child(count.to_string()))
        })
}

/// The button of an empty search: it clears the page's search box.
fn clear_search(id: &'static str, cx: &mut Context<Workspace>) -> Button {
    crate::ui::action(id, "Clear the search").on_press(
        "customize.clear_search",
        cx.listener(|ws, _, window, cx| {
            ws.shelf_search
                .update(cx, |search, cx| search.set_value("", window, cx));
            cx.notify();
        }),
    )
}

/// One card of rows, as wide as the Workshop's grid at most.
fn grid(cx: &App) -> Div {
    div()
        .flex()
        .flex_col()
        .max_w(px(1184.))
        .p_1()
        .rounded(px(crate::ui::radius::L))
        .elevation(Level::Raised, cx)
}

fn matches(query: &str, texts: &[&str]) -> bool {
    query.is_empty() || texts.iter().any(|text| text.to_lowercase().contains(query))
}

fn toggle(id: String, on: bool, switch: CoreSwitch, cx: &mut Context<Workspace>) -> Switch {
    Switch::new(SharedString::from(id))
        .checked(on)
        .on_click(cx.listener(move |ws, on: &bool, _, cx| {
            crate::ui::reported::report("customize.switch", cx);
            ws.switch(switch.clone(), *on, cx)
        }))
}

impl Workspace {
    pub fn load_settings(&mut self, cx: &mut Context<Self>) {
        self.core.call(
            cx,
            |client| async move { client.command(Command::Settings).await },
            |ws, result, cx| match result {
                Ok(Answer::Settings(settings)) => {
                    ws.settings = Some(*settings);
                    ws.follow_compact_percent(cx);
                    // The packs change with the skills: a folder added by hand, a store
                    // install or a switch.
                    if ws.shelf == Shelf::Skills {
                        ws.load_packs(cx);
                    }
                    cx.notify();
                }
                Ok(_) => ws.fail(anyhow::anyhow!("the core gave no settings"), cx),
                Err(error) => ws.fail(error, cx),
            },
        );
        cx.notify();
    }

    pub fn switch(&mut self, switch: CoreSwitch, on: bool, cx: &mut Context<Self>) {
        self.core.call(
            cx,
            move |client| async move { client.settings().switch(switch, on).await },
            |ws, result, cx| match result {
                Ok(()) => ws.load_settings(cx),
                Err(error) => ws.fail(error, cx),
            },
        );
    }
}
