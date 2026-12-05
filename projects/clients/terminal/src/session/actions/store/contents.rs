//! A store listing's files from the core, for the Workshop's contents panel: the list,
//! or one text file of it.

use dusk_core::client::Client;

use crate::app::{App, Panel, Viewer};

pub async fn apply(client: &Client, app: &mut App, path: Option<String>) {
    let Some(Panel::Contents(view)) = &app.panel else {
        return;
    };
    let (source, name) = (view.source.clone(), view.name.clone());
    let plugins = client.plugins();
    match path {
        None => {
            let read = plugins.contents(&source, &name).await;
            if let Some(Panel::Contents(view)) = &mut app.panel {
                match read {
                    Ok(contents) => view.contents = Some(contents),
                    Err(error) => view.error = Some(format!("{error:#}")),
                }
            }
        }
        Some(path) => {
            let read = plugins.contents_file(&source, &name, &path).await;
            if let Some(Panel::Contents(view)) = &mut app.panel {
                match read {
                    Ok(file) => {
                        let mut viewer = Viewer::new(path, Some(file.text));
                        viewer.truncated = file.truncated;
                        view.viewer = Some(viewer);
                        view.error = None;
                    }
                    Err(error) => view.error = Some(format!("{error:#}")),
                }
            }
        }
    }
}
