//! Keys and clicks of the provider parts of /model and /connect: one provider's models to
//! hide or show, checking a provider, a new key for a saved one, and checking the form.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use dusk_protocol::client::{Command, Secret};

use crate::app::{
    Action, App, ModelList, Panel,
    panels::{ModelRow, step},
    providers::{ProviderAsk, Reconnect},
};

impl App {
    /// The keys the provider parts take before the panel's own; `None` leaves the key to
    /// them.
    pub(super) fn providers_key(&mut self, key: KeyEvent) -> Option<Action> {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let alt = key.modifiers.contains(KeyModifiers::ALT);
        match &mut self.panel {
            // Asks the server of the form for its models; nothing is saved.
            Some(Panel::Connect(form)) if form.preset.is_some() => {
                if !(ctrl && key.code == KeyCode::Char('k')) {
                    return None;
                }
                Some(match form.target() {
                    Ok(ask) => Action::Provider(ask),
                    Err((why, field)) => {
                        form.error = Some(why.into());
                        form.selected = field;
                        Action::None
                    }
                })
            }
            Some(Panel::Models(list)) if list.view.reconnect.is_some() => {
                Some(reconnect_key(list, key, ctrl || alt))
            }
            Some(Panel::Models(list)) if list.view.models_of.is_some() => {
                Some(switches_key(list, key, ctrl || alt))
            }
            Some(Panel::Models(list)) if list.filter.is_none() && list.providers.is_some() => {
                list_key(list, key)
            }
            _ => None,
        }
    }

    /// A pasted key goes into the key box, as one line; the filters take it too.
    pub(super) fn models_paste(&mut self, text: &str) -> Action {
        let Some(Panel::Models(list)) = &mut self.panel else {
            return Action::None;
        };
        let single_line: String = text.chars().filter(|c| !c.is_control()).collect();
        if let Some(entry) = &mut list.view.reconnect {
            entry.input.insert(&single_line);
            entry.error = None;
        } else if let Some(filter) = list
            .view
            .models_of
            .as_mut()
            .and_then(|open| open.filter.as_mut())
        {
            filter.push_str(&single_line);
        } else if let Some(filter) = &mut list.filter {
            filter.push_str(&single_line);
        }
        Action::None
    }

    /// Clicks and the wheel over the model list.
    pub(super) fn models_mouse(&mut self, mouse: MouseEvent) -> Action {
        let Some(Panel::Models(list)) = &mut self.panel else {
            return Action::None;
        };
        if list.view.reconnect.is_some() {
            return Action::None;
        }
        let switches = list.view.models_of.is_some();
        let count = match switches {
            true => list.switches().len(),
            false => list.rows().len(),
        };
        let hit = list.view.hit(mouse.column, mouse.row);
        let selected = match &mut list.view.models_of {
            Some(open) => &mut open.selected,
            None => &mut list.selected,
        };
        match mouse.kind {
            MouseEventKind::ScrollDown | MouseEventKind::ScrollUp => {
                step(selected, count, mouse.kind == MouseEventKind::ScrollDown);
                Action::None
            }
            MouseEventKind::Down(MouseButton::Left) => {
                let Some(index) = hit else {
                    return Action::None;
                };
                let again = *selected == index;
                *selected = index;
                list.removing = None;
                if switches {
                    return toggle(list);
                }
                match list.rows().get(index).cloned() {
                    Some(ModelRow::Model { name, .. }) => Action::Command(Command::Model {
                        name: Some(name),
                        thread_id: None,
                    }),
                    Some(ModelRow::Provider(provider)) if again => {
                        open_or_check(list, &provider).unwrap_or(Action::None)
                    }
                    _ => Action::None,
                }
            }
            _ => Action::None,
        }
    }
}

/// The main list: Enter or Right opens a provider's models, `x` checks it, `n` reconnects
/// it with a new key.
fn list_key(list: &mut ModelList, key: KeyEvent) -> Option<Action> {
    let row = list.rows().get(list.selected).cloned();
    match key.code {
        KeyCode::Enter | KeyCode::Right => match row {
            Some(ModelRow::Provider(provider)) => open_or_check(list, &provider),
            _ => None,
        },
        KeyCode::Char('x') => {
            let provider = list.selected_provider()?;
            list.removing = None;
            Some(Action::Provider(ProviderAsk::Check(provider)))
        }
        KeyCode::Char('n') => {
            let provider = list.selected_provider()?;
            list.removing = None;
            list.view.reconnect = Some(Reconnect::new(provider));
            Some(Action::None)
        }
        _ => None,
    }
}

