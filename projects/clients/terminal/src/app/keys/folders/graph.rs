//! Keys of the project graph: up/down choose, Enter walks to a file or along an edge, `u`
//! shows who uses the chosen node, `/` searches the file list, Esc and Backspace walk
//! back, and Esc on the file list closes the panel.

use crossterm::event::{KeyCode, KeyEvent};

use crate::app::{Action, App, GraphAction, GraphLevel, Panel, panels::step};

impl App {
    pub(super) fn graph_key(&mut self, key: KeyEvent) -> Action {
        let Some(Panel::Graph(view)) = &mut self.panel else {
            return Action::None;
        };
        let down = matches!(key.code, KeyCode::Down | KeyCode::Char('j'));
        let up = matches!(key.code, KeyCode::Up | KeyCode::Char('k'));
        // While searching, letters are the search's; Esc empties it, then stops it.
        if matches!(view.level, GraphLevel::Files)
            && let Some(filter) = &mut view.filter
        {
            match key.code {
                KeyCode::Char(typed) => filter.push(typed),
                KeyCode::Backspace => {
                    filter.pop();
                }
                KeyCode::Esc if filter.is_empty() => {
                    view.filter = None;
                    view.found.clear();
                    return Action::None;
                }
                KeyCode::Esc => filter.clear(),
                KeyCode::Up | KeyCode::Down => {
                    let count = view.list().len();
                    step(&mut view.selected, count, key.code == KeyCode::Down);
                    return Action::None;
                }
                KeyCode::Enter => {
                    let action = view.open();
                    return walk(view, action);
                }
                _ => return Action::None,
            }
            let text = filter.trim().to_owned();
            view.selected = 0;
            view.found.clear();
            return match text.is_empty() {
                true => Action::None,
                false => Action::Graph(GraphAction::Find(text)),
            };
        }
        match key.code {
            KeyCode::Esc | KeyCode::Backspace | KeyCode::Left => {
                if !view.back() && key.code == KeyCode::Esc {
                    self.panel = None;
                }
                return Action::None;
            }
            KeyCode::Char('/') if matches!(view.level, GraphLevel::Files) => {
                view.filter = Some(String::new());
                view.selected = 0;
                return Action::None;
            }
            _ => {}
        }
        match &mut view.level {
            GraphLevel::Files => match key.code {
                _ if up || down => {
                    let count = view.list().len();
                    step(&mut view.selected, count, down);
                }
                KeyCode::Enter | KeyCode::Right => {
                    let action = view.open();
                    return walk(view, action);
                }
                _ => {}
            },
            GraphLevel::Loading(_) => {}
            GraphLevel::File(focus) => match key.code {
                _ if up || down => {
                    let count = focus.rows().len();
                    step(&mut focus.selected, count, down);
                }
                KeyCode::Enter | KeyCode::Right => {
                    let action = focus.enter();
                    return walk(view, action);
                }
                KeyCode::Char('u') => {
                    let action = focus.users();
                    return walk(view, action);
                }
                _ => {}
            },
            GraphLevel::Users(focus) => match key.code {
                _ if up || down => step(&mut focus.selected, focus.tree.rows.len(), down),
                KeyCode::Enter | KeyCode::Right => {
                    let action = focus.enter();
                    return walk(view, action);
                }
                KeyCode::Char('u') => {
                    let action = focus.users();
                    return walk(view, action);
                }
                _ => {}
            },
        }
        Action::None
    }
}

/// Steps on to the level `action` asks the core for.
fn walk(view: &mut crate::app::GraphView, action: Option<GraphAction>) -> Action {
    let Some(action) = action else {
        return Action::None;
    };
    view.walk(&action);
    Action::Graph(action)
}

#[cfg(test)]
mod tests {
    use crossterm::event::{KeyCode, KeyEvent};
    use dusk_protocol::project::{GraphFile, GraphLink, GraphMark, GraphNode};

    use crate::app::{Action, FileFocus, GraphAction, GraphLevel, GraphView, Panel, test_app};

    fn node(name: &str, out: Vec<GraphLink>) -> GraphNode {
        GraphNode {
            name: name.into(),
            kind: "function".into(),
            line: Some(1),
            end_line: None,
            summary: String::new(),
            tags: Vec::new(),
            stale: false,
            by_user: false,
            out,
            used_by: Vec::new(),
        }
    }

    fn file(path: &str, nodes: Vec<GraphNode>) -> GraphFile {
        GraphFile {
            path: path.into(),
            lines: 10,
            summary: String::new(),
            mark: GraphMark::Described,
            by_user: false,
            commit: None,
            recorded_at: None,
            nodes,
            out: Vec::new(),
            used_by: Vec::new(),
        }
    }

    fn press(app: &mut crate::app::App, code: KeyCode) -> Action {
        app.graph_key(KeyEvent::from(code))
    }

    fn level(app: &crate::app::App) -> (&GraphLevel, usize) {
        let Some(Panel::Graph(view)) = &app.panel else {
            panic!("the graph panel is closed");
        };
        (&view.level, view.history.len())
    }

    #[test]
    fn enter_on_a_target_walks_to_its_file_and_esc_walks_back() {
        let load = GraphLink {
            kind: "calls".into(),
            to: "b.rs#load".into(),
            path: Some("b.rs".into()),
            node: Some("load".into()),
            stale: false,
        };
        let a = file("a.rs", vec![node("run", vec![load])]);
        let mut app = test_app();
        let mut view = GraphView::default();
        view.history.push(GraphLevel::Files);
        view.level = GraphLevel::File(FileFocus::new(a, Some("run")));
        app.panel = Some(Panel::Graph(Box::new(view)));

        // The node is chosen; the next row is its target.
        press(&mut app, KeyCode::Down);
        let action = press(&mut app, KeyCode::Enter);
        let wanted = GraphAction::File {
            path: "b.rs".into(),
            node: Some("load".into()),
        };
        assert!(matches!(&action, Action::Graph(asked) if *asked == wanted));
        assert!(matches!(level(&app), (GraphLevel::Loading(_), 2)));

        let Some(Panel::Graph(view)) = &mut app.panel else {
            unreachable!()
        };
        let b = file("b.rs", vec![node("load", Vec::new())]);
        view.arrive(GraphLevel::File(FileFocus::new(b, Some("load"))));
        assert!(matches!(level(&app), (GraphLevel::File(focus), 2) if focus.file.path == "b.rs"));

        press(&mut app, KeyCode::Esc);
        assert!(matches!(level(&app), (GraphLevel::File(focus), 1) if focus.file.path == "a.rs"));
        press(&mut app, KeyCode::Backspace);
        assert!(matches!(level(&app), (GraphLevel::Files, 0)));
        press(&mut app, KeyCode::Esc);
        assert!(app.panel.is_none());
    }
}
