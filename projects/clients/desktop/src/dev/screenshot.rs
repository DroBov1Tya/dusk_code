//! Development only (`--features screenshot`): with `DUSK_SHOTS` set, the window follows a
//! script and saves pictures of what it draws, rendered in memory, so no permission to
//! record the screen is needed. The script is steps separated by `;`:
//!
//! - `wait=MS`: let the core answer and the window draw;
//! - `project=N`, `thread=N`: choose the Nth project or chat of the lists;
//! - `center=chat|review|settings|customize|artifacts|schedules` (`connectors` still works); `review`: open the review page;
//! - `settings=PAGE` (appearance, llm, voice, image, video, chat, safety, me, notifications, vcs, memory,
//!   advanced, updates, usage), `shelf=NAME` (connectors, skills, plugins, tools, agents),
//!   `artifacts`: open the page as a click would, with its data;
//! - `modal=search|connect|project|schedule|agents|arbiter|whatsnew|none`, `right=all|lower`: open a window; unfold the right column, or only its lower modules;
//! - `screen=team|overview|git|files|plan`: open that module as the right column's screen
//!   (`screen=` goes back to the list);
//! - `fake=plans`: the shown chat's plan with three earlier plans, one finished, under it
//!   (after `screen=plan` and a wait, which read the real ones); `modal=plan-delete`,
//!   `modal=plan-delete-old`: the yes deleting the current plan or the old ones asks for;
//! - `detail=mcp|skill`: open the window of the first of those;
//! - with `DUSK_MASCOT=MS` in the environment every subagent's mascot is held that many
//!   milliseconds into its activity, so done and failed can be seen mid-motion;
//! - with `DUSK_SWAP=MS` in the environment a change of the working row's words is held
//!   that many milliseconds into its swap (`fake=activity-thinking`, then `-steps`);
//! - `chat`: show an empty chat that exists only in the window; with `DUSK_METEOR=MS` in
//!   the environment the sky holds a falling star that many milliseconds into its flight
//!   (`DUSK_METEOR_SMALL`: a small one, `DUSK_METEOR_LEFT`: a great one from the left);
//! - `fake=next`: a suggested next message in the shown chat's empty box, with its key hint;
//! - `fake=jobs`, `fake=jobs-open`: four background jobs in the Background tasks module,
//!   the failed one unfolded with `-open`;
//! - `fake=session`: background commands and agents at work and finished, files the chat
//!   made and a picture it showed, two branches and three pull requests, for the
//!   Background tasks, Outputs and Changes modules (after `right=all`); `fake=session-empty`
//!   clears them;
//! - `fake=sources`: five made-up sources in the side panel (after `right=all`);
//!   `modal=source-md|code|long|picture|binary`: one of them opened to read;
//! - `fake=agents`: eight subagents of different roles, one in each state of the mascot;
//!   `fake=agentchat`: open the chat of one, with a run of steps;
//! - `fake=tiers`: two providers with models and the subagent tiers set, unset and on a
//!   provider no longer connected, for `settings=llm` (after its models load);
//! - `fake=limits`: API rate limits; `fake=plan-limits|plan-unavailable`: ChatGPT plan usage;
//! - `fake=plugins`: about 200 made-up plugin parts of 60 plugins in the status (see
//!   `dev::plugins`); `plugins=menu`: open the menu of them; `plugins=search:TEXT`: type
//!   in its search; `plugins=open:PLUGIN/PART`: open a part with a made-up view, such as
//!   `ios-simulator/phone` (side dock, a phone), `notes/scratch` (bottom dock),
//!   `translator/translate` (window), `telegram/account` (Settings), `plugin-07/part-1`;
//!   `plugins=fold:right|bottom`: fold a dock away or back; `plugins=real:PLUGIN/PART`:
//!   open a part of a real plugin through the core; `plugins=height:PX`: set the bottom
//!   dock's height as a drag would; `plugins=notice:TEXT`: a plugin's note;
//! - `fake=store`: thirty made-up listings in the Workshop (see `dev::store`); `workshop`:
//!   show the Workshop; `workshop=install:NAME|remove:NAME`: its window that asks first;
//!   `workshop=busy:NAME|failed:NAME`: a row at work or after a failure;
//! - `fake=blocks|blocks-working|blocks-wait|blocks-decision`: a chat with a Flow, Checks and
//!   reply buttons, and a turn at work, waiting for the provider, waiting for the user;
//! - `fake=diagrams|diagram-KIND`: a chat with a diagram of each kind, or of one kind;
//! - `away=leave|finish|running|back`: the shown chat left for Settings, a turn of it that
//!   ends (or only starts) while away, the chat shown again with its "New" line;
//! - `fake=keys`: a chat with made-up keys, hidden; `fake=keys-show` shows one (see `dev::keys`);
//! - `fake=chat|chat-open`: a long chat with folded turns, steps, markdown, a picture, tasks
//!   and pins (see `dev::polish`); `open=pins|plan|panel|done`: the pins drawer, the plan's rows,
//!   the composer's panel, the Todo's finished tasks (`open=finished`: the finished
//!   background tasks); `fake=todo-short`: its board cut to
//!   three open tasks; `fake=mcp`: five connectors, one of each state; `scroll=N`: the transcript from its Nth row;
//!   `fake=fold-N` (after `fake=chat`): the first turn's way held N % into its fold, as it
//!   folds when the turn ends at the end of the chat;
//! - `fake=team|team-ended`: after `fake=chat`, the chat leads a team of seven members on
//!   eight tasks, one in each status, running or ended on its steps (see `dev::team`);
//! - `fake=pulls`: four pull requests in Git, one of each state and checks, a chat of
//!   the chosen project in the sidebar with eight pull requests of its own (merged,
//!   closed, draft, open, one not read yet, which is not shown) under its icon, and a chat that links two of
//!   them, drawn as chips;
//! - `fake=forge-signin|forge-unserved`: the quiet line in Git when the forge asks to sign in,
//!   or no plugin serves the host;
//! - `fake=approval|approval-long|question`: put a request for approval (a long heredoc
//!   command for `approval-long`), or a question, in the shown chat;
//! - `fake=models`: the chatgpt provider with seven models and one in use, for the model
//!   menu; `fake=sentpicture`: a user's message with a picture thumbnail under it;
//!   `viewer=picture`: the same picture large over the window;
//! - `picker=model|custom|mode|access|new|schedule` (`custom` the models with their `custom` section unfolded, `new` the models list of Settings > LLM, `schedule` the scheduled task's, after `modal=schedule`), `attach`, `menu=chat|path|delete|rename|run`:
//!   open a menu or window of the chat;
//! - `hover=X,Y`: move the pointer to a point of the window; `down=X,Y`, `move=X,Y`,
//!   `up=X,Y`: press the left button there, move with it held, let it go, as a click
//!   (`down` then `up`) or a drag (`down`, a few `move`, `up`) would;
//!   `press=X,Y` is `down` alone, for the pressed look;
//! - `fake=permissions[-fresh|-mixed|-granted|-linux]`: the Permissions list of a system in
//!   that state, for `settings=permissions` and the welcome's fifth page;
//!   `welcome=customize:` unfolds the freedom page's settings;
//! - `fake=connect|connect-waiting`: plugin kinds (a sign-in one, out in the browser with
//!   `-waiting`) and a provider waiting for a plugin; `connect=KIND[:ADDRESS]`: that kind
//!   chosen in the connect form, the address typed and checked;
//! - `fake=welcome`: no providers, so the chat page shows the welcome; `welcome=page:N`:
//!   its Nth page; `welcome=form`: the Model page; `welcome=address:URL`: type the address
//!   in it; `welcome=connected:NAME`: the Model page as after a connection;
//! - `key=tab tab cmd-k ...`: press keys one after another, as the keyboard would;
//! - `terminal`: show or hide the terminal panel; `run=COMMAND`: type the command in its
//!   shown shell, with Return; `select=ROW:FROM-TO`: cells of a row selected;
//! - `type=TEXT`: put the text in the message box; `idle=MIN`: as if left alone that long,
//!   for the mist;
//! - `theme=NAME`: Dusk, Light, Dark, "Solar Dusk", Eclipse; `sidebar=project|recent`: how
//!   the side panel lists the chats;
//! - `file=PATH[:LINE]`: open a file in the viewer;
//! - `size=WxH`: resize the window, as a drag of its edge would;
//! - `quiet`: hide the columns as the rail's moon does; `working=MIN`: a turn under way
//!   for that many minutes, for the header's sky;
//! - `wheel=X,Y,DY`: scroll DY pixels at a point (negative goes down);
//! - `shot=NAME`: save `DUSK_SHOT_DIR/NAME.png`; `quit`: end.

use std::{path::PathBuf, time::Duration};

use gpui_kit::{component::input::InputState, *};

use crate::{
    modal::Modal,
    pages::{customize::Shelf, settings::SettingsPage},
    workspace::{Center, Picker, Workspace},
};