/// Opens a provider's models; one with none listed is checked again instead, and one that
/// is off is left to the list's own keys.
fn open_or_check(list: &mut ModelList, provider: &str) -> Option<Action> {
    let enabled = list.status(provider)?.enabled;
    if !enabled {
        return None;
    }
    if list.open_models(provider) {
        return Some(Action::None);
    }
    Some(Action::Provider(ProviderAsk::Check(provider.to_owned())))
}

/// The masked key box under a provider.
fn reconnect_key(list: &mut ModelList, key: KeyEvent, modified: bool) -> Action {
    let Some(entry) = &mut list.view.reconnect else {
        return Action::None;
    };
    match key.code {
        KeyCode::Esc => list.view.reconnect = None,
        KeyCode::Enter => {
            // The key leaves the box as it is sent: one that fails is typed again rather
            // than kept in state next to the error.
            let typed = std::mem::take(&mut entry.input).text;
            let typed = typed.trim();
            return Action::Provider(ProviderAsk::Reconnect {
                name: entry.provider.clone(),
                api_key: (!typed.is_empty()).then(|| Secret(typed.to_owned())),
            });
        }
        KeyCode::Char(c) if !modified => {
            entry.input.insert(c.encode_utf8(&mut [0; 4]));
            entry.error = None;
        }
        KeyCode::Backspace => entry.input.backspace(),
        KeyCode::Delete => entry.input.delete(),
        KeyCode::Left => entry.input.left(),
        KeyCode::Right => entry.input.right(),
        KeyCode::Home => entry.input.home(),
        KeyCode::End => entry.input.end(),
        _ => {}
    }
    Action::None
}

/// One provider's models with their switches: Enter or Space flips one, `a` shows and `h`
/// hides all those listed, `/` narrows the list.
fn switches_key(list: &mut ModelList, key: KeyEvent, modified: bool) -> Action {
    let count = list.switches().len();
    let Some(open) = &mut list.view.models_of else {
        return Action::None;
    };
    if let Some(filter) = &mut open.filter {
        match key.code {
            KeyCode::Esc if filter.is_empty() => open.filter = None,
            KeyCode::Esc => filter.clear(),
            KeyCode::Up | KeyCode::Down => {
                step(&mut open.selected, count, key.code == KeyCode::Down);
                return Action::None;
            }
            KeyCode::Enter => return toggle(list),
            KeyCode::Char(typed) if !modified => filter.push(typed),
            KeyCode::Backspace => {
                filter.pop();
            }
            _ => return Action::None,
        }
        open.selected = 0;
        return Action::None;
    }
    let down = matches!(key.code, KeyCode::Down | KeyCode::Char('j'));
    let up = matches!(key.code, KeyCode::Up | KeyCode::Char('k'));
    match key.code {
        _ if up || down => step(&mut open.selected, count, down),
        KeyCode::Enter | KeyCode::Char(' ') => return toggle(list),
        KeyCode::Char('a') => return all(list, false),
        KeyCode::Char('h') => return all(list, true),
        KeyCode::Char('/') => {
            open.filter = Some(String::new());
            open.selected = 0;
        }
        KeyCode::Esc | KeyCode::Left => list.close_models(),
        _ => {}
    }
    Action::None
}

/// Flips the selected model between shown and hidden.
fn toggle(list: &ModelList) -> Action {
    let Some(open) = &list.view.models_of else {
        return Action::None;
    };
    let Some(model) = list
        .switches()
        .get(open.selected)
        .map(|model| model.id.clone())
    else {
        return Action::None;
    };
    let hidden = list
        .status(&open.provider)
        .is_some_and(|status| status.is_hidden(&model));
    Action::Provider(ProviderAsk::ModelsHidden {
        provider: open.provider.clone(),
        models: vec![model],
        hidden: !hidden,
    })
}

/// Shows or hides every model the list shows now.
fn all(list: &ModelList, hidden: bool) -> Action {
    let Some(open) = &list.view.models_of else {
        return Action::None;
    };
    let models: Vec<String> = list
        .switches()
        .iter()
        .map(|model| model.id.clone())
        .collect();
    if models.is_empty() {
        return Action::None;
    }
    Action::Provider(ProviderAsk::ModelsHidden {
        provider: open.provider.clone(),
        models,
        hidden,
    })
}

#[cfg(test)]
mod tests {
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    use dusk_protocol::model::{Model, ProviderStatus};

    use crate::app::{
        Action, App, Connection, ModelList, Panel, providers::ProviderAsk, tabs::tests::app,
    };

