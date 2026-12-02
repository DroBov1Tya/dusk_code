//! Keys of /projects: the list, the form that adds or edits a project with its
//! variables, `x` and `u` that archive and restore one, and the `y` that deletes one.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::folders::edit_line;
use crate::app::{
    Action, App, FormField, Panel, ProjectAction, ProjectForm, ProjectsView, panels::step,
};

impl App {
    pub(super) fn projects_key(&mut self, key: KeyEvent) -> Action {
        let Some(Panel::Projects(view)) = &mut self.panel else {
            return Action::None;
        };
        // Deleting waits for `y`; any other key keeps the project.
        if let Some((id, _)) = view.removing.take() {
            return match key.code {
                KeyCode::Char('y') => Action::Project(ProjectAction::Remove(id)),
                _ => Action::None,
            };
        }
        if view.form.is_some() {
            return form_key(view, key);
        }
        // A first `x` on a project at work asks; only a second one right after archives.
        if key.code != KeyCode::Char('x') {
            view.archiving = None;
        }
        view.note = None;
        // An archived project restores or is deleted; nothing else is done in it.
        if let Some(project) = view.chosen_archived() {
            let id = project.id.clone();
            let down = matches!(key.code, KeyCode::Down | KeyCode::Char('j'));
            let up = matches!(key.code, KeyCode::Up | KeyCode::Char('k'));
            match key.code {
                _ if up || down => {
                    let rows = view.rows();
                    step(&mut view.selected, rows, down);
                }
                KeyCode::Char('u') | KeyCode::Enter => {
                    return Action::Project(ProjectAction::Unarchive(id));
                }
                KeyCode::Char('d') => return Action::Project(ProjectAction::AskRemove(id)),
                KeyCode::Char('r') => return Action::Project(ProjectAction::Open),
                KeyCode::Esc => self.panel = None,
                _ => {}
            }
            return Action::None;
        }
        let id = view.chosen().map(|project| project.id.clone());
        let down = matches!(key.code, KeyCode::Down | KeyCode::Char('j'));
        let up = matches!(key.code, KeyCode::Up | KeyCode::Char('k'));
        let act = |action: fn(String) -> ProjectAction| {
            id.clone()
                .map_or(Action::None, |id| Action::Project(action(id)))
        };
        match key.code {
            _ if up || down => {
                let rows = view.rows();
                step(&mut view.selected, rows, down);
            }
            KeyCode::Enter => return act(ProjectAction::Switch),
            KeyCode::Char('a') => view.form = Some(ProjectForm::new()),
            KeyCode::Char('e') => return act(ProjectAction::Edit),
            KeyCode::Char('d') => return act(ProjectAction::AskRemove),
            KeyCode::Char('x') => return act(ProjectAction::Archive),
            KeyCode::Char('r') => return Action::Project(ProjectAction::Open),
            KeyCode::Esc => self.panel = None,
            _ => {}
        }
        Action::None
    }
}

fn form_key(view: &mut ProjectsView, key: KeyEvent) -> Action {
    let Some(form) = &mut view.form else {
        return Action::None;
    };
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    match key.code {
        KeyCode::Esc => {
            view.form = None;
            return Action::None;
        }
        KeyCode::Up | KeyCode::BackTab => form.step(false),
        KeyCode::Down | KeyCode::Tab => form.step(true),
        KeyCode::Char('s') if ctrl => return save(form),
        KeyCode::Enter => match form.focus {
            FormField::Folder | FormField::Name => return save(form),
            FormField::VarName => form.focus = FormField::VarValue,
            FormField::VarValue => return add_var(form),
            FormField::Var(_) => {}
        },
        KeyCode::Delete | KeyCode::Backspace if matches!(form.focus, FormField::Var(_)) => {
            return remove_var(form);
        }
        _ => {
            if let Some(input) = form.input() {
                edit_line(input, key);
            }
            return Action::None;
        }
    }
    Action::None
}