pub fn run(opened: (AnyWindowHandle, Entity<Workspace>), cx: &mut App) {
    let (window, workspace) = opened;
    let Ok(script) = std::env::var("DUSK_SHOTS") else {
        return;
    };
    let dir = PathBuf::from(std::env::var("DUSK_SHOT_DIR").unwrap_or_else(|_| ".".into()));
    let _ = std::fs::create_dir_all(&dir);
    cx.spawn(async move |cx| {
        for step in script.split(';').map(str::trim).filter(|s| !s.is_empty()) {
            let (name, value) = step.split_once('=').unwrap_or((step, ""));
            match name {
                "wait" => {
                    let ms = value.parse().unwrap_or(1000);
                    cx.background_executor()
                        .timer(Duration::from_millis(ms))
                        .await;
                }
                "shot" => {
                    let image = cx
                        .update_window(window, |_, window, cx| {
                            // The window may not be on screen, so it draws no frames of
                            // its own: draw the current state, then render that frame. A
                            // draw may ask for the next frame (the Workshop's grid does, once
                            // it has measured its page), so deliver those until none is left,
                            // as the platform's frame loop would.
                            for _ in 0..8 {
                                window.draw(cx).clear(cx);
                                if window.simulate_next_frame(cx) == 0 {
                                    break;
                                }
                            }
                            window.render_to_image()
                        })
                        .ok()
                        .and_then(Result::ok);
                    match image {
                        Some(image) => {
                            let path = dir.join(format!("{value}.png"));
                            if let Err(error) = image.save(&path) {
                                eprintln!("cannot save {}: {error}", path.display());
                            }
                        }
                        None => eprintln!("cannot render {value}"),
                    }
                }
                "key" => {
                    for key in value.split_whitespace() {
                        // The parser wants a name that lives forever; a development tool may
                        // leak one. The press runs outside any update of the workspace, as a
                        // real key does.
                        let key: &'static str = Box::leak(key.to_owned().into_boxed_str());
                        match Keystroke::parse(key).ok() {
                            Some(keystroke) => {
                                let _ = cx.update_window(window, |_, window, cx| {
                                    window.dispatch_keystroke(keystroke, cx);
                                });
                            }
                            None => eprintln!("no such key {key}"),
                        }
                    }
                }
                // The pointer moved to a point of the window, as the mouse would.
                "hover" => {
                    let at = value
                        .split_once(',')
                        .and_then(|(x, y)| Some(point(px(x.parse().ok()?), px(y.parse().ok()?))));
                    match at {
                        Some(position) => {
                            let _ = cx.update_window(window, |_, window, cx| {
                                window.dispatch_event(
                                    PlatformInput::MouseMove(MouseMoveEvent {
                                        position,
                                        pressed_button: None,
                                        modifiers: Modifiers::default(),
                                    }),
                                    cx,
                                );
                            });
                        }
                        None => eprintln!("hover=X,Y: {value}"),
                    }
                }
                // A turn of the wheel at a point, for what is below a scrolled window's fold.
                "wheel" => {
                    let parts: Vec<f32> = value.split(',').filter_map(|v| v.parse().ok()).collect();
                    let [x, y, dy] = parts[..] else {
                        eprintln!("wheel=X,Y,DY: {value}");
                        continue;
                    };
                    let event = PlatformInput::Scroll(ScrollEvent {
                        position: point(px(x), px(y)),
                        delta: ScrollDelta::Pixels(point(px(0.), px(dy))),
                        ..Default::default()
                    });
                    let _ = cx.update_window(window, |_, window, cx| {
                        window.draw(cx).clear(cx);
                        window.dispatch_event(event, cx);
                    });
                }
                // The left button pressed, moved with it held, or let go at a point.
                "down" | "press" | "move" | "up" => {
                    let at = value
                        .split_once(',')
                        .and_then(|(x, y)| Some(point(px(x.parse().ok()?), px(y.parse().ok()?))));
                    let Some(position) = at else {
                        eprintln!("{name}=X,Y: {value}");
                        continue;
                    };
                    let event = match name {
                        "down" | "press" => PlatformInput::MouseDown(MouseDownEvent {
                            button: MouseButton::Left,
                            position,
                            modifiers: Modifiers::default(),
                            click_count: 1,
                            first_mouse: false,
                        }),
                        "move" => PlatformInput::MouseMove(MouseMoveEvent {
                            position,
                            pressed_button: Some(MouseButton::Left),
                            modifiers: Modifiers::default(),
                        }),
                        _ => PlatformInput::MouseUp(MouseUpEvent {
                            button: MouseButton::Left,
                            position,
                            modifiers: Modifiers::default(),
                            click_count: 1,
                        }),
                    };
                    let _ = cx.update_window(window, |_, window, cx| {
                        // The press is hit against the last frame, so draw the state now.
                        window.draw(cx).clear(cx);
                        window.dispatch_event(event, cx);
                    });
                }
                // Frames drawn back to back, as a mascot's ticks or a fast wheel ask for
                // them, and how long each took to build, lay out and paint.
                "frames" => {
                    let parts: Vec<f32> = value.split(',').filter_map(|v| v.parse().ok()).collect();
                    let (count, wheel) = match parts[..] {
                        [count] => (count as usize, None),
                        [count, x, y, dy] => (count as usize, Some((x, y, dy))),
                        _ => {
                            eprintln!("frames=N[,X,Y,DY]: {value}");
                            continue;
                        }
                    };
                    let mut took = Vec::with_capacity(count);
                    for _ in 0..count {
                        let workspace = workspace.clone();
                        let _ = cx.update_window(window, |_, window, cx| {
                            if let Some((x, y, dy)) = wheel {
                                window.dispatch_event(
                                    PlatformInput::Scroll(ScrollEvent {
                                        position: point(px(x), px(y)),
                                        delta: ScrollDelta::Pixels(point(px(0.), px(dy))),
                                        ..Default::default()
                                    }),
                                    cx,
                                );
                            }
                            workspace.update(cx, |_, cx| cx.notify());
                            let start = std::time::Instant::now();
                            window.draw(cx).clear(cx);
                            took.push(start.elapsed());
                        });
                    }
                    took.sort();
                    if let (Some(first), Some(last)) = (took.first(), took.last()) {
                        let mean = took.iter().sum::<Duration>() / took.len() as u32;
                        // Frames past 8 ms miss a 120 Hz screen's refresh.
                        let slow = took.iter().filter(|took| took.as_millis() >= 8).count();
                        eprintln!(
                            "frames {value}: mean {mean:.2?}, median {:.2?}, p95 {:.2?}, min {first:.2?}, max {last:.2?}, {slow} over 8 ms",
                            took[took.len() / 2],
                            took[took.len() * 95 / 100]
                        );
                    }
                }
                "quit" => break,
                other => {
                    let (other, value) = (other.to_owned(), value.to_owned());
                    let workspace = workspace.clone();
                    let _ = cx.update_window(window, move |_, window, cx| {
                        workspace.update(cx, |ws, cx| act(ws, window, &other, &value, cx));
                    });
                }
            }
        }
        cx.update(|cx| cx.quit());
    })
    .detach();
}

