//! /projects: the saved projects with their chat counts, the form that adds or edits one
//! with its variables, and the question asked before one is deleted.

use std::path::PathBuf;

use dusk_protocol::project::{Project, ProjectRemoval};

use crate::app::Input;

/// What the projects panel asks of the core.
pub enum ProjectAction {
    /// Read the projects and the chats of each, and open the panel.
    Open,
    /// Start a new chat in the project's folder; new chats of this session start there.
    Switch(String),
    /// Read a project's variables into its form.
    Edit(String),
    /// Save the form: a new project when `id` is `None`, then its typed variables.
    Save {
        id: Option<String>,
        name: String,
        dir: String,
        description: String,
        vars: Vec<(String, String)>,
    },
    SetEnv {
        id: String,
        name: String,
        value: String,
    },
    RemoveEnv {
        id: String,
        name: String,
    },
    /// Puts the project away with its chats; its folder is not touched.
    Archive(String),
    /// Brings an archived project back with the chats it hid.
    Unarchive(String),
    /// Ask the core what deleting the project takes, for the question.
    AskRemove(String),
    Remove(String),
}

pub struct ProjectRow {
    pub project: Project,
    /// Chats started in the project's folder, agents' own left out.
    pub chats: usize,
}

#[derive(Default)]
pub struct ProjectsView {
    pub projects: Vec<ProjectRow>,
    /// The archived projects, listed after the others; `selected` runs on into them.
    pub archived: Vec<dusk_protocol::project::ArchivedProject>,
    pub selected: usize,
    /// The project this session's new chats start in.
    pub here: Option<String>,
    pub form: Option<ProjectForm>,
    /// The project whose deletion waits for `y`, and what it takes.
    pub removing: Option<(String, ProjectRemoval)>,
    /// The project `x` asked to archive while something runs in it; a second `x` does.
    pub archiving: Option<String>,
    /// What the last step did, or why it failed.
    pub note: Option<Result<String, String>>,
    /// Screen rows of the last frame and the item each shows, for clicks.
    pub hits: Vec<(u16, usize)>,
}

impl ProjectsView {
    pub fn chosen(&self) -> Option<&Project> {
        self.projects.get(self.selected).map(|row| &row.project)
    }

    /// The chosen row when it is an archived project.
    pub fn chosen_archived(&self) -> Option<&Project> {
        let at = self.selected.checked_sub(self.projects.len())?;
        self.archived.get(at).map(|archived| &archived.project)
    }

    pub fn rows(&self) -> usize {
        self.projects.len() + self.archived.len()
    }
}

/// The form's rows, in focus order; the variables follow them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FormField {
    Folder,
    Name,
    VarName,
    VarValue,
    /// A variable that is set, by its place among `vars`.
    Var(usize),
}

pub struct ProjectForm {
    /// `None` for a new project.
    pub id: Option<String>,
    pub folder: Input,
    pub name: Input,
    /// Kept as it was; the desktop edits it.
    pub description: String,
    pub var_name: Input,
    /// Shown as stars only.
    pub var_value: Input,
    /// The names of the variables set, or to set once a new project is saved.
    pub vars: Vec<String>,
    /// A new project's variables, set once it is saved; values never leave memory
    /// before that.
    pub pending: Vec<(String, String)>,
    pub focus: FormField,
    pub error: Option<String>,
}

impl ProjectForm {
    pub fn new() -> Self {
        Self {
            id: None,
            folder: Input::default(),
            name: Input::default(),
            description: String::new(),
            var_name: Input::default(),
            var_value: Input::default(),
            vars: Vec::new(),
            pending: Vec::new(),
            focus: FormField::Folder,
            error: None,
        }
    }

    pub fn editing(project: &Project, vars: Vec<String>) -> Self {
        Self {
            id: Some(project.id.clone()),
            folder: Input::holding(project.dir.display().to_string()),
            name: Input::holding(project.name.clone()),
            description: project.description.clone(),
            vars,
            focus: FormField::Name,
            ..Self::new()
        }
    }

    /// Every row in focus order.
    pub fn fields(&self) -> Vec<FormField> {
        let mut fields = vec![
            FormField::Folder,
            FormField::Name,
            FormField::VarName,
            FormField::VarValue,
        ];
        fields.extend((0..self.vars.len()).map(FormField::Var));
        fields
    }

    /// Moves the focus a row down or up, stopping at the ends.
    pub fn step(&mut self, down: bool) {
        let fields = self.fields();
        let at = fields.iter().position(|f| *f == self.focus).unwrap_or(0);
        let next = if down {
            (at + 1).min(fields.len() - 1)
        } else {
            at.saturating_sub(1)
        };
        self.focus = fields[next];
    }

    /// The text field in focus; a variable row has none.
    pub fn input(&mut self) -> Option<&mut Input> {
        match self.focus {
            FormField::Folder if self.id.is_none() => Some(&mut self.folder),
            FormField::Folder | FormField::Var(_) => None,
            FormField::Name => Some(&mut self.name),
            FormField::VarName => Some(&mut self.var_name),
            FormField::VarValue => Some(&mut self.var_value),
        }
    }

    /// The name a new project takes when none is typed: its folder's.
    pub fn name_or_folder(&self) -> String {
        let typed = self.name.text.trim();
        if !typed.is_empty() {
            return typed.to_owned();
        }
        let folder = self.folder.text.trim().trim_end_matches('/');
        PathBuf::from(folder)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    /// The typed variable, checked as the core checks it, and the boxes emptied.
    pub fn take_var(&mut self) -> Result<(String, String), String> {
        use dusk_protocol::project::{MAX_ENV_NAME_CHARS, MAX_ENV_VALUE_BYTES};
        let name = self.var_name.text.trim().to_owned();
        let value = self.var_value.text.clone();
        let valid = !name.is_empty()
            && name.chars().count() <= MAX_ENV_NAME_CHARS
            && !name.starts_with(|c: char| c.is_ascii_digit())
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        if !valid {
            return Err("a name is letters, digits and _, such as API_URL".into());
        }
        if value.len() > MAX_ENV_VALUE_BYTES {
            return Err("the value is too long".into());
        }
        self.var_name = Input::default();
        self.var_value = Input::default();
        Ok((name, value))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_project_is_named_after_its_folder_and_a_variable_name_is_checked() {
        let mut form = ProjectForm::new();
        form.folder.insert("~/code/shop/");
        assert_eq!(form.name_or_folder(), "shop");
        form.var_name.insert("1BAD");
        form.var_value.insert("x");
        assert!(form.take_var().is_err());
        assert_eq!(form.var_value.text, "x", "a refused variable stays typed");
        form.var_name = Input::holding("API_KEY".into());
        assert_eq!(form.take_var(), Ok(("API_KEY".into(), "x".into())));
        assert!(form.var_value.text.is_empty());
    }
}
