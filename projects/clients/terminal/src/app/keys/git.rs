//! Keys of /diff: choosing and reading a file, and the git actions on the project's
//! folder. Push and discard wait for `y`; a commit or a branch name is typed on a line.

use crossterm::event::{KeyCode, KeyEvent};
use dusk_protocol::client::GitRequest;

use super::folders::edit_line;
use crate::app::{Action, App, DiffView, GitAction, GitAsk, GitLine, Input, Panel, panels::step};

impl App {
    pub(super) fn diff_key(&mut self, key: KeyEvent) -> Action {
        let Some(Panel::Diff(view)) = &mut self.panel else {
            return Action::None;
        };
        let git = &mut view.git;
        if let Some(asked) = git.asking.take() {
            return match (key.code, asked) {
                (KeyCode::Char('y'), GitAsk::Push) => run(GitRequest::Push),
                (KeyCode::Char('y'), GitAsk::Discard(path)) => run(GitRequest::Discard { path }),
                _ => Action::None,
            };
        }
        if let Some(line) = &mut git.line {
            return match key.code {
                KeyCode::Esc => {
                    git.line = None;
                    Action::None
                }
                KeyCode::Enter => typed(view),
                _ => {
                    edit_line(line.input(), key);
                    Action::None
                }
            };
        }
        let down = matches!(key.code, KeyCode::Down | KeyCode::Char('j'));
        let up = matches!(key.code, KeyCode::Up | KeyCode::Char('k'));
        if let Some(row) = &mut git.branches {
            let branches = git
                .info
                .as_ref()
                .map(|info| info.branches.clone())
                .unwrap_or_default();
            match key.code {
                _ if up || down => step(row, branches.len(), down),
                KeyCode::Enter => {
                    let chosen = branches.get(*row).cloned();
                    git.branches = None;
                    return chosen.map_or(Action::None, |branch| {
                        Action::Git(GitAction::Switch(branch))
                    });
                }
                _ => git.branches = None,
            }
            return Action::None;
        }
        match key.code {
            _ if view.open && (up || down) => {
                view.scroll = if up {
                    view.scroll.saturating_sub(1)
                } else {
                    view.scroll + 1
                }
            }
            KeyCode::PageUp if view.open => view.scroll = view.scroll.saturating_sub(15),
            KeyCode::PageDown if view.open => view.scroll += 15,
            _ if up || down => step(&mut view.selected, view.files.len(), down),
            KeyCode::Enter if !view.open && !view.files.is_empty() => {
                view.open = true;
                view.scroll = 0;
            }
            KeyCode::Esc | KeyCode::Left if view.open => view.open = false,
            KeyCode::Esc => self.panel = None,
            KeyCode::Char('r') => return Action::Git(GitAction::Open),
            KeyCode::Char(c @ ('s' | 'a' | 'x' | 'c' | 'f' | 'l' | 'p' | 'b' | 'w')) => {
                return git_key(view, c);
            }
            _ => {}
        }
        Action::None
    }
}

fn run(request: GitRequest) -> Action {
    Action::Git(GitAction::Run(request))
}

/// A git action's letter; none outside a saved project's folder.
fn git_key(view: &mut DiffView, c: char) -> Action {
    let git = &mut view.git;
    if git.project.is_none() {
        git.note = Some(Err(git
            .why
            .clone()
            .unwrap_or_else(|| "no git actions here".into())));
        return Action::None;
    }
    let path = view.files.get(view.selected).map(|file| file.path.clone());
    match c {
        's' => {
            let Some(path) = path else {
                return Action::None;
            };
            let paths = vec![path.clone()];
            return run(match git.staged(&path) {
                true => GitRequest::Unstage { paths },
                false => GitRequest::Stage { paths },
            });
        }
        'a' => return run(GitRequest::StageAll),
        'x' => git.asking = path.map(GitAsk::Discard),
        'c' if git.staged_count() == 0 => {
            git.note = Some(Err(
                "nothing is staged: s stages the file, a stages all".into()
            ))
        }
        'c' => git.line = Some(GitLine::Commit(Input::default())),
        'f' => return run(GitRequest::Fetch),
        'l' => return run(GitRequest::Pull),
        'p' => git.asking = Some(GitAsk::Push),
        'b' => git.line = Some(GitLine::Branch(Input::default())),
        'w' => {
            let branches = git.info.as_ref().map_or(&[][..], |info| &info.branches);
            let current = git.info.as_ref().and_then(|info| info.branch.as_ref());
            git.branches = Some(
                branches
                    .iter()
                    .position(|branch| Some(branch) == current)
                    .unwrap_or(0),
            );
        }
        _ => {}
    }
    Action::None
}

/// Enter on the typed line: the commit or the new branch, switched to.
fn typed(view: &mut DiffView) -> Action {
    let git = &mut view.git;
    let Some(line) = &mut git.line else {
        return Action::None;
    };
    let text = line.input().text.trim().to_owned();
    match line {
        GitLine::Commit(_) if text.is_empty() => {
            git.note = Some(Err("write a commit message first".into()));
            Action::None
        }
        // The line stays until the commit went in, so a refused one keeps the message.
        GitLine::Commit(_) => run(GitRequest::Commit { message: text }),
        GitLine::Branch(_) if text.is_empty() => {
            git.line = None;
            Action::None
        }
        GitLine::Branch(_) => {
            git.line = None;
            run(GitRequest::CreateBranch {
                name: text,
                base: None,
                switch: true,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{GitBar, GitProject};
    use dusk_protocol::project::{Change, ChangeKind, FileDiff, GitInfo};

    fn press(app: &mut App, code: KeyCode) -> Action {
        app.folders_key(KeyEvent::from(code))
    }

    #[test]
    fn git_keys_stage_the_chosen_file_and_push_and_discard_wait_for_y() {
        let mut app = crate::app::test_app();
        let file = FileDiff {
            path: "a.rs".into(),
            kind: ChangeKind::Modified,
            added: 1,
            removed: 0,
            binary: false,
            hunks: Vec::new(),
        };
        app.panel = Some(Panel::Diff(DiffView {
            files: vec![file],
            selected: 0,
            open: false,
            scroll: 0,
            git: GitBar {
                project: Some(GitProject {
                    id: "p".into(),
                    dir: "/w".into(),
                }),
                info: Some(GitInfo {
                    changes: vec![Change {
                        path: "a.rs".into(),
                        kind: ChangeKind::Modified,
                        staged: true,
                    }],
                    ..GitInfo::default()
                }),
                ..GitBar::default()
            },
        }));
        assert!(matches!(
            press(&mut app, KeyCode::Char('s')),
            Action::Git(GitAction::Run(GitRequest::Unstage { paths })) if paths == ["a.rs"]
        ));
        assert!(matches!(press(&mut app, KeyCode::Char('p')), Action::None));
        assert!(matches!(press(&mut app, KeyCode::Char('n')), Action::None));
        assert!(matches!(press(&mut app, KeyCode::Char('x')), Action::None));
        assert!(matches!(
            press(&mut app, KeyCode::Char('y')),
            Action::Git(GitAction::Run(GitRequest::Discard { path })) if path == "a.rs"
        ));
        press(&mut app, KeyCode::Char('c'));
        for c in "fix it".chars() {
            press(&mut app, KeyCode::Char(c));
        }
        assert!(matches!(
            press(&mut app, KeyCode::Enter),
            Action::Git(GitAction::Run(GitRequest::Commit { message })) if message == "fix it"
        ));
    }
}