fn act(
    ws: &mut Workspace,
    window: &mut Window,
    name: &str,
    value: &str,
    cx: &mut Context<Workspace>,
) {
    match name {
        "project" => {
            let id = value
                .parse::<usize>()
                .ok()
                .and_then(|n| ws.projects.get(n))
                .map(|project| project.id.clone());
            ws.select_project(id.as_deref(), cx);
        }
        "thread" => {
            let id = value
                .parse::<usize>()
                .ok()
                .and_then(|n| ws.threads.get(n))
                .map(|thread| thread.id.clone());
            if let Some(id) = id {
                ws.open_chat(&id, cx);
            }
        }
        "center" => {
            ws.center = match value {
                "review" => Center::Review,
                "settings" => Center::Settings,
                "customize" | "connectors" => Center::Customize,
                "artifacts" => Center::Artifacts,
                "schedules" => Center::Schedules,
                "archive" => Center::Archive,
                "overview" => {
                    ws.overview.back = Some(Center::Chat);
                    Center::Overview
                }
                "team" => {
                    ws.team_page.back = Some(Center::Chat);
                    Center::Team
                }
                _ => Center::Chat,
            };
            if ws.center == Center::Schedules {
                ws.load_schedules(cx);
            }
            cx.notify();
        }
        "review" => ws.open_review(cx),
        "quiet" => ws.quiet = true,
        // The window's size, as a drag of its edge would set it.
        "size" => match value.split_once('x').map(|(w, h)| (w.parse(), h.parse())) {
            Some((Ok(width), Ok(height))) => window.resize(size(px(width), px(height))),
            _ => eprintln!("size=WIDTHxHEIGHT: {value}"),
        },
        // A turn of the shown chat that began `value` minutes ago and goes on.
        "working" => {
            let minutes: i64 = value.parse().unwrap_or(7);
            if let Some(chat) = ws.shown.clone().and_then(|id| ws.chats.get_mut(&id)) {
                chat.working = true;
                let end = chat.items.len();
                chat.activity_boundaries.push(end);
                chat.boundary_times
                    .push(dusk_protocol::system::now_ms() - minutes * 60_000);
                chat.boundary_spend.push(None);
            }
        }
        "detail" => {
            use crate::modal::detail::Detail;
            let first = |names: Vec<String>| names.into_iter().next();
            let detail = ws.settings.as_ref().and_then(|settings| match value {
                "skill" => first(settings.skills.iter().map(|s| s.name.clone()).collect())
                    .map(|name| Detail::Skill { name, file: None }),
                _ => first(settings.mcp.iter().map(|m| m.name.clone()).collect()).map(Detail::Mcp),
            });
            if let Some(detail) = detail {
                ws.open_detail(detail, cx);
            }
        }
        "settings" => {
            ws.settings_page = match value {
                "ai" | "llm" | "model" | "models" => SettingsPage::Models,
                "voice" => SettingsPage::Voice,
                "chat" => SettingsPage::Chat,
                "safety" | "approvals" => SettingsPage::Approvals,
                "permissions" => SettingsPage::Permissions,
                "web" => SettingsPage::WebAccess,
                "secrets" => SettingsPage::Secrets,
                "limits" => SettingsPage::Limits,
                "me" => SettingsPage::AboutMe,
                "notifications" => SettingsPage::Notifications,
                "vcs" => SettingsPage::VersionControl,
                "sources" => SettingsPage::StoreSources,
                "memory" => SettingsPage::Memory,
                "advanced" => SettingsPage::Advanced,
                "keyboard" => SettingsPage::Keyboard,
                "updates" => SettingsPage::Updates,
                "usage" => SettingsPage::Usage,
                "plugins" => SettingsPage::Plugins,
                _ => SettingsPage::Appearance,
            };
            ws.center = Center::Settings;
            ws.load_settings(cx);
            ws.load_page(ws.settings_page, cx);
        }
        // Types into the settings search, as a person would.
        "find" => {
            let query = value.to_owned();
            ws.settings_find
                .query
                .update(cx, |input, cx| input.set_value(query, window, cx));
        }
        // Opens the Nth hit of the settings search, as a click on it does.
        "hit" => {
            let hits = crate::pages::settings::find::hits(ws, cx);
            match value
                .parse::<usize>()
                .ok()
                .and_then(|n| hits.get(n).copied())
            {
                Some(hit) => ws.open_hit(hit, window, cx),
                None => eprintln!("hit=N: no hit {value}"),
            }
        }
        "shelf" => {
            ws.shelf = match value {
                "skills" => Shelf::Skills,
                "plugins" => Shelf::Plugins,
                "tools" => Shelf::Tools,
                "agents" => Shelf::Agents,
                _ => Shelf::Connectors,
            };
            ws.center = Center::Customize;
            ws.load_settings(cx);
        }
        "artifacts" => {
            ws.center = Center::Artifacts;
            ws.load_outputs(cx);
        }
        "modal" => match value {
            kind if kind.starts_with("source-") => {
                super::sources::open(ws, &kind["source-".len()..], cx)
            }
            "search" => ws.modal = Some(Modal::Search),
            "connect" => ws.modal = Some(Modal::ConnectProvider),
            "project" => ws.open_form(None, window, cx),
            "schedule" => ws.open_schedule_editor(None, window, cx),
            // After `fake=team`: the yes Stop team asks for, members at once and a task's card.
            "team-stop" => ws.ask_stop_team(cx),
            // After `fake=plans`.
            "plan-delete" => {
                if let Some(plan) = ws.plan.plans.first().cloned() {
                    ws.ask_delete_plan(plan, cx);
                }
            }
            "plan-delete-old" => ws.ask_delete_old_plans(cx),
            // The card of task #4, blocked on the lead with a note; #5 failed, with Retry.
            "task-card" => ws.open_task_card("t4", cx),
            "task-card-failed" => ws.open_task_card("t5", cx),
            "team-at-once" => {
                if let Some(team) = ws.overview.team.clone() {
                    ws.ask_team_at_once(&team, cx);
                }
            }
            // The arbiter's window, with a few things said so its timeline has rows.
            "whatsnew" => {
                ws.modal = Some(crate::modal::Modal::WhatsNew {
                    from: Some("0.73.3".to_owned()),
                });
            }
            "arbiter" => {
                use crate::pages::chat::transcript::{CHAT, Exchange, ExchangeKind};
                let Some(thread_id) = ws.shown.clone() else {
                    return;
                };
                if let Some(chat) = ws.chats.get_mut(&thread_id) {
                    let now = std::time::Instant::now();
                    let said = [
                        (
                            2400,
                            CHAT,
                            "Ember-79",
                            ExchangeKind::Asked,
                            "Second design pass on the dashboard. You must edit src/App.jsx and src/index.css.",
                        ),
                        (
                            1900,
                            "Ember-79",
                            CHAT,
                            ExchangeKind::Reported,
                            "finished:\nStatus: done.\n\nPer file:\n- **tailwind.config.js**: palette replaced with the pass-3 tokens",
                        ),
                        (
                            700,
                            "Ember-79",
                            "arbiter",
                            ExchangeKind::Approval,
                            "run `npm run build` in app/frontend",
                        ),
                        (
                            690,
                            "arbiter",
                            "Ember-79",
                            ExchangeKind::Allowed,
                            "A build inside the project folder changes nothing outside it.",
                        ),
                        (
                            40,
                            "arbiter",
                            "Ember-79",
                            ExchangeKind::Denied,
                            "Deleting the lockfile is outside what was asked.",
                        ),
                    ];
                    for (ago, from, to, kind, text) in said {
                        chat.exchanges.push(Exchange {
                            at: now - Duration::from_secs(ago),
                            from: from.into(),
                            to: to.into(),
                            kind,
                            text: text.into(),
                        });
                    }
                }
                ws.modal = Some(Modal::Arbiter { thread_id });
            }
            "agents" => {
                ws.modal = ws
                    .shown
                    .clone()
                    .map(|thread_id| Modal::Agents { thread_id });
            }
            _ => ws.modal = None,
        },
        "picker" => {
            if ws.providers.is_empty() {
                ws.load_models(cx);
            }
            // The mode's button reads the modes as it opens its menu; so does this.
            if ws.settings.is_none() {
                ws.load_settings(cx);
            }
            // The models list of Settings opens as its button does.
            if value == "new" {
                ws.picker = None;
                ws.toggle_default_models(window, cx);
            } else if value == "schedule" {
                // The models list of the scheduled task's window, after `modal=schedule`.
                ws.picker = None;
                let chosen = ws.schedule_model();
                ws.toggle_models_list(Picker::Schedule, Some(&chosen), window, cx);
            } else if let Some(tier) = value
                .strip_prefix("tier:")
                .and_then(dusk_protocol::config::ModelTier::parse)
            {
                ws.picker = None;
                let chosen = ws.status.model_tiers.get(tier).chosen.clone();
                ws.toggle_models_list(Picker::Tier(tier), chosen.as_deref(), window, cx);
            } else {
                ws.picker = None;
                ws.picker_closed = None;
                match value {
                    "mode" => ws.picker = Some(Picker::Mode),
                    "access" => ws.picker = Some(Picker::Access),
                    // As a click opens it: the provider in use unfolded and the search
                    // has the keys, so `key=` steps type into it. `custom` unfolds the
                    // section at the list's end too.
                    other => {
                        ws.custom_open = other == "custom";
                        ws.toggle_models(window, cx);
                    }
                }
            }
            cx.notify();
        }
        "attach" => {
            ws.attach_open = true;
            cx.notify();
        }
        "idle" => {
            let minutes: u64 = value.parse().unwrap_or(10);
            if let Some(past) =
                std::time::Instant::now().checked_sub(Duration::from_secs(minutes * 60))
            {
                ws.last_input = past;
            }
            cx.notify();
        }
        "dawn" => ws.dawn(cx),
        "terminal" => ws.toggle_terminal(window, cx),
        "run" => ws.type_in_terminal(format!("{value}\r").into_bytes(), cx),
        // Cells of a row of the shown shell selected, as a drag would: `select=ROW:FROM-TO`.
        "select" => {
            let cells = value.split_once(':').and_then(|(row, cols)| {
                let (from, to) = cols.split_once('-')?;
                Some((row.parse().ok()?, from.parse().ok()?, to.parse().ok()?))
            });
            match cells {
                Some((row, from, to)) => ws.terminal.select_cells(row, from, to),
                None => eprintln!("select=ROW:FROM-TO: {value}"),
            }
            cx.notify();
        }
        // The removal window at a step or phase; `removed` closes the app as a removal would.
        "uninstall" => ws.dev_uninstall(value, window, cx),
        // Fills the open project form with a name and a folder (`NAME:DIR`) and saves it.
        "add-project" => {
            let (name, dir) = value.split_once(':').unwrap_or((value, value));
            if let Some(Modal::Project(form)) = &ws.modal {
                let (name_field, dir_field) = (form.name.clone(), form.dir.clone());
                name_field.update(cx, |state, cx| state.set_value(name.to_owned(), window, cx));
                dir_field.update(cx, |state, cx| state.set_value(dir.to_owned(), window, cx));
                ws.save_form(cx);
            }
        }
        "type" => {
            ws.edit_draft(
                ws.shown.clone(),
                crate::pages::chat::composer::Change::Replace(value.to_owned()),
                cx,
            );
            cx.notify();
        }
        "menu" => {
            let id = ws.shown.clone().unwrap_or_default();
            match value {
                "path" => ws.path_menu = true,
                "delete" => {
                    ws.modal = Some(Modal::Delete {
                        thread_id: id,
                        title: "Explain get() Function and Risk".into(),
                    })
                }
                "remove-project" => {
                    let kept = dusk_protocol::project::KeptBranch {
                        branch: "agent/fix-login".into(),
                        dir: "/Users/me/code/app-worktrees/agent-fix-login".into(),
                        why: "2 uncommitted files, 1 commit not merged".into(),
                    };
                    ws.modal = Some(Modal::RemoveProject {
                        id: String::new(),
                        removal: dusk_protocol::project::ProjectRemoval {
                            chats: 12,
                            kept: vec![kept],
                        },
                    })
                }
                "rename" => {
                    let title = cx.new(|cx| {
                        let mut input = InputState::new(window, cx);
                        input.set_value("Explain get() Function and Risk", window, cx);
                        input
                    });
                    ws.modal = Some(Modal::Rename {
                        thread_id: id,
                        title,
                    })
                }
                "voice" => {
                    ws.modal = Some(Modal::VoiceMissing {
                        speech: crate::pages::settings::ai::voice::Speech::Recognition,
                    })
                }
                "rollback" => {
                    ws.modal = Some(Modal::Rollback {
                        thread_id: id,
                        sequence: 1,
                        at: 0,
                        text: String::new(),
                    })
                }
                _ => ws.chat_menu = Some((id, point(px(320.), px(300.)))),
            }
            cx.notify();
        }
        "right" => {
            use crate::workspace::Right;
            ws.folded.clear();
            // `right=lower`: the tall upper modules folded, so the lower ones are in sight.
            if value == "lower" {
                ws.folded
                    .extend([Right::Overview, Right::Files, Right::Arbiter]);
            }
            ws.right_hidden = false;
            ws.refresh_inspector(cx);
        }
        // A heavy module of the right column opened as its screen, by its key.
        "screen" => match crate::workspace::Right::ALL
            .into_iter()
            .find(|module| module.key() == value)
        {
            Some(module) => ws.open_right(module, cx),
            None => ws.close_right(cx),
        },
        "fake" if value == "plans" => {
            let plan = |name: &str, bytes: u64, current: bool, finished: bool| {
                dusk_protocol::thread::PlanFile {
                    source_id: format!("plan-{name}"),
                    name: name.to_owned(),
                    bytes,
                    written_at: 0,
                    current,
                    finished,
                }
            };
            ws.plan.text = Some(
                "# Ship the settings profiles\n\n- [x] Read how config layers load\n\
                 - [x] Profiles in their own folders\n- [ ] Switch a chat's profile from \
                 the composer\n- [ ] Migrate the old project layers\n"
                    .to_owned(),
            );
            ws.plan.plans = vec![
                plan("plan.md", 212, true, false),
                plan("settings-scoping.md", 1840, false, false),
                plan("first-pass.md", 960, false, true),
                plan("spike-notes.md", 3120, false, false),
            ];
            ws.plan.chat = ws.shown.clone();
            cx.notify();
        }
        // A board of 200 tasks in the Overview; the next real answer replaces it.
        "fake" if value == "overview" => {
            ws.overview.chat = ws.shown.clone();
            ws.overview.overview = Some(Default::default());
            ws.overview.plan = Some(dusk_protocol::thread::PlanCounts {
                open: 120,
                claimed: 4,
                running: 6,
                blocked: 10,
                review: 5,
                done: 50,
                failed: 5,
            });
            cx.notify();
        }
        // After `fake=chat`: its board cut to three open tasks, so the Todo unfolds in place.
        "fake" if value == "todo-short" => {
            if let Some(chat) = ws.shown.clone().and_then(|id| ws.chats.get_mut(&id)) {
                let mut open = 0;
                for task in &mut chat.tasks {
                    open += usize::from(!task.done);
                    task.done |= open > 3;
                }
            }
            cx.notify();
        }
        "fake" if value == "pulls" => fake_pulls(ws, cx),
        "fake" if value == "chat-pulls" => fake_chat_pulls(ws, cx),
        "fake" if value == "unread" => fake_unread(ws, cx),
        "fake" if value == "archive" => super::archive::fake(ws, cx),
        // Four jobs of the shown chat in the Jobs module, one in each state; `-open`
        // unfolds the failed one with its output.
        "fake" if value == "jobs" || value == "jobs-open" => {
            fake_jobs(ws, value == "jobs-open", cx)
        }
        // What the shown chat runs, handed over and changed, for the Background tasks,
        // Outputs and Changes modules; `session-empty`: nothing of any.
        "fake" if value == "session" || value == "session-empty" => {
            fake_session(ws, value == "session", cx)
        }
        // The shown chat works on a branch of its own in a worktree.
        "fake" if value == "branch" => {
            // A fake chat not in the list (`fake=pulls` shows one) becomes the first listed.
            let listed = ws.threads.iter().any(|t| Some(&t.id) == ws.shown.as_ref());
            if !listed && let Some(first) = ws.threads.first().map(|t| t.id.clone()) {
                if let Some(chat) = ws.shown.take().and_then(|id| ws.chats.remove(&id)) {
                    ws.chats.insert(first.clone(), chat);
                }
                ws.shown = Some(first);
            }
            let shown = ws.shown.clone();
            if let Some(thread) = ws
                .threads
                .iter_mut()
                .find(|t| Some(&t.id) == shown.as_ref())
            {
                thread.branch = Some(dusk_protocol::project::ThreadBranch {
                    branch: "agent/fix-login".to_owned(),
                    base: "main".to_owned(),
                    dir: "/Users/you/code/app-worktrees/agent-fix-login".into(),
                });
            }
            cx.notify();
        }
        "fake" if value == "forge-signin" || value == "forge-unserved" => {
            fake_forge(ws, value == "forge-signin", cx)
        }
        "fake" if value == "plugins" => {
            ws.status.plugin_parts = std::sync::Arc::new(super::plugins::parts());
            ws.status.plugin_buttons = std::sync::Arc::new(super::plugins::buttons());
            cx.notify();
        }
        "plugins" => {
            let (what, arg) = value.split_once(':').unwrap_or((value, ""));
            match what {
                "menu" => ws.toggle_plugins_menu(cx),
                "open" => super::plugins::open(ws, arg, cx),
                // Through the core, from a real plugin's process.
                "real" => {
                    if let Some((plugin, part)) = arg.split_once('/') {
                        let key = crate::plugins::Key {
                            plugin: plugin.into(),
                            part: part.into(),
                        };
                        ws.open_plugin_part(key, cx);
                    }
                }
                "search" => {
                    let search = ws.plugins.search.clone();
                    search.update(cx, |search, cx| {
                        search.set_value(arg.to_owned(), window, cx)
                    });
                }
                "fold" => {
                    let dock = match arg {
                        "bottom" => &mut ws.plugins.bottom,
                        _ => &mut ws.plugins.right,
                    };
                    dock.collapsed = !dock.collapsed;
                }
                // As if the bottom dock's edge were dragged to this height.
                "height" => match arg.parse::<f32>() {
                    Ok(height) => ws.plugins.bottom_height = height,
                    Err(_) => eprintln!("plugins=height wants a number: {arg}"),
                },
                "notice" => ws.plugin_notice("notes", arg, cx),
                other => eprintln!("no such plugins step: {other}"),
            }
            cx.notify();
        }
        "fake" if value.starts_with("blocks") => super::blocks::fake(ws, value, cx),
        "fake" if value.starts_with("diagram") => super::diagrams::fake(ws, value, cx),
        "fake" if value == "mcp" => super::polish::mcp(ws, cx),
        "fake" if value == "queued" => super::polish::queued(ws, window, cx),
        "fake"
            if matches!(
                value,
                "retry"
                    | "unreachable"
                    | "busy-threads"
                    | "limits-high"
                    | "agent-tree"
                    | "long-prompt"
            ) || value.starts_with("activity-") =>
        {
            super::polish::state(ws, value, cx)
        }
        "away" => super::away::step(ws, value, cx),
        "fake" if value == "keys" => super::keys::fake(ws, cx),
        "fake" if value == "keys-show" => super::keys::show(ws, cx),
        "fake" if value.starts_with("chat") => super::polish::fake(ws, value, cx),
        "fake" if value.starts_with("fold-") => {
            if let Ok(percent) = value["fold-".len()..].parse::<f32>() {
                ws.pin_fold(percent / 100.);
            }
            cx.notify();
        }
        "fake" if value.starts_with("goal-") => super::goal::fake(ws, value, cx),
        "fake" if value == "team" || value == "team-ended" => super::team::fake(ws, value, cx),
        "fake" if value == "subagents" || value == "subagents-ended" => {
            super::team::subagents(ws, value, cx)
        }
        "fake" if value == "agent-approvals" => super::team::agent_approvals(ws, cx),
        "fake" if value.starts_with("team-") => super::team_sizes::fake(ws, value, cx),
        // The Team page's layers, and a long plan's done waves shown.
        "layer" => {
            use crate::pages::team::Layer;
            match value {
                "people" => ws.team_page.layer = Layer::People,
                "plan" => ws.team_page.layer = Layer::Plan,
                "unfold" => ws.team_page.unfold = true,
                _ => ws.team_page.layer = Layer::Both,
            }
            cx.notify();
        }
        // The transcript scrolled so its Nth row is at the top.
        "scroll" => {
            ws.list.scroll_to(ListOffset {
                item_ix: value.parse().unwrap_or(0),
                offset_in_item: px(0.),
            });
            cx.notify();
        }
        // The chat's folds, as a click on each would open them.
        "open" => {
            match value {
                "pins" => ws.pins.open = true,
                "plan" => ws.dock.plan_open = true,
                "goal" => ws.dock.goal_open = true,
                "panel" => ws.toggle_panel(cx),
                "done" => ws.todo_done_open = true,
                "finished" => {
                    ws.unfolded_modules.insert(crate::workspace::Right::Jobs);
                }
                other if other.starts_with("models:") => {
                    ws.providers_page.open_models(&other["models:".len()..]);
                }
                other => eprintln!("no such fold: {other}"),
            }
            cx.notify();
        }
        "fake" if value == "store" => super::store::fake(ws, cx),
        // A next message suggested in the shown chat, greyed in its empty box.
        "fake" if value == "next" => {
            use dusk_protocol::thread::ThreadEvent;
            // A home without a provider would show the welcome over the chat.
            ws.welcome.page = None;
            let shown = ws.shown.clone().unwrap_or_default();
            ws.suggestions
                .entry(shown)
                .or_default()
                .hear(&ThreadEvent::NextSuggested {
                    text: "Run the tests and fix whatever fails".into(),
                });
            cx.notify();
        }
        "fake" if value == "suggest" => super::store::suggest(ws, cx),
        "fake" if value == "proposal" => super::blocks::proposals(ws, cx),
        "workshop" => super::store::step(ws, value, window, cx),
        "fake" if value == "limits" => {
            use dusk_protocol::model::{RateLimit, RateLimits};
            ws.status.limits = Some(RateLimits {
                requests: Some(RateLimit {
                    limit: 100,
                    remaining: 35,
                    resets_in: Some(360),
                }),
                tokens: None,
                plan: Vec::new(),
            });
            cx.notify();
        }
        // The Permissions list as a system in that state would give it.
        "fake" if value.starts_with("permissions") => {
            let state = value.strip_prefix("permissions-").unwrap_or("fresh");
            ws.fake_permissions(state);
            cx.notify();
        }
        "fake" if value == "welcome" => {
            ws.providers.clear();
            ws.center = Center::Chat;
            ws.welcome.page = Some(crate::pages::welcome::Page::Hello);
            ws.load_settings(cx);
            cx.notify();
        }
        // Kinds two plugins bring, one signed in to and one with a key, and a saved
        // provider waiting for a plugin, for the connect form; `-waiting`: the sign-in out
        // in the browser.
        "fake" if value.starts_with("connect") => {
            use dusk_protocol::{
                client::{MissingPlugin, PluginKind, SignIn},
                config::ProviderKind,
                plugin::{KindAuth, KindSpec},
            };
            let kind = |id: &str, plugin: &str, title: &str, about: &str, auth| PluginKind {
                id: id.into(),
                plugin: plugin.into(),
                spec: KindSpec {
                    title: title.into(),
                    about: about.into(),
                    api: ProviderKind::Responses,
                    base_url: "https://api.example.com/v1".into(),
                    auth,
                    key_url: Some("https://example.com/keys".into()),
                    usage_url: None,
                    account: false,
                },
                sign_in: match value {
                    "connect-waiting" => SignIn::Waiting,
                    _ => SignIn::SignedOut,
                },
            };
            ws.status.plugin_kinds = vec![
                kind(
                    "chatgpt",
                    "openai",
                    "ChatGPT",
                    "The models of your ChatGPT plan",
                    KindAuth::SignIn,
                ),
                kind("openrouter", "openrouter", "OpenRouter", "", KindAuth::Key),
            ];
            ws.status.missing_plugins = vec![MissingPlugin {
                plugin: Some("openai".into()),
                notice:
                    "Install the OpenAI plugin from the Workshop to keep using your ChatGPT account"
                        .into(),
                providers: vec!["chatgpt".into()],
            }];
            cx.notify();
        }
        // The connect form with a kind chosen, by its id, and an address typed:
        // `connect=openai_compatible:http://localhost:11434/v1`, `connect=chatgpt`.
        "connect" => {
            let (kind, address) = value.split_once(':').unwrap_or((value, ""));
            let kind = serde_json::from_value(kind.into()).unwrap_or_default();
            ws.fill_connect_form(kind, address, window, cx);
        }
        // Two providers, to look at a row's switch and buttons.
        "fake" if value == "providers" => {
            use dusk_protocol::model::ProviderStatus;
            ws.providers = ["chatgpt", "openrouter"]
                .into_iter()
                .map(|name| ProviderStatus {
                    name: name.into(),
                    kind: Default::default(),
                    models: Ok(Vec::new()),
                    balance: None,
                    limits: None,
                    enabled: true,
                    failure: None,
                    hidden: Vec::new(),
                })
                .collect();
            cx.notify();
        }
        // The chatgpt provider with a list of models and one in use at medium effort, to
        // look at the model menu (`picker=model`).
        "fake" if value == "models" => {
            use dusk_protocol::model::{Model, ProviderStatus};
            let model = |id: &str| Model {
                id: id.into(),
                context_window: None,
                max_output: None,
            };
            let names = [
                "gpt-5.6-luna",
                "gpt-5.7-nova",
                "gpt-5.8-vega",
                "gpt-6.1-sol",
                "gpt-6.2-rigel",
                "gpt-6-sol",
                "gpt-6.3-atlas",
            ];
            // A second provider with a long list, and a hidden model in each, for the
            // search and the switches of the settings.
            let routed = [
                "deepseek/deepseek-v4-pro",
                "deepseek/deepseek-v4-flash",
                "qwen/qwen3.5-plus",
                "deepseek/deepseek-v4",
                "deepseek/deepseek-r2",
                "google/gemini-3-pro",
                "google/gemini-3-flash",
                "meta/llama-5-70b",
                "mistral/mistral-large-3",
                "moonshot/kimi-k3",
                "qwen/qwen3.5-coder",
                "qwen/qwen3.5-max",
                "x-ai/grok-5",
                "z-ai/glm-5",
            ];
            ws.providers = vec![
                ProviderStatus {
                    name: "chatgpt".into(),
                    kind: dusk_protocol::config::ProviderKind::Responses,
                    models: Ok(names.into_iter().map(model).collect()),
                    balance: None,
                    limits: None,
                    enabled: true,
                    failure: None,
                    hidden: vec!["gpt-5.6-luna".into()],
                },
                ProviderStatus {
                    name: "openrouter".into(),
                    kind: Default::default(),
                    models: Ok(routed.into_iter().map(model).collect()),
                    balance: None,
                    limits: None,
                    enabled: true,
                    failure: None,
                    hidden: vec!["meta/llama-5-70b".into(), "x-ai/grok-5".into()],
                },
            ];
            ws.status.model = Some("chatgpt/gpt-6.1-sol".into());
            ws.status.effort = Some(dusk_protocol::model::Effort::Medium);
            cx.notify();
        }
        // Two providers with models and the subagent tiers in each state: strong chosen,
        // default left on the chat's model, weak on a provider no longer connected.
        "fake" if value == "tiers" => {
            use dusk_protocol::config::TierState;
            use dusk_protocol::model::{Model, ProviderStatus};
            let provider = |name: &str, ids: &[&str]| ProviderStatus {
                name: name.into(),
                kind: Default::default(),
                models: Ok(ids
                    .iter()
                    .map(|id| Model {
                        id: (*id).into(),
                        context_window: None,
                        max_output: None,
                    })
                    .collect()),
                balance: None,
                limits: None,
                enabled: true,
                failure: None,
                hidden: Vec::new(),
            };
            ws.providers = vec![
                provider("chatgpt", &["gpt-5.5", "gpt-6.1-sol", "gpt-6.2-rigel"]),
                provider(
                    "openrouter",
                    &["deepseek-v4-pro", "deepseek-v4-flash", "qwen3.5-plus"],
                ),
            ];
            ws.status.model = Some("chatgpt/gpt-5.5".into());
            let tiers = &mut ws.status.model_tiers;
            tiers.strong = TierState {
                chosen: Some("openrouter/deepseek-v4-pro".into()),
                missing: false,
            };
            tiers.default = TierState::default();
            tiers.weak = TierState {
                chosen: Some("local/qwen-coder-7b".into()),
                missing: true,
            };
            cx.notify();
        }
        // A user's message with a picture thumbnail under it. The bytes are decoded here
        // in place of the core, so a window with no real chat can show the card.
        "fake" if value == "sentpicture" => {
            use crate::pages::chat::messages::SentPicture;
            use crate::pages::chat::transcript::{Item, Transcript};
            let name = "diagram.png";
            let image = std::sync::Arc::new(Image::from_bytes(ImageFormat::Png, demo_png()));
            let thread_id = "shot".to_owned();
            let mut chat = Transcript::default();
            chat.push(
                Item::User {
                    text: format!(
                        "Here is the layout {}",
                        dusk_protocol::thread::source_tag(name)
                    ),
                    sequence: Some(1),
                    answered: Vec::new(),
                },
                0,
            );
            ws.sent_pictures
                .insert((thread_id.clone(), name.into()), SentPicture::Ready(image));
            ws.chats.insert(thread_id.clone(), chat);
            ws.shown = Some(thread_id);
            ws.center = Center::Chat;
            cx.notify();
        }
        // The same picture large over the window, as a click on the thumbnail opens it.
        "viewer" if value == "picture" => {
            let image = std::sync::Arc::new(Image::from_bytes(ImageFormat::Png, demo_png()));
            ws.open_picture(image.into(), window, cx);
        }
        // The ChatGPT plan's windows, as its sign-in reports them.
        "fake" if value == "plan-limits" => {
            use dusk_protocol::model::{PlanWindow, RateLimits};
            ws.status.usage_url = Some("https://chatgpt.com/codex/settings/usage".into());
            ws.status.model = Some("chatgpt/gpt-6.1-sol".into());
            ws.status.limits = Some(RateLimits {
                requests: None,
                tokens: None,
                plan: vec![
                    PlanWindow {
                        minutes: Some(300),
                        used_percent: 22,
                        resets_in: Some(7_800),
                        ..PlanWindow::default()
                    },
                    PlanWindow {
                        minutes: Some(10_080),
                        used_percent: 64,
                        resets_in: Some(259_200),
                        ..PlanWindow::default()
                    },
                ],
            });
            cx.notify();
        }
        // A NanoGPT subscription and an OpenRouter key with a weekly limit, as their usage
        // endpoints report them: the windows beside each balance, one past the warning share.
        "fake" if value == "usage-windows" => {
            use dusk_protocol::model::{
                Balance, Model, PlanWindow, ProviderStatus, RateLimits, UsageUnit, WindowAmount,
                WindowKind, WindowSource,
            };
            let window = |kind, minutes, (used, limit, unit), resets_in| PlanWindow {
                minutes,
                used_percent: (used * 100 / limit) as u8,
                resets_in,
                kind: Some(kind),
                amount: Some(WindowAmount { used, limit, unit }),
                source: Some(WindowSource::Endpoint),
            };
            let nano = RateLimits {
                requests: None,
                tokens: None,
                plan: vec![
                    window(
                        WindowKind::Daily,
                        Some(1_440),
                        (620_000, 1_000_000, UsageUnit::Tokens),
                        Some(5 * 3_600 + 40 * 60),
                    ),
                    window(
                        WindowKind::Weekly,
                        Some(10_080),
                        (1_860_000, 6_000_000, UsageUnit::Tokens),
                        Some(3 * 86_400 + 4 * 3_600),
                    ),
                    window(
                        WindowKind::Daily,
                        Some(1_440),
                        (9, 10, UsageUnit::Images),
                        Some(5 * 3_600 + 40 * 60),
                    ),
                ],
            };
            let routed = RateLimits {
                plan: vec![window(
                    WindowKind::Weekly,
                    Some(10_080),
                    (42_000, 50_000, UsageUnit::UsdCents),
                    None,
                )],
                ..nano.clone()
            };
            let provider = |name: &str, balance: &str, limits: RateLimits| ProviderStatus {
                name: name.into(),
                kind: Default::default(),
                models: Ok(vec![Model {
                    id: "zai-org/glm-5".into(),
                    context_window: Some(200_000),
                    max_output: None,
                }]),
                balance: Some(Ok(Balance {
                    left: Some(balance.into()),
                    currency: "USD".into(),
                })),
                limits: Some(limits),
                enabled: true,
                failure: None,
                hidden: Vec::new(),
            };
            ws.providers = vec![
                provider("nanogpt", "12.40", nano.clone()),
                provider("openrouter", "80.00", routed),
            ];
            ws.status.model = Some("nanogpt/zai-org/glm-5".into());
            ws.status.limits = Some(nano);
            cx.notify();
        }
        "fake" if value == "plan-unavailable" => {
            ws.status.usage_url = Some("https://chatgpt.com/codex/settings/usage".into());
            ws.status.model = Some("chatgpt/gpt-6.1-sol".into());
            ws.status.limits = None;
            cx.notify();
        }
        "fake" if value == "agents" => {
            use dusk_protocol::{
                model::{ModelEvent, ToolCall},
                thread::ThreadEvent,
            };
            let roles = [
                ("backend-engineer", "Add expiry to the cache"),
                ("web-security-specialist", "Check the cache key handling"),
                ("qa-engineer", "Write tests for expiry"),
                ("code-reviewer", "Review the diff of src/lib.rs"),
                ("sre-engineer", "Measure memory growth"),
                ("docs", "Read the old notes"),
                ("general", "Summarize the findings"),
                ("architect", "Plan the cache layout"),
            ];
            if let Some(chat) = ws.shown.clone().and_then(|id| ws.chats.get_mut(&id)) {
                for (index, (role, task)) in roles.iter().enumerate() {
                    let thread_id = format!("0000000{index}-fake");
                    chat.apply(ThreadEvent::SubagentStarted {
                        call_id: format!("call-{index}"),
                        thread_id: thread_id.clone(),
                        agent: (*role).into(),
                        task: (*task).into(),
                        // The tiers an agent picks: strong for review and plans, weak
                        // for scouting, the chat's model for the rest.
                        effort: match index {
                            3 | 7 => Some(dusk_protocol::model::Effort::High),
                            5 => Some(dusk_protocol::model::Effort::Low),
                            _ => Some(dusk_protocol::model::Effort::Medium),
                        },
                        model: Some(
                            match index {
                                3 | 7 => "chatgpt/gpt-6.1-sol",
                                5 => "openrouter/qwen3.5-plus",
                                _ => "chatgpt/gpt-5.5",
                            }
                            .into(),
                        ),
                        task_id: None,
                    });
                    let inner = match index {
                        1 => Some(ThreadEvent::ToolStarted(ToolCall {
                            id: "t1".into(),
                            name: "search_files".into(),
                            arguments: serde_json::json!({"pattern": "ttl"}),
                        })),
                        2 => Some(ThreadEvent::Model(ModelEvent::Text("fn expired".into()))),
                        3 => Some(ThreadEvent::ToolStarted(ToolCall {
                            id: "t3".into(),
                            name: "run_command".into(),
                            arguments: serde_json::json!({"command": "cargo test"}),
                        })),
                        4 => Some(ThreadEvent::Idle),
                        5 => Some(ThreadEvent::ToolStarted(ToolCall {
                            id: "t5".into(),
                            name: "read_file".into(),
                            arguments: serde_json::json!({"path": "notes.md"}),
                        })),
                        6 => Some(ThreadEvent::Failed("the provider is unavailable".into())),
                        7 => Some(ThreadEvent::ToolStarted(ToolCall {
                            id: "t7".into(),
                            name: "update_plan".into(),
                            arguments: serde_json::json!({}),
                        })),
                        _ => None,
                    };
                    if let Some(event) = inner {
                        chat.apply(ThreadEvent::Subagent {
                            thread_id,
                            event: Box::new(event),
                        });
                    }
                }
            }
            cx.notify();
        }
        "fake" if value.starts_with("agentchat-") => {
            long_agent_chat(ws, value.trim_start_matches("agentchat-"), cx);
        }
        "fake" if value == "agentchat" => {
            // A subagent's chat with a run of steps and an answer, in the window.
            use crate::pages::chat::transcript::Item;
            use dusk_protocol::thread::{Tool, ToolState};
            let step = |index: usize, name: &str, detail: &str| {
                Item::Tool(Tool {
                    call_id: format!("c{index}"),
                    name: name.into(),
                    detail: detail.into(),
                    description: None,
                    arguments: format!("{{\"path\": \"{detail}\"}}"),
                    output: "ok".into(),
                    state: ToolState::Done,
                })
            };
            // A step with long arguments and a multi-line answer, to show the selectable
            // Arguments and Answer cells; it is left unfolded below.
            let long = Item::Tool(Tool {
                call_id: "c0".into(),
                name: "run_command".into(),
                detail: "cargo test -p cache --all-features".into(),
                description: Some("Run every cache test with all features".into()),
                arguments:
                    "{\"command\": \"cargo test -p cache --all-features -- --nocapture expiry\", \
                     \"cwd\": \"/Users/me/work/cache\", \"timeout_ms\": 120000}"
                        .into(),
                output: "running 3 tests\ntest ttl::expires_after_deadline ... ok\n\
                         test ttl::keeps_live_entries ... ok\ntest ttl::evicts_on_read ... ok\n\
                         test result: ok. 3 passed; 0 failed"
                    .into(),
                state: ToolState::Done,
            });
            let mut inner = crate::pages::chat::transcript::Log::default();
            inner.push(
                Item::User {
                    text: "Add expiry to the cache".into(),
                    sequence: Some(1),
                    answered: Vec::new(),
                },
                0,
            );
            inner.push(long, 0);
            inner.push(step(2, "read_file", "src/cache.rs"), 0);
            inner.push(step(2, "search_files", "ttl"), 0);
            inner.push(step(3, "run_command", "cargo test"), 0);
            inner.push(step(4, "run_command", "cargo clippy"), 0);
            inner.push(
                Item::Assistant {
                    text: "Entries now expire after the time set in `ttl`; the tests pass.".into(),
                    // Long enough to scroll, so the copy button rides down the open block.
                    reasoning: (1..=30)
                        .map(|line| {
                            format!(
                                "Line {line}: the entry keeps its deadline beside the value, \
                                 so a read can drop it without a second lookup."
                            )
                        })
                        .collect::<Vec<_>>()
                        .join("\n"),
                },
                0,
            );
            // A picture it showed, whose title and caption select and copy.
            inner.push(
                Item::Image {
                    card: dusk_protocol::tools::Card {
                        id: "0000-face".into(),
                        title: Some("Entry lifetime".into()),
                        description: Some("Stored at t0, readable until t0 + ttl.".into()),
                        ..Default::default()
                    },
                    call_id: None,
                    aside: false,
                },
                0,
            );
            if let Some(chat) = ws.shown.clone().and_then(|id| ws.chats.get_mut(&id)) {
                chat.agent_chats.insert("fake-agent".into(), inner);
            }
            // Unfold the run and its first step, so its Arguments and Answer show.
            use crate::pages::chat::messages::{RUN, STEP};
            ws.unfolded.insert(("fake-agent".into(), 1 | RUN));
            ws.unfolded.insert(("fake-agent".into(), 1 | STEP));
            ws.unfolded.insert(("fake-agent".into(), 6));
            ws.modal = Some(Modal::AgentChat {
                agent: "fake-agent".into(),
                name: "backend-engineer".into(),
            });
            cx.notify();
        }
        "demo" => {
            // A chat that holds a sound card, to look at the player.
            use crate::pages::chat::transcript::{Item, Transcript};
            let mut chat = Transcript::default();
            chat.push(
                Item::User {
                    text: "Say it once more, slower".into(),
                    sequence: Some(1),
                    answered: Vec::new(),
                },
                0,
            );
            chat.push(
                Item::Audio(dusk_protocol::tools::Card {
                    id: "0192-ab".into(),
                    title: Some("scales-voice-b-revised.mp3".into()),
                    mime_type: "audio/mpeg".into(),
                    duration_ms: 6_000,
                    kind: dusk_protocol::tools::CardKind::Audio,
                    ..Default::default()
                }),
                0,
            );
            // A sound the user sent, and work handed to a subagent with its model.
            chat.push(
                Item::User {
                    text: format!(
                        "Compare it with mine {}",
                        dusk_protocol::thread::sound_tag("0192-cd", "/Users/me/voice-take.m4a")
                    ),
                    sequence: Some(2),
                    answered: Vec::new(),
                },
                0,
            );
            chat.push(
                Item::Tool(dusk_protocol::thread::Tool {
                    call_id: "ask-1".into(),
                    name: "ask_agent".into(),
                    detail: "Compare the two takes".into(),
                    description: None,
                    arguments: "{}".into(),
                    output: String::new(),
                    state: dusk_protocol::thread::ToolState::Running,
                }),
                0,
            );
            chat.apply(dusk_protocol::thread::ThreadEvent::SubagentStarted {
                call_id: "ask-1".into(),
                thread_id: "0000000a-fake".into(),
                agent: "general".into(),
                task: "Compare the two takes".into(),
                effort: None,
                model: Some("chatgpt/gpt-5.5".into()),
                task_id: None,
            });
            ws.chats.insert("demo".into(), chat);
            ws.shown = Some("demo".into());
            cx.notify();
        }
        // A chat that exists only in the window, so a profile with no chats can show one.
        "chat" => {
            ws.chats.insert("shot".into(), Default::default());
            ws.shown = Some("shot".into());
            ws.center = Center::Chat;
        }
        "fake" => {
            use dusk_protocol::{
                thread::ThreadEvent,
                tools::{ApprovalRequest, Question, Request},
            };
            if value == "sources" {
                super::sources::fake_sources(ws, cx);
                return;
            }
            let event = match value {
                "question" => ThreadEvent::Question(Question {
                    question: "Which cache should get() use for expired entries?".into(),
                    options: vec![
                        "Remove them when read (recommended)".into(),
                        "Keep them and mark as stale".into(),
                        "Evict on a timer".into(),
                    ],
                    multiple: false,
                }),
                // The chat tells its own model, not the one new chats start with.
                "model-own" => ThreadEvent::ModelSelected {
                    name: "deepseek/deepseek-chat".into(),
                    input_limit: 128_000,
                    effort: Some(dusk_protocol::model::Effort::High),
                },
                "approval-long" => ThreadEvent::Approval(ApprovalRequest {
                    id: 2,
                    request: Request::Command {
                        command: (0..60).fold(
                            "python3 - <<'EOF'\nimport json, pathlib\n".to_owned(),
                            |text, line| {
                                text + &format!(
                                    "print(json.dumps({{'row': {line}, 'path': str(pathlib.Path.cwd() / 'data' / 'part-{line}.json')}}))\n"
                                )
                            },
                        ) + "EOF",
                    },
                    session: None,
                    steps: Vec::new(),
                    diff: None,
                }),
                // A write outside the project, with the change a yes applies.
                "approval-diff" => ThreadEvent::Approval(ApprovalRequest {
                    id: 3,
                    request: Request::Path {
                        path: "/etc/nginx/sites-enabled/cache.conf".into(),
                        write: true,
                    },
                    session: Some("/etc/nginx/sites-enabled".into()),
                    steps: Vec::new(),
                    diff: Some(
                        "@@ -4,7 +4,8 @@\n server {\n     listen 443 ssl;\n     server_name \
                         cache.example.org;\n-    proxy_cache_valid 200 10m;\n+    \
                         proxy_cache_valid 200 60m;\n+    proxy_cache_use_stale updating;\n     \
                         location / {\n         proxy_pass http://127.0.0.1:8080;\n     }\n"
                            .into(),
                    ),
                }),
                _ => ThreadEvent::Approval(ApprovalRequest {
                    id: 1,
                    request: Request::Command {
                        command: "cargo test --workspace".into(),
                    },
                    session: Some("cargo".into()),
                    steps: Vec::new(),
                    diff: None,
                }),
            };
            if let Some(chat) = ws.shown.clone().and_then(|id| ws.chats.get_mut(&id)) {
                chat.apply(event);
            }
            cx.notify();
        }
        "theme" => ws.wear_theme(value, cx),
        "sidebar" => {
            use crate::columns::sidebar::Order;
            let order = if value == "recent" {
                Order::Recent
            } else {
                Order::Project
            };
            ws.list_chats_by(order, cx);
        }
        "welcome" => {
            use crate::pages::welcome::Page;
            match value.split_once(':') {
                Some(("address", address)) => ws.welcome_address(address, window, cx),
                Some(("page", n)) => {
                    let page = n
                        .parse::<usize>()
                        .ok()
                        .and_then(|n| Page::ALL.get(n.checked_sub(1)?));
                    if let Some(page) = page {
                        ws.welcome_go(*page, window, cx);
                    }
                }
                Some(("connected", name)) => ws.welcome_joined(name),
                Some(("customize", _)) => ws.welcome_customize(),
                _ => ws.welcome_go(Page::Model, window, cx),
            }
        }
        "file" => {
            let (path, line) = match value.rsplit_once(':') {
                Some((path, line)) if line.parse::<u32>().is_ok() => (path, line.parse().ok()),
                _ => (value, None),
            };
            ws.open_file(PathBuf::from(path), line, cx);
        }
        other => eprintln!("no such step: {other}"),
    }
}

