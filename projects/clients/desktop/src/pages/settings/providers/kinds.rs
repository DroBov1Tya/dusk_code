//! The kinds of provider as tiles, the first step of connecting one: Custom, the known
//! providers, the kinds the plugins that are on bring, and the way to more in the Workshop.

use crate::ui::Reported;
use dusk_protocol::{
    client::connect::{ConnectKind, Needs},
    config::{ProviderKind, ProviderType},
};
use gpui_kit::{
    component::{ActiveTheme, Icon, IconName},
    *,
};

use crate::{ui::Type, workspace::Workspace};

/// The mark of a kind: the brand's when the desktop has one, a globe for a custom server.
pub fn mark(kind: &ConnectKind) -> Icon {
    match kind.kind {
        ProviderType::Builtin(ProviderKind::OpenAiCompatible) => IconName::Globe.into(),
        _ => crate::ui::brand::provider(&kind.id(), None),
    }
}

/// One tile: the mark, the title and a line under it.
fn tile(
    id: impl Into<ElementId>,
    icon: Icon,
    title: String,
    about: String,
    cx: &App,
) -> Stateful<Div> {
    let theme = cx.theme();
    let (muted, border, hover) = (theme.muted_foreground, theme.border, theme.list_hover);
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(title.clone())
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .min_w_0()
        .px_3()
        .py_2p5()
        .rounded_lg()
        .border_1()
        .border_color(border)
        .cursor_pointer()
        .hover(move |tile| tile.bg(hover))
        .child(
            div()
                .flex_none()
                .size(px(32.))
                .flex()
                .items_center()
                .justify_center()
                .rounded_md()
                .bg(theme.background)
                .child(icon.size(px(18.)).text_color(theme.foreground)),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .min_w_0()
                .child(
                    div()
                        .body()
                        .font_weight(FontWeight::MEDIUM)
                        .truncate()
                        .child(title),
                )
                .child(div().meta().text_color(muted).truncate().child(about)),
        )
}

pub fn render(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    let mut grid = div().grid().grid_cols(2).gap_2();
    for (index, kind) in ConnectKind::all(&ws.status.plugin_kinds)
        .into_iter()
        .enumerate()
    {
        let about = match (kind.needs, kind.about.is_empty()) {
            (_, false) => kind.about.clone(),
            (Needs::SignIn, true) => "Sign in with your account".to_owned(),
            _ => "With an API key".to_owned(),
        };
        let picked = kind.kind.clone();
        grid = grid.child(
            tile(
                ("provider-kind", index),
                mark(&kind),
                kind.title.clone(),
                about,
                cx,
            )
            .on_press(
                "settings.provider_kind",
                cx.listener(move |ws, _, window, cx| {
                    ws.pick_provider_kind(Some(picked.clone()), window, cx)
                }),
            ),
        );
    }
    grid.child(
        tile(
            "provider-kind-workshop",
            Icon::default().path(crate::ui::icons::STORE),
            "More in the Workshop".to_owned(),
            "Plugins bring more providers".to_owned(),
            cx,
        )
        .on_press(
            "settings.provider_workshop",
            cx.listener(|ws, _, window, cx| ws.open_in_workshop(None, window, cx)),
        ),
    )
}

impl Workspace {
    /// Shows the fields of `kind`, or the tiles again; what was typed for another kind
    /// goes.
    pub(super) fn pick_provider_kind(
        &mut self,
        kind: Option<ProviderType>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let page = &mut self.providers_page;
        page.kind = kind;
        page.form_check = None;
        page.first_model = None;
        page.checked = None;
        page.connected = None;
        for field in [&page.name, &page.url, &page.key] {
            field.update(cx, |field, cx| field.set_value("", window, cx));
        }
        let first = match page.kind {
            Some(ProviderType::Builtin(ProviderKind::OpenAiCompatible)) => Some(&page.url),
            Some(_) => Some(&page.key),
            None => None,
        };
        if let Some(first) = first {
            first.update(cx, |field, cx| field.focus(window, cx));
        }
        cx.notify();
    }
}