fn save(form: &mut ProjectForm) -> Action {
    let dir = form.folder.text.trim().to_owned();
    if dir.is_empty() {
        form.error = Some("write the project folder's path".into());
        form.focus = FormField::Folder;
        return Action::None;
    }
    form.error = None;
    Action::Project(ProjectAction::Save {
        id: form.id.clone(),
        name: form.name_or_folder(),
        dir,
        description: form.description.clone(),
        vars: form.pending.clone(),
    })
}

/// A saved project's variable is set at once; a new project's waits for the save.
fn add_var(form: &mut ProjectForm) -> Action {
    match form.take_var() {
        Ok((name, value)) => {
            form.error = None;
            form.focus = FormField::VarName;
            match &form.id {
                Some(id) => Action::Project(ProjectAction::SetEnv {
                    id: id.clone(),
                    name,
                    value,
                }),
                None => {
                    form.pending.retain(|(known, _)| *known != name);
                    form.vars.retain(|known| *known != name);
                    form.vars.push(name.clone());
                    form.pending.push((name, value));
                    Action::None
                }
            }
        }
        Err(error) => {
            form.error = Some(error);
            Action::None
        }
    }
}

fn remove_var(form: &mut ProjectForm) -> Action {
    let FormField::Var(at) = form.focus else {
        return Action::None;
    };
    let Some(name) = form.vars.get(at).cloned() else {
        return Action::None;
    };
    match &form.id {
        Some(id) => Action::Project(ProjectAction::RemoveEnv {
            id: id.clone(),
            name,
        }),
        None => {
            form.vars.remove(at);
            form.pending.retain(|(known, _)| *known != name);
            form.focus = match form.vars.len() {
                0 => FormField::VarValue,
                len => FormField::Var(at.min(len - 1)),
            };
            Action::None
        }
    }
}

#[cfg(test)]
mod tests {
    use crossterm::event::KeyEvent;

    use super::*;

    fn press(app: &mut App, code: KeyCode) -> Action {
        app.folders_key(KeyEvent::from(code))
    }

    #[test]
    fn a_new_project_keeps_its_variables_until_saved_and_delete_waits_for_y() {
        let mut app = crate::app::test_app();
        app.panel = Some(Panel::Projects(Box::default()));
        press(&mut app, KeyCode::Char('a'));
        for c in "/w/shop".chars() {
            press(&mut app, KeyCode::Char(c));
        }
        press(&mut app, KeyCode::Down);
        press(&mut app, KeyCode::Down);
        for c in "TOKEN".chars() {
            press(&mut app, KeyCode::Char(c));
        }
        press(&mut app, KeyCode::Enter);
        for c in "s3cret".chars() {
            press(&mut app, KeyCode::Char(c));
        }
        assert!(matches!(press(&mut app, KeyCode::Enter), Action::None));
        let saved = app.folders_key(KeyEvent::new(KeyCode::Char('s'), KeyModifiers::CONTROL));
        let Action::Project(ProjectAction::Save {
            id,
            name,
            dir,
            vars,
            ..
        }) = saved
        else {
            panic!("the form saves");
        };
        assert_eq!((id, name.as_str(), dir.as_str()), (None, "shop", "/w/shop"));
        assert_eq!(vars, vec![("TOKEN".to_owned(), "s3cret".to_owned())]);

        let Some(Panel::Projects(view)) = &mut app.panel else {
            unreachable!()
        };
        view.form = None;
        view.removing = Some(("p".into(), Default::default()));
        assert!(matches!(press(&mut app, KeyCode::Char('n')), Action::None));
        let Some(Panel::Projects(view)) = &mut app.panel else {
            unreachable!()
        };
        assert!(view.removing.is_none(), "any other key keeps the project");
        view.removing = Some(("p".into(), Default::default()));
        assert!(matches!(
            press(&mut app, KeyCode::Char('y')),
            Action::Project(ProjectAction::Remove(id)) if id == "p"
        ));
    }
}