/// A small PNG for the picture-thumbnail and viewer shots: a soft gradient with a frame.
pub(super) fn demo_png() -> Vec<u8> {
    use image::{ImageFormat, RgbImage};
    let (w, h) = (640u32, 400u32);
    let mut image = RgbImage::from_fn(w, h, |x, y| {
        let r = 40 + (x * 120 / w) as u8;
        let g = 60 + (y * 120 / h) as u8;
        image::Rgb([r, g, 180])
    });
    for x in 0..w {
        for y in [0, 1, h - 2, h - 1] {
            image.put_pixel(x, y, image::Rgb([230, 230, 240]));
        }
    }
    for y in 0..h {
        for x in [0, 1, w - 2, w - 1] {
            image.put_pixel(x, y, image::Rgb([230, 230, 240]));
        }
    }
    let mut bytes = std::io::Cursor::new(Vec::new());
    let _ = image.write_to(&mut bytes, ImageFormat::Png);
    bytes.into_inner()
}

/// A repository whose forge asks to sign in, or has no plugin: the quiet line in Git.
fn fake_forge(ws: &mut Workspace, sign_in: bool, cx: &mut Context<Workspace>) {
    use dusk_protocol::project::{Forge, ForgeSignIn, RepositoryStatus};
    let host = "github.com".to_owned();
    ws.repository = Some(RepositoryStatus {
        repository: "dusk_code".to_owned(),
        branch: Some("main".to_owned()),
        forge: if sign_in {
            Forge::SignIn(ForgeSignIn {
                host,
                plugin: "github".to_owned(),
                hint: "gh auth login".to_owned(),
            })
        } else {
            Forge::Unserved { host, offer: None }
        },
        ..Default::default()
    });
    cx.notify();
}

