//! The application menus use the same commands and configurable shortcuts as the page.
use std::{collections::BTreeMap, sync::Arc};

use anyhow::Result;
use muda::{
    Menu, MenuEvent, MenuItem, PredefinedMenuItem as System, Submenu, accelerator::Accelerator,
};
use tao::{event_loop::EventLoopProxy, window::Window};

use super::WindowMessage;

pub(super) struct Menus {
    _bar: Menu,
    items: BTreeMap<String, MenuItem>,
}

impl Menus {
    pub(super) fn install(window: &Window, proxy: EventLoopProxy<WindowMessage>) -> Result<Self> {
        let bar = Menu::new();
        let mut items = BTreeMap::new();
        let mut add = |menu: &Submenu, id: &str, title: &str, chord: &str| -> Result<()> {
            let accelerator = if chord.is_empty() {
                None
            } else {
                Some(shortcut(chord)?)
            };
            let item = MenuItem::with_id(id, title, true, accelerator);
            menu.append(&item)?;
            items.insert(id.to_owned(), item);
            Ok(())
        };

        let file = Submenu::new("File", true);
        let edit = Submenu::new("Edit", true);
        let view = Submenu::new("View", true);
        let windows = Submenu::new("Window", true);
        let help = Submenu::new("Help", true);
        #[cfg(target_os = "macos")]
        {
            let app = Submenu::new("Duskcode", true);
            add(&app, "settings", "Settings…", "Mod+,")?;
            app.append_items(&[
                &System::separator(),
                &System::hide(Some("Hide Duskcode")),
                &System::hide_others(None),
                &System::show_all(None),
                &System::separator(),
            ])?;
            add(&app, "quit", "Quit Duskcode", "Mod+Q")?;
            bar.append(&app)?;
        }

        add(&file, "new", "New Session", "Mod+N")?;
        add(&file, "folder", "Open Folder…", "Mod+O")?;
        add(&file, "switcher", "Go Anywhere…", "Mod+K")?;
        #[cfg(not(target_os = "macos"))]
        {
            file.append(&System::separator())?;
            add(&file, "settings", "Settings…", "Mod+,")?;
            add(&file, "quit", "Quit", "Mod+Q")?;
        }

        edit.append_items(&[
            &System::undo(None),
            &System::redo(None),
            &System::separator(),
            &System::cut(None),
            &System::copy(None),
            &System::paste(None),
            &System::select_all(None),
            &System::separator(),
        ])?;
        add(&edit, "findtext", "Find in Conversation…", "Mod+F")?;
        add(&edit, "findnext", "Find Next", "Mod+G")?;
        add(&edit, "findprev", "Find Previous", "Mod+Shift+G")?;
        for (id, title, chord) in [
            ("files", "Files", "Alt+1"),
            ("git", "Git", "Alt+2"),
            ("terminal", "Terminal", "Mod+J"),
            ("tasks", "Activity", "Alt+4"),
            ("health", "Service Health", "Alt+5"),
            ("sidebar", "Toggle Sidebar", "Mod+B"),
            ("panel", "Toggle Side Panel", "Mod+Alt+B"),
        ] {
            add(&view, id, title, chord)?;
        }
        view.append(&System::separator())?;
        add(&view, "reload", "Reload", "Mod+R")?;
        add(&view, "fullscreen", "Toggle Full Screen", "")?;
        add(&windows, "minimize", "Minimize", "Mod+M")?;
        add(&windows, "quit_window", "Close", "Mod+W")?;
        add(&help, "help", "Service Health", "")?;

        bar.append_items(&[&file, &edit, &view, &windows, &help])?;
        #[cfg(target_os = "linux")]
        {
            use tao::platform::unix::WindowExtUnix;
            bar.init_for_gtk_window(window.gtk_window(), window.default_vbox())?;
        }
        #[cfg(target_os = "macos")]
        {
            let _ = window;
            bar.init_for_nsapp();
        }
        MenuEvent::set_event_handler(Some(Arc::new(move |event| {
            let _ = proxy.send_event(WindowMessage::Menu(event.id.0));
        })));
        Ok(Self { _bar: bar, items })
    }

    pub(super) fn shortcuts(&self, keys: BTreeMap<String, String>) -> Result<()> {
        for (id, chord) in keys {
            if let Some(item) = self.items.get(&id) {
                item.set_accelerator(Some(shortcut(&chord)?))?;
            }
        }
        Ok(())
    }
}

fn shortcut(chord: &str) -> Result<Accelerator> {
    Ok(chord.replace("Mod+", "CmdOrCtrl+").parse()?)
}
