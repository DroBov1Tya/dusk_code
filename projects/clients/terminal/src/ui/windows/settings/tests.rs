use super::SettingsWindow;
use crate::app::settings::{LineTarget, tests::view};
use crate::app::{SettingCategory, SettingsView};
use dusk_protocol::{
    config::{
        HUGGINGFACE, Profile, ProfileFile, SecretInfo, SecretsInfo, Snippet, ToolInfo, ToolKind,
    },
    plugin::{SourceRow, Tier},
};
use ratatui::{Terminal, backend::TestBackend, layout::Rect};

/// The window drawn on a screen this large, as text.
fn render(view: &mut SettingsView, width: u16, height: u16) -> String {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).expect("test terminal");
    terminal
        .draw(|frame| {
            SettingsWindow {
                view,
                cursor: true,
                checked: None,
            }
            .draw(
                frame,
                Rect::new(0, 0, width, height),
                crate::ui::layout::Shape::of(Rect::new(0, 0, width, height), false),
            )
        })
        .expect("draw");
    let buffer = terminal.backend().buffer();
    (0..buffer.area.height)
        .map(|y| {
            (0..buffer.area.width)
                .map(|x| buffer[(x, y)].symbol())
                .collect::<String>()
                .trim_end()
                .to_owned()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn secrets() -> SecretsInfo {
    SecretsInfo {
        keychain: true,
        in_config: false,
        problem: None,
        entries: vec![
            SecretInfo {
                name: "provider:openai".into(),
                label: "openai API key".into(),
                set: true,
                editable: false,
            },
            SecretInfo {
                name: HUGGINGFACE.into(),
                label: "Hugging Face token".into(),
                set: true,
                editable: true,
            },
        ],
    }
}

/// A secret being typed is drawn as stars, never as itself.
#[test]
fn a_secret_is_never_drawn() {
    let mut view = view();
    view.category = Some(SettingCategory::Secrets);
    view.pages.secrets = Some(secrets());
    let mut line = crate::app::settings::LineEdit::new(LineTarget::Secret(HUGGINGFACE.into()), "");
    line.input.insert("hf_topsecret");
    view.line = Some(line);
    let shown = render(&mut view, 100, 30);
    assert!(!shown.contains("hf_topsecret"), "{shown}");
    assert!(shown.contains("************"), "{shown}");
}

/// Every page this branch added or changed draws, for a look at it: run with
/// `--nocapture` to see the frames.
#[test]
fn the_later_pages_draw() {
    let mut view = view();
    view.tools = vec![ToolInfo {
        name: "read_file".into(),
        kind: ToolKind::Files,
        enabled: true,
        description: "Reads a file of the project, by lines.".into(),
    }];
    view.pages.secrets = Some(secrets());
    view.pages.web.url = Some("http://127.0.0.1:8080/#token".into());
    view.pages.sources = Some(vec![SourceRow {
        name: "friends".into(),
        url: "https://github.com/friend/skills".into(),
        fingerprint: "0123456789abcdef".into(),
        tier: Tier::Community,
        entries: 12,
        error: None,
        note: None,
    }]);
    view.pages.profile = Some(Profile {
        about: "I write Rust.".into(),
        files: vec![ProfileFile {
            path: "/home/me/cv.md".into(),
            send: true,
        }],
    });
    view.pages.snippets = Some(vec![Snippet {
        name: "review".into(),
        text: "Check the tests first.".into(),
    }]);
    for category in [
        SettingCategory::Models,
        SettingCategory::Chat,
        SettingCategory::Tools,
        SettingCategory::Access,
        SettingCategory::WebAccess,
        SettingCategory::Secrets,
        SettingCategory::Limits,
        SettingCategory::AboutMe,
        SettingCategory::StoreSources,
        SettingCategory::System,
        SettingCategory::Advanced,
    ] {
        view.category = Some(category);
        view.selected = 0;
        view.top = 0;
        let shown = render(&mut view, 100, 46);
        assert!(shown.contains(&category.name()), "{shown}");
        println!("=== {}\n{shown}\n", category.name());
    }
    // What the rows open: the mode picker, the danger zone's word, the review prompt.
    view.category = Some(SettingCategory::Chat);
    view.selected = 0;
    let _ = view.click_row(0);
    let shown = render(&mut view, 100, 20);
    assert!(shown.contains("Plans first."), "{shown}");
    println!("=== mode picker\n{shown}\n");
    view.picker = None;
    view.category = Some(SettingCategory::Advanced);
    view.selected = crate::app::settings::REMOVE_PROVIDERS_ROW;
    let _ = view.click_row(crate::app::settings::REMOVE_PROVIDERS_ROW);
    let shown = render(&mut view, 100, 26);
    assert!(shown.contains("Type REMOVE"), "{shown}");
    println!("=== remove all providers\n{shown}\n");
    view.line = None;
    view.category = Some(SettingCategory::Access);
    view.selected = crate::app::settings::ARBITER_PROMPT_ROW;
    let _ = view.click_row(crate::app::settings::ARBITER_PROMPT_ROW);
    let shown = render(&mut view, 120, 30);
    assert!(shown.contains("Judge the call."), "{shown}");
    println!("=== review prompt\n{shown}\n");
}