/// Pull requests in every state, for the Changes module and a chat row's icon.
/// Three loose chats at the top of the list: one unread, one read, one unread whose
/// agent works again, so its ring stands where the dot would be.
fn fake_unread(ws: &mut Workspace, cx: &mut Context<Workspace>) {
    let chats = [
        ("fake-unread", "Answered while you were away", true),
        ("fake-read", "Read and quiet", false),
        ("fake-unread-working", "Unread but at work again", true),
    ];
    for (index, (id, title, unread)) in chats.into_iter().enumerate() {
        ws.threads.insert(
            index,
            dusk_protocol::thread::Thread {
                id: id.to_owned(),
                source: "gui".to_owned(),
                created_at: 0,
                title: Some(title.to_owned()),
                active_at: 0,
                parent_thread_id: None,
                agent: None,
                name: None,
                project: None,
                temporary: false,
                owner: None,
                unread,
                pulls: Vec::new(),
                branch: None,
            },
        );
    }
    let mut working = crate::pages::chat::transcript::Transcript::default();
    working.working = true;
    ws.chats.insert("fake-unread-working".to_owned(), working);
    cx.notify();
}

/// `fake=chat-pulls`: a chat of the chosen project, first in its list, with the three pull
/// requests its agent made, one merged, one open and one closed, and a fourth seen made
/// whose state no forge told yet (`hover=` on the icon shows their card).
fn fake_chat_pulls(ws: &mut Workspace, cx: &mut Context<Workspace>) {
    use dusk_protocol::project::{Checks, PullState, PullStatus, ThreadPull};
    let Some(project) = ws.selected_project().cloned() else {
        eprintln!("fake=chat-pulls needs a project: project=N first");
        return;
    };
    let repository = "example/repo";
    let url = |number: u64| format!("https://github.com/{repository}/pull/{number}");
    let kept = |number: u64, title: &str, state, added, removed| ThreadPull {
        repository: repository.to_owned(),
        number,
        url: url(number),
        pull: Some(PullStatus {
            number,
            title: title.to_owned(),
            state,
            branch: "agent/chat-pulls".to_owned(),
            author: "octo-dev".to_owned(),
            created: None,
            updated: None,
            added,
            removed,
            files: Some(4),
            url: url(number),
            checks_url: String::new(),
            checks: Checks::default(),
        }),
    };
    let pulls = vec![
        kept(
            31,
            "Keep pull requests an agent made for its chat",
            PullState::Merged,
            412,
            37,
        ),
        kept(
            34,
            "Show the state of a pull request not read yet",
            PullState::Open,
            128,
            9,
        ),
        kept(
            33,
            "Try a forge client in the core",
            PullState::Closed,
            905,
            0,
        ),
        ThreadPull {
            repository: repository.to_owned(),
            number: 36,
            pull: None,
            url: url(36),
        },
    ];
    ws.threads.insert(
        0,
        dusk_protocol::thread::Thread {
            id: "fake-chat-pulls".to_owned(),
            source: "gui".to_owned(),
            created_at: 0,
            title: Some("Detect the pull requests of a chat".to_owned()),
            active_at: 0,
            parent_thread_id: None,
            agent: None,
            name: None,
            project: Some(project.dir.to_string_lossy().into_owned()),
            temporary: false,
            owner: None,
            unread: false,
            pulls,
            branch: None,
        },
    );
    cx.notify();
}

