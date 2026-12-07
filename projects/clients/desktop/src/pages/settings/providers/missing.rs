//! Saved providers whose kind no plugin that is on brings: a notice for each plugin they
//! wait for, with the way to it in the Workshop.

use crate::ui::Reported;
use gpui_kit::{
    component::{ActiveTheme, Icon, IconName, button::Button},
    *,
};

use dusk_protocol::plugin::Scope;

use crate::{
    ui::{
        Type,
        controls::{Fit, Height},
    },
    workspace::{Center, Workspace},
};

/// The notices, or nothing while no provider waits.
pub fn render(ws: &Workspace, cx: &mut Context<Workspace>) -> Option<Div> {
    let missing = &ws.status.missing_plugins;
    if missing.is_empty() {
        return None;
    }
    let theme = cx.theme();
    let (warning, muted) = (theme.warning, theme.muted_foreground);
    let mut column = div().flex().flex_col().gap_2();
    for (index, entry) in missing.iter().enumerate() {
        let plugin = entry.plugin.clone();
        let waiting = match entry.providers.len() {
            1 => format!("Saved and waiting: {}", entry.providers[0]),
            _ => format!("Saved and waiting: {}", entry.providers.join(", ")),
        };
        column = column.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_3()
                .px_3()
                .py_2p5()
                .rounded_lg()
                .border_1()
                .border_color(warning.opacity(0.5))
                .bg(warning.opacity(0.08))
                .child(
                    Icon::new(IconName::TriangleAlert)
                        .text_color(warning)
                        .flex_none(),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .child(div().small().child(entry.notice.clone()))
                        .child(div().meta().text_color(muted).truncate().child(waiting)),
                )
                .child(
                    Button::new(("provider-missing", index))
                        .fit(Height::Form)
                        .outline()
                        .label("Open in the Workshop")
                        .on_press(
                            "settings.provider_workshop",
                            cx.listener(move |ws, _, window, cx| {
                                ws.open_in_workshop(plugin.as_deref(), window, cx)
                            }),
                        ),
                ),
        );
    }
    Some(column)
}

impl Workspace {
    /// The Workshop's plugins, at `plugin`'s listing when the store has it, else searched
    /// for its name; with no plugin, the Workshop's plugins as they are.
    pub fn open_in_workshop(
        &mut self,
        plugin: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_modal(cx);
        self.center = Center::Customize;
        self.discover(Scope::Plugins, cx);
        let Some(plugin) = plugin else {
            cx.notify();
            return;
        };
        let listing = self
            .workshop
            .listings
            .iter()
            .flatten()
            .find(|listing| listing.name == plugin)
            .cloned();
        match listing {
            Some(listing) => self.open_listing(&listing, window, cx),
            None => {
                let name = plugin.to_owned();
                self.shelf_search
                    .update(cx, |search, cx| search.set_value(name, window, cx));
            }
        }
        cx.notify();
    }
}
