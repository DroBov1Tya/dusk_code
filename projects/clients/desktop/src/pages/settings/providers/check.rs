//! What a check of a provider found, as a line to show.

use crate::ui::Type;
use dusk_protocol::{client::connect::failure_headline, model::ProviderStatus};
use gpui_kit::{component::ActiveTheme, *};

#[derive(Clone)]
pub enum Check {
    Running,
    /// The provider answered, with this to say; or it did not, with this reason.
    Done(Result<String, Failed>),
}

/// Why a check failed: a plain line for the kind of failure, when the core could tell it,
/// and the core's own words.
#[derive(Clone)]
pub struct Failed {
    headline: Option<&'static str>,
    said: String,
}

impl Check {
    pub fn of(status: &ProviderStatus) -> Self {
        Self::Done(match &status.models {
            Ok(models) => {
                let count = crate::ui::widgets::count(models.len(), "model");
                Ok(match &status.balance {
                    Some(Ok(balance)) => format!("{count} \u{00B7} {}", balance.text()),
                    _ => count,
                })
            }
            Err(error) => Err(Failed {
                headline: failure_headline(status.failure),
                said: error.clone(),
            }),
        })
    }

    pub fn failed(error: &anyhow::Error) -> Self {
        Self::said(format!("{error:#}"))
    }

    /// A failure in the client's own words.
    pub fn said(said: impl Into<String>) -> Self {
        Self::Done(Err(Failed {
            headline: None,
            said: said.into(),
        }))
    }

    /// The dot and the words of the result, in the color that says how it went; a
    /// failure's headline first, the core's words quieter under it.
    pub fn line(&self, connected_word: &str, cx: &App) -> Div {
        let theme = cx.theme();
        let (color, text, detail) = match self {
            Self::Running => (theme.warning, "Checking...".to_owned(), None),
            Self::Done(Ok(found)) => (theme.success, format!("{connected_word}: {found}"), None),
            Self::Done(Err(Failed {
                headline: Some(headline),
                said,
            })) => (theme.danger, (*headline).to_owned(), Some(said.clone())),
            Self::Done(Err(Failed { said, .. })) => (theme.danger, said.clone(), None),
        };
        let muted = theme.muted_foreground;
        div()
            .flex()
            .flex_row()
            .items_start()
            .gap_2()
            .small()
            .child(
                div()
                    .mt(px(6.))
                    .size(px(8.))
                    .flex_none()
                    .rounded_full()
                    .bg(color),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .child(div().text_color(color).child(text))
                    .children(detail.map(|detail| div().meta().text_color(muted).child(detail))),
            )
    }
}