fn fake_pulls(ws: &mut Workspace, cx: &mut Context<Workspace>) {
    use dusk_protocol::project::{
        Check, CheckStage, CheckState, Checks, DiffStat, PullState, PullStatus, RepositoryStatus,
        ThreadPull,
    };
    use dusk_protocol::project::{Forge, ForgeStatus};
    let Some(project) = ws.selected_project().cloned() else {
        return;
    };
    let now = crate::columns::inspector::checks::now();
    let pull = |number, title: &str, state, checks: Checks| PullStatus {
        number,
        title: title.to_owned(),
        state,
        branch: "pr-status".to_owned(),
        author: "octo-dev".to_owned(),
        created: Some(now - 4 * 3600 - 60 * number as i64),
        updated: Some(now - 600),
        added: 10 * number,
        removed: 7 * number,
        files: Some(number),
        url: format!("https://github.com/example/repo/pull/{number}"),
        checks_url: format!("https://github.com/example/repo/pull/{number}/checks"),
        checks,
    };
    let check = |name: &str, stage, started: i64, finished: Option<i64>| Check {
        name: name.to_owned(),
        workflow: "ci".to_owned(),
        stage,
        url: "https://github.com/example/repo/actions/runs/1".to_owned(),
        started: Some(now - started),
        finished: finished.map(|ago| now - ago),
    };
    // A list as the core gives it: failed, running, queued, passed, skipped.
    let checks = |passed: u32, running: u32, failed: u32, queued: u32, skipped: u32, state| {
        let mut list = Vec::new();
        for n in 0..failed {
            list.push(check(
                &format!("test (shard {n})"),
                CheckStage::Failed,
                400,
                Some(200),
            ));
        }
        for n in 0..running {
            let name = format!("check (target {n})");
            list.push(check(&name, CheckStage::Running, 192 - 60 * n as i64, None));
        }
        for _ in 0..queued {
            list.push(check("web", CheckStage::Queued, 0, None));
        }
        for name in ["fmt", "deny", "clippy"].iter().take(passed as usize) {
            list.push(check(name, CheckStage::Passed, 400, Some(380)));
        }
        for _ in 0..skipped {
            list.push(check("changes", CheckStage::Skipped, 400, Some(398)));
        }
        Checks {
            total: passed + running + failed + queued + skipped,
            passed,
            running,
            failed,
            state: Some(state),
            list,
        }
    };
    let pulls = vec![
        pull(
            12,
            "Show pull requests and CI in Changes",
            PullState::Open,
            // One of each, so the checks window shows every group.
            checks(4, 2, 1, 1, 1, CheckState::Pending),
        ),
        pull(
            11,
            "Draft: a quieter sidebar",
            PullState::Draft,
            Checks::default(),
        ),
        pull(
            9,
            "Split the forge",
            PullState::Merged,
            checks(10, 0, 0, 0, 0, CheckState::Passing),
        ),
        pull(
            7,
            "Bump parking_lot",
            PullState::Closed,
            checks(8, 0, 2, 0, 1, CheckState::Failing),
        ),
    ];
    // The chat's own list, the first linked first: merged and closed ones stay, one with
    // a long title, and the last not read yet.
    let kept = |number, title: &str, state, checks: Checks| ThreadPull {
        repository: "example/repo".to_owned(),
        number,
        pull: Some(pull(number, title, state, checks)),
        url: format!("https://github.com/example/repo/pull/{number}"),
    };
    let chat_pulls = vec![
        kept(7, "Bump parking_lot", PullState::Closed, Checks::default()),
        kept(
            9,
            "Split the forge",
            PullState::Merged,
            checks(3, 0, 0, 0, 0, CheckState::Passing),
        ),
        kept(
            14,
            "Keep each chat's pull requests, merged ones too, through an undo",
            PullState::Merged,
            checks(3, 0, 0, 0, 0, CheckState::Passing),
        ),
        kept(
            16,
            "Draft: a quieter sidebar",
            PullState::Draft,
            Checks::default(),
        ),
        kept(
            18,
            "Fix the theme",
            PullState::Merged,
            checks(3, 0, 0, 0, 0, CheckState::Passing),
        ),
        kept(
            12,
            "Show pull requests and CI in Changes",
            PullState::Open,
            checks(2, 1, 0, 0, 0, CheckState::Pending),
        ),
        kept(
            21,
            "Chat pull requests in the sidebar",
            PullState::Open,
            checks(3, 0, 0, 0, 0, CheckState::Passing),
        ),
        ThreadPull {
            repository: "example/repo".to_owned(),
            number: 23,
            pull: None,
            url: "https://github.com/example/repo/pull/23".to_owned(),
        },
    ];
    ws.repository = Some(RepositoryStatus {
        repository: "dusk_code".to_owned(),
        branch: Some("pr-status".to_owned()),
        stat: DiffStat {
            files: 23,
            added: 1473,
            removed: 625,
        },
        unavailable: None,
        forge: Forge::Served(Box::new(ForgeStatus {
            plugin: "github".to_owned(),
            name: "GitHub".to_owned(),
            repository: "example/repo".to_owned(),
            pull_prefix: "https://github.com/example/repo/pull/".to_owned(),
            pulls,
            unavailable: None,
        })),
    });
    if let Some(git) = ws.git.as_mut() {
        git.stat = DiffStat {
            files: 23,
            added: 1473,
            removed: 625,
        };
        git.changes = vec![dusk_protocol::project::Change {
            path: "src/lib.rs".to_owned(),
            kind: dusk_protocol::project::ChangeKind::Modified,
            staged: false,
        }];
    }
    ws.threads.insert(
        0,
        dusk_protocol::thread::Thread {
            id: "fake-pulls".to_owned(),
            source: "gui".to_owned(),
            created_at: 0,
            title: Some("Pull request status".to_owned()),
            active_at: 0,
            parent_thread_id: None,
            agent: None,
            name: None,
            project: Some(project.dir.to_string_lossy().into_owned()),
            temporary: false,
            owner: None,
            unread: false,
            pulls: chat_pulls,
            branch: None,
        },
    );
    crate::pages::chat::pull_link::show(ws, cx);
    let mut chat = crate::pages::chat::transcript::Transcript::default();
    chat.extend(
        vec![
            crate::pages::chat::transcript::Item::User {
                text: "Where is https://github.com/example/repo/pull/12 now?".into(),
                sequence: Some(1),
                answered: Vec::new(),
            },
            crate::pages::chat::transcript::Item::Assistant {
                text: "It is open: https://github.com/example/repo/pull/12 builds on \
                   https://github.com/example/repo/pull/9, which is merged. A fork has its own, \
                   https://github.com/someone/fork/pull/3, which stays a plain link."
                    .into(),
                reasoning: String::new(),
            },
        ],
        0,
    );
    let thread_id = ws.shown.clone().unwrap_or_else(|| "shot".to_owned());
    ws.chats.insert(thread_id.clone(), chat);
    ws.shown = Some(thread_id);
    ws.center = crate::workspace::Center::Chat;
    cx.notify();
}