    fn provider() -> ProviderStatus {
        let model = |id: &str| Model {
            id: id.into(),
            context_window: None,
            max_output: None,
        };
        ProviderStatus {
            name: "or".into(),
            kind: Default::default(),
            models: Ok(vec![model("qwen-max"), model("glm")]),
            balance: None,
            limits: None,
            enabled: true,
            failure: None,
            hidden: vec!["glm".into()],
        }
    }

    fn press(app: &mut App, code: KeyCode) -> Action {
        app.panel_key(KeyEvent::from(code))
    }

    /// Enter on a provider opens its models with their switches, hidden ones too; Enter
    /// flips the selected one, `/` narrows the list, `h` hides what it shows, Escape goes
    /// back to the provider's row.
    #[test]
    fn a_provider_row_opens_its_models_to_hide_or_show() {
        let mut app = app();
        app.panel = Some(Panel::Models(ModelList::checked(None, vec![provider()])));
        assert!(matches!(press(&mut app, KeyCode::Enter), Action::None));
        press(&mut app, KeyCode::Down);
        let Action::Provider(ask) = press(&mut app, KeyCode::Enter) else {
            panic!("no switch");
        };
        assert_eq!(
            ask,
            ProviderAsk::ModelsHidden {
                provider: "or".into(),
                models: vec!["glm".into()],
                hidden: false,
            }
        );
        press(&mut app, KeyCode::Char('/'));
        for typed in "max".chars() {
            press(&mut app, KeyCode::Char(typed));
        }
        press(&mut app, KeyCode::Esc);
        // The filter's text is cleared first; once empty, Escape stops filtering.
        press(&mut app, KeyCode::Esc);
        let Action::Provider(ask) = press(&mut app, KeyCode::Char('h')) else {
            panic!("no hide");
        };
        assert!(
            matches!(ask, ProviderAsk::ModelsHidden { models, hidden: true, .. } if models.len() == 2)
        );
        press(&mut app, KeyCode::Esc);
        let Some(Panel::Models(list)) = &app.panel else {
            panic!("the list closed");
        };
        assert!(list.view.models_of.is_none());
        assert_eq!(list.selected, 0);
    }

    /// `x` checks the provider under the cursor; `n` opens a key box whose Enter
    /// reconnects it, an empty box keeping the saved key.
    #[test]
    fn a_provider_is_checked_and_reconnected_from_its_row() {
        let mut app = app();
        app.panel = Some(Panel::Models(ModelList::checked(None, vec![provider()])));
        assert!(matches!(
            press(&mut app, KeyCode::Char('x')),
            Action::Provider(ProviderAsk::Check(name)) if name == "or"
        ));
        press(&mut app, KeyCode::Char('n'));
        assert!(matches!(
            press(&mut app, KeyCode::Enter),
            Action::Provider(ProviderAsk::Reconnect { api_key: None, .. })
        ));
        for typed in "sk-new".chars() {
            press(&mut app, KeyCode::Char(typed));
        }
        assert!(matches!(
            press(&mut app, KeyCode::Enter),
            Action::Provider(ProviderAsk::Reconnect { name, api_key: Some(key) }) if name == "or" && key.0 == "sk-new"
        ));
        let Some(Panel::Models(list)) = &app.panel else {
            panic!("the list closed");
        };
        let entry = list
            .view
            .reconnect
            .as_ref()
            .expect("the key box stays open");
        assert!(entry.input.text.is_empty(), "the sent key is not kept");
        press(&mut app, KeyCode::Esc);
        let Some(Panel::Models(list)) = &app.panel else {
            panic!("the list closed");
        };
        assert!(list.view.reconnect.is_none());
    }

    /// Ctrl+K checks the form without saving; a missing key is said in the form instead.
    #[test]
    fn the_connect_form_is_checked_before_it_is_saved() {
        let mut app = app();
        let mut form = Connection::default();
        form.pick(form.preset_at(2).expect("Anthropic"));
        app.panel = Some(Panel::Connect(form));
        let check = KeyEvent::new(KeyCode::Char('k'), KeyModifiers::CONTROL);
        assert!(matches!(app.panel_key(check), Action::None));
        let Some(Panel::Connect(form)) = &mut app.panel else {
            panic!("the form closed");
        };
        assert_eq!(
            form.error.as_deref(),
            Some("This provider needs an API key")
        );
        form.fields[2].insert("sk-test");
        assert!(matches!(
            app.panel_key(check),
            Action::Provider(ProviderAsk::CheckForm { api_key: Some(key), .. }) if key.0 == "sk-test"
        ));
    }
}
