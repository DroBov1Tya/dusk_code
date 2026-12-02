//! /projects: a line for each project with its folder and chats, the one new chats start
//! in marked; the form of one with its variables, values never shown; and the question
//! before a deletion, in the words every client uses.

use ratatui::text::{Line, Span};

use super::{
    folder_sheet::{Sheet, field, label_span},
    frame::selectable,
};
use crate::app::{FormField, ProjectForm, ProjectsView};
use crate::ui::windows::{
    theme::{ACCENT, NEGATIVE, ON, TEXT, bold, dim, fg, thought},
    wrap,
};

pub fn sheet(view: &ProjectsView, width: usize) -> Sheet {
    if let Some(form) = &view.form {
        return form_sheet(form, &view.note, width);
    }
    if let Some((id, removal)) = &view.removing {
        let mut sheet = Sheet::new(
            "delete project",
            "y deletes for good  any other key keeps it",
        );
        // Name what goes, so the y answers for this project and no other.
        if let Some(row) = view.projects.iter().find(|row| &row.project.id == id) {
            let project = &row.project;
            sheet.words(&project.name, bold(TEXT), width);
            sheet.words(&project.dir.display().to_string(), dim(), width);
            sheet.blank();
        }
        let question = removal.question();
        let mut lines = question.lines();
        if let Some(first) = lines.next() {
            sheet.words(first, bold(NEGATIVE), width);
        }
        for line in lines {
            sheet.words(line, dim(), width);
        }
        return sheet;
    }
    let mut sheet = Sheet::new(
        "projects",
        "enter new chat here  a add  e edit, variables  x archive  u restore  d delete  r reload  esc close",
    );
    sheet.note(&view.note, width);
    if view.projects.is_empty() {
        sheet.words(
            "No projects yet. a adds one by its folder; chats, git and files work in a project.",
            thought(),
            width,
        );
        if view.archived.is_empty() {
            return sheet;
        }
    }
    let room = width.saturating_sub(14);
    for (index, row) in view.projects.iter().enumerate() {
        let project = &row.project;
        let here = view.here.as_deref() == Some(project.id.as_str());
        let mark = match here {
            true => Span::styled(format!(" {ON} "), fg(ACCENT)),
            false => Span::raw("   "),
        };
        let name = wrap::clip(&project.name, room / 2);
        let folder = wrap::clip(
            &project.dir.display().to_string(),
            room.saturating_sub(name.chars().count() + 2),
        );
        let chats = dusk_protocol::thread::plural(row.chats, "chat");
        let line = selectable(
            vec![
                mark,
                Span::styled(name, bold(TEXT)),
                Span::styled(format!("  {folder}"), dim()),
            ],
            Span::styled(format!("{chats} "), dim()),
            index == view.selected,
        );
        sheet.row(line, index, index == view.selected);
    }
    if !view.archived.is_empty() {
        sheet.blank();
        sheet.words(
            "archived: hidden with their chats, schedules paused",
            dim(),
            width,
        );
    }
    for (at, archived) in view.archived.iter().enumerate() {
        let index = view.projects.len() + at;
        let project = &archived.project;
        let line = selectable(
            vec![
                Span::raw("   "),
                Span::styled(wrap::clip(&project.name, room / 2), dim()),
            ],
            Span::styled(
                format!(
                    "{} ",
                    dusk_protocol::thread::plural(archived.chats.len(), "chat")
                ),
                dim(),
            ),
            index == view.selected,
        );
        sheet.row(line, index, index == view.selected);
    }
    if view.here.is_some() {
        sheet.blank();
        sheet.words(
            &format!("{ON} new chats of this session start here"),
            dim(),
            width,
        );
    }
    sheet
}

fn form_sheet(form: &ProjectForm, note: &Option<Result<String, String>>, width: usize) -> Sheet {
    let title = match form.id {
        Some(_) => "edit project",
        None => "add project",
    };
    let hints = match form.focus {
        FormField::Var(_) => "delete removes it  up/down row  ctrl+s save  esc back",
        FormField::VarName | FormField::VarValue => {
            "enter set the variable  up/down row  ctrl+s save  esc back"
        }
        _ => "enter or ctrl+s save  up/down row  esc back",
    };
    let mut sheet = Sheet::new(title, hints);
    sheet.note(note, width);
    let fields = form.fields();
    let item = |field: FormField| fields.iter().position(|f| *f == field).unwrap_or(0);
    let focus = form.focus;
    match form.id {
        Some(_) => {
            let line = Line::from(vec![
                label_span("Folder", focus == FormField::Folder),
                Span::styled(
                    wrap::clip(&form.folder.text, width.saturating_sub(16)),
                    dim(),
                ),
            ]);
            sheet.row(line, item(FormField::Folder), focus == FormField::Folder);
        }
        None => sheet.row(
            field(
                "Folder",
                &form.folder,
                focus == FormField::Folder,
                false,
                width,
            ),
            item(FormField::Folder),
            focus == FormField::Folder,
        ),
    }
    sheet.row(
        field("Name", &form.name, focus == FormField::Name, false, width),
        item(FormField::Name),
        focus == FormField::Name,
    );
    if form.id.is_none() && form.name.text.trim().is_empty() {
        sheet.words(
            &format!("  empty takes the folder's name: {}", form.name_or_folder()),
            dim(),
            width,
        );
    }
    sheet.blank();
    sheet.words(
        "Variables: for the commands that run in this project; values are secret",
        dim(),
        width,
    );
    sheet.row(
        field(
            "New variable",
            &form.var_name,
            focus == FormField::VarName,
            false,
            width,
        ),
        item(FormField::VarName),
        focus == FormField::VarName,
    );
    sheet.row(
        field(
            "Value",
            &form.var_value,
            focus == FormField::VarValue,
            true,
            width,
        ),
        item(FormField::VarValue),
        focus == FormField::VarValue,
    );
    for (at, name) in form.vars.iter().enumerate() {
        let focused = focus == FormField::Var(at);
        let waiting = form.id.is_none();
        let line = selectable(
            vec![
                Span::raw("   "),
                Span::raw(wrap::clip(name, width.saturating_sub(30))),
                Span::styled("  \u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}", dim()),
            ],
            Span::styled(
                if waiting { "set once saved " } else { "set " }.to_owned(),
                dim(),
            ),
            focused,
        );
        sheet.row(line, item(FormField::Var(at)), focused);
    }
    if let Some(error) = &form.error {
        sheet.blank();
        sheet.words(error, fg(NEGATIVE), width);
    }
    sheet
}