/// `fake=agentchat-N`: a subagent of the shown chat at work, whose chat holds N steps,
/// each after a thought and a short answer, with code and paths, and long wrapped lines last:
/// the window to scroll fast and to time with `frames=`.
fn long_agent_chat(ws: &mut Workspace, count: &str, cx: &mut Context<Workspace>) {
    use crate::pages::chat::transcript::{Item, Log};
    use dusk_protocol::thread::{ThreadEvent, Tool, ToolState};
    let count: usize = count.parse().unwrap_or(300);
    let agent = "fake-long".to_owned();
    let Some(chat) = ws.shown.clone().and_then(|id| ws.chats.get_mut(&id)) else {
        eprintln!("fake=agentchat-N needs a shown chat: chat or fake=chat first");
        return;
    };
    chat.apply(ThreadEvent::SubagentStarted {
        call_id: "call-long".into(),
        thread_id: agent.clone(),
        agent: "backend-engineer".into(),
        task: "Add expiry to the cache".into(),
        effort: Some(dusk_protocol::model::Effort::Medium),
        model: Some("chatgpt/gpt-5.5".into()),
        task_id: None,
    });
    let mut inner = Log::default();
    inner.push(
        Item::User {
            text: "Add expiry to the cache, test it, and say what changed.".into(),
            sequence: Some(1),
            answered: Vec::new(),
        },
        0,
    );
    for step in 0..count {
        let text = match step % 4 {
            0 => format!(
                "Step {step}: `src/cache.rs` keeps the deadline beside the value.\n\n\
                 ```rust\nfn expired(&self, now: Instant) -> bool {{\n    self.deadline <= now\n}}\n```"
            ),
            1 => format!("Reading the tests of step {step}, then running them."),
            _ => String::new(),
        };
        inner.push(
            Item::Assistant {
                text,
                reasoning: format!(
                    "Thought {step}: a read drops an entry past its deadline.\n\
                     The writer sets it from `ttl`; nothing else touches it."
                ),
            },
            0,
        );
        let (name, detail) = match step % 3 {
            0 => ("read_file", format!("src/cache/part_{step}.rs")),
            1 => ("search_files", format!("ttl_{step}")),
            _ => ("run_command", format!("cargo test -p cache step_{step}")),
        };
        inner.push(
            Item::Tool(Tool {
                call_id: format!("long-{step}"),
                name: name.into(),
                detail: detail.clone(),
                description: None,
                arguments: format!("{{\"path\": \"{detail}\"}}"),
                output: "ok".into(),
                state: ToolState::Done,
            }),
            0,
        );
    }
    // Long lines that wrap, as a stack trace does: the row a reader scrolls up inside.
    let trace: Vec<String> = (0..60)
        .map(|line| {
            format!(
                "{line}: 0x108f15734 Builtins_CEntry_Return1_ArgvOnStack_NoBuiltinExit \
                 [/opt/homebrew/Cellar/node/25.9.0_2/lib/libnode.141.dylib] frame {line} of the trace"
            )
        })
        .collect();
    inner.push(
        Item::Assistant {
            text: trace.join("\n\n"),
            reasoning: String::new(),
        },
        0,
    );
    inner.working = true;
    chat.agent_chats.insert(agent.clone(), inner);
    ws.modal = Some(Modal::AgentChat {
        agent,
        name: "backend-engineer".into(),
    });
    cx.notify();
}

fn fake_jobs(ws: &mut Workspace, open: bool, cx: &mut Context<Workspace>) {
    let now = dusk_protocol::system::now_ms();
    let job = |id: &str, name: &str, command: &str, status: &str, ran: i64, done: bool| {
        dusk_protocol::thread::JobInfo {
            job_id: id.to_owned(),
            name: name.to_owned(),
            command: command.to_owned(),
            status: status.to_owned(),
            running: !done,
            stoppable: !done,
            started_at: now - ran,
            finished_at: done.then_some(now - 5_000),
        }
    };
    ws.jobs = vec![
        job(
            "job-1",
            "Build the release binary",
            "cargo build --release -p dusk_desktop",
            "completed",
            182_000,
            true,
        ),
        job(
            "job-2",
            "Run the test suite",
            "cargo test --workspace -- --test-threads 4 2>&1 | tail -40",
            "failed",
            95_000,
            true,
        ),
        job(
            "job-3",
            "Watch the web client",
            "cd projects/clients/browser && trunk watch --release",
            "running",
            41_000,
            false,
        ),
        job(
            "job-4",
            "npm run lint",
            "npm run lint",
            "cancelled",
            12_000,
            true,
        ),
    ];
    // A home without a provider would show the welcome over the chat.
    ws.welcome.page = None;
    ws.job_open = open.then(|| {
        (
            "job-2".to_owned(),
            Some(
                "exit code: 101\nstdout:\nrunning 214 tests\ntest thread::job::tests::a_job_name_is_one_short_line ... ok\n\
                 test runtime::jobs::manager::tests::a_finished_job_is_announced_once ... FAILED\n\
                 test result: FAILED. 213 passed; 1 failed\nstderr:\nerror: test failed, to rerun pass `-p dusk_core --lib`"
                    .to_owned(),
            ),
        )
    });
    cx.notify();
}

/// The shown chat's background tasks, outputs and changes, made up; or none at all.
fn fake_session(ws: &mut Workspace, full: bool, cx: &mut Context<Workspace>) {
    use dusk_protocol::{
        project::{
            ChangeKind, ChatBranch, ChatChanges, Checks, DiffStat, FileDiff, OutputFile,
            OutputKind, PullState, PullStatus, ThreadPull,
        },
        thread::{AgentState, Subagent, transcript::Item},
        tools::{Card, CardKind},
    };
    ws.welcome.page = None;
    if !full {
        ws.jobs.clear();
        ws.job_open = None;
        ws.chat_outputs.clear();
        ws.chat_changes = Some(ChatChanges::default());
        ws.chat_files.clear();
        if let Some(chat) = ws.shown.clone().and_then(|id| ws.chats.get_mut(&id)) {
            chat.agents.clear();
        }
        cx.notify();
        return;
    }
    fake_jobs(ws, false, cx);
    let now = dusk_protocol::system::now_ms();
    let agent =
        |id: &str, name: &str, state: AgentState, team: bool, ran: i64, ago: i64| Subagent {
            thread_id: id.to_owned(),
            name: name.to_owned(),
            role: "general".to_owned(),
            model: None,
            effort: None,
            call_id: format!("call-{id}"),
            task: "Look into it".to_owned(),
            task_id: team.then(|| "t4".to_owned()),
            ended_at: (!state.working()).then_some(now - ago),
            started_at: now - ago - ran,
            running: Vec::new(),
            state,
        };
    let agents = [
        agent(
            "fake-a1",
            "Workshop catalog tolerates",
            AgentState::Thinking,
            false,
            1_212_000,
            0,
        ),
        agent(
            "fake-a2",
            "Ember-0c",
            AgentState::Tool("run_command".into()),
            true,
            39_000,
            0,
        ),
        agent("fake-a3", "Sagan", AgentState::Done, false, 250_000, 60_000),
        agent(
            "fake-a4",
            "Averroes",
            AgentState::Failed,
            true,
            80_000,
            120_000,
        ),
    ];
    let home = ws.home.clone();
    let file = |path: &str, kind, ago: i64| OutputFile {
        path: home.join(path),
        kind,
        preview: Default::default(),
        bytes: 2048,
        modified: now - ago,
    };
    ws.chat_outputs = vec![
        file("code/app/docs/release-notes.md", OutputKind::Text, 60_000),
        file(
            "code/app/exports/usage-report.pdf",
            OutputKind::Document,
            300_000,
        ),
        file("code/app/src/cache/expiry.rs", OutputKind::Text, 900_000),
        file("Desktop/chart.png", OutputKind::Image, 1_800_000),
    ];
    if let Some(chat) = ws.shown.clone().and_then(|id| ws.chats.get_mut(&id)) {
        for agent in agents {
            chat.agents.insert(agent.thread_id.clone(), agent);
        }
        chat.push(
            Item::Image {
                card: Card {
                    id: "0a1b2c3d".into(),
                    title: Some("Login flow".into()),
                    kind: CardKind::Image,
                    ..Card::default()
                },
                call_id: Some("call-show".into()),
                aside: false,
            },
            now - 120_000,
        );
    }
    let pull = |number: u64, title: &str, state, branch: &str| ThreadPull {
        repository: "example/app".to_owned(),
        number,
        url: format!("https://github.com/example/app/pull/{number}"),
        pull: Some(PullStatus {
            number,
            title: title.to_owned(),
            state,
            branch: branch.to_owned(),
            author: "octo-dev".to_owned(),
            created: None,
            updated: None,
            added: 44 * number,
            removed: 23 * number,
            files: Some(number),
            url: format!("https://github.com/example/app/pull/{number}"),
            checks_url: String::new(),
            checks: Checks::default(),
        }),
    };
    let changed = |path: &str, kind, added, removed| FileDiff {
        path: path.to_owned(),
        kind,
        added,
        removed,
        binary: false,
        hunks: Vec::new(),
    };
    ws.chat_files = vec![
        changed("src/cache/expiry.rs", ChangeKind::Modified, 31, 12),
        changed("src/cache/mod.rs", ChangeKind::Modified, 4, 11),
        changed("docs/release-notes.md", ChangeKind::Added, 9, 0),
    ];
    ws.chat_changes = Some(ChatChanges {
        branches: vec![
            ChatBranch {
                branch: Some("main".to_owned()),
                base: None,
                dir: ws.project_dir().unwrap_or_else(|| home.join("code/app")),
                stat: DiffStat {
                    files: 3,
                    added: 44,
                    removed: 23,
                },
            },
            ChatBranch {
                branch: Some("agent/cache-expiry".to_owned()),
                base: Some("main".to_owned()),
                dir: home.join("code/app-worktrees/agent-cache-expiry"),
                stat: DiffStat {
                    files: 9,
                    added: 177,
                    removed: 50,
                },
            },
        ],
        pulls: vec![
            pull(
                3,
                "Expire cached sessions after a day",
                PullState::Open,
                "agent/cache-expiry",
            ),
            pull(
                2,
                "Measure the cache's memory",
                PullState::Merged,
                "agent/measure",
            ),
            ThreadPull {
                repository: "example/app".to_owned(),
                number: 4,
                url: "https://github.com/example/app/pull/4".to_owned(),
                pull: None,
            },
        ],
    });
    cx.notify();
}
