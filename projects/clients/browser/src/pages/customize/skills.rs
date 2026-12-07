//! Skills grouped by the pack they came in, each pack with its own switch and the mark
//! Official when duskcode made it; the user's own skills last. A tile opens the skill's
//! sheet, whose Edit opens its file. Skill text is drawn as text nodes only.

use super::editor::Editor;
use crate::{
    api,
    ui::{Icon, IconName, Switch, run},
};
use dusk_protocol::{
    catalog::{NodeText, SkillInfo, SkillPack, split_front_matter},
    client::Switch as Flag,
    config::Settings,
    plugin::{Scope, Tier},
};
use leptos::prelude::*;

#[component]
pub fn Skills(
    panel: RwSignal<Option<Settings>>,
    reload: impl Fn() + Clone + Send + Sync + 'static,
    discover: RwSignal<Option<bool>>,
) -> impl IntoView {
    let open = RwSignal::new(None::<String>);
    let text = RwSignal::new(String::new());
    let sheet = RwSignal::new(None::<NodeText>);
    let packs = RwSignal::new(None::<Vec<SkillPack>>);
    // Read again whenever the settings are: the packs change with the skills, by a
    // switch, a store install or a folder added by hand.
    Effect::new(move |_| {
        panel.track();
        run(api::skill_packs(), move |list| packs.set(Some(list)));
    });
    let changed = reload;
    view! {
        {move || panel.get().map(|p| {
            if p.skills.is_empty() {
                return super::workshop::nothing_installed(Scope::Skills, discover).into_any();
            }
            // Until the packs are read, any skill would show as the user's own.
            let Some(packs) = packs.get() else {
                return view! { <p class="muted">"Loading..."</p> }.into_any();
            };
            let mut ordered: Vec<&SkillPack> = packs.iter().collect();
            // duskcode's own packs first; the core's order otherwise.
            ordered.sort_by_key(|pack| !pack.official);
            let mut sections: Vec<AnyView> = ordered
                .into_iter()
                .filter_map(|pack| {
                    let skills: Vec<SkillInfo> = p
                        .skills
                        .iter()
                        .filter(|skill| pack.skills.iter().any(|own| own.name == skill.name))
                        .cloned()
                        .collect();
                    (!skills.is_empty())
                        .then(|| section(Some(pack), skills, changed.clone(), sheet))
                })
                .collect();
            let loose: Vec<SkillInfo> = p
                .skills
                .iter()
                .filter(|skill| {
                    !packs
                        .iter()
                        .any(|pack| pack.skills.iter().any(|own| own.name == skill.name))
                })
                .cloned()
                .collect();
            if !loose.is_empty() {
                sections.push(section(None, loose, changed.clone(), sheet));
            }
            view! { <div class="skill-packs">{sections}</div> }.into_any()
        })}
        {move || sheet.get().map(|node| skill_sheet(node, packs, sheet, open, text))}
        {move || open.get().map(|name| {
            let saved = name.clone();
            view! {
                <Editor title=format!("Skill {name}") text
                    save=move |t| { let saved = saved.clone(); run(async move { api::save_skill(&saved, t).await }, |_| ()); }
                    close=move || open.set(None) />
            }
        })}
    }
}

/// A pack's head over its skills' tiles; with no pack, the user's own skills.
fn section(
    pack: Option<&SkillPack>,
    skills: Vec<SkillInfo>,
    changed: impl Fn() + Clone + Send + Sync + 'static,
    sheet: RwSignal<Option<NodeText>>,
) -> AnyView {
    let (title, about) = match pack {
        Some(pack) if pack.builtin => (
            "Duskcode".to_owned(),
            "The skills that come with duskcode.".to_owned(),
        ),
        Some(pack) => (
            Some(pack.title.clone())
                .filter(|title| !title.is_empty())
                .unwrap_or_else(|| pack.name.clone()),
            Some(pack.description.clone())
                .filter(|text| !text.is_empty())
                .unwrap_or_else(|| format!("The folder {}", pack.name)),
        ),
        None => (
            "Your skills".to_owned(),
            "Skills in no pack, such as the ones you wrote.".to_owned(),
        ),
    };
    let official = pack.is_some_and(|pack| pack.official);
    let off = pack.is_some_and(|pack| !pack.enabled);
    let (on, count) = match pack {
        Some(pack) => (
            pack.skills.iter().filter(|skill| skill.enabled).count(),
            pack.skills.len(),
        ),
        None => (
            skills.iter().filter(|skill| skill.enabled).count(),
            skills.len(),
        ),
    };
    let state = match off {
        true => "Off: its skills are hidden".to_owned(),
        false => format!("{on} of {count} on"),
    };
    let switch = pack.map(|pack| {
        let (name, changed) = (pack.name.clone(), changed.clone());
        let label = format!("Pack {title}");
        view! {
            <span title="Off hides all its skills">
                <Switch on=pack.enabled label change=move |on| {
                    let (name, changed) = (name.clone(), changed.clone());
                    run(api::switch(Flag::SkillPack(name), on), move |()| changed());
                } />
            </span>
        }
    });
    let prefix = pack.map(|pack| format!("{}/", pack.name));
    let tiles = skills
        .into_iter()
        .map(|skill| {
            // The skill's own switch, whatever its pack's.
            let enabled = pack
                .and_then(|pack| pack.skills.iter().find(|own| own.name == skill.name))
                .map_or(skill.enabled, |own| own.enabled);
            let short = prefix
                .as_deref()
                .and_then(|prefix| skill.name.strip_prefix(prefix))
                .unwrap_or(&skill.name)
                .to_owned();
            let (toggle, opened, changed) = (skill.name.clone(), skill.name.clone(), changed.clone());
            let show = move || {
                let name = opened.clone();
                run(async move { api::skill(&name).await }, move |node| sheet.set(Some(node)));
            };
            let keyed = show.clone();
            view! {
                <div class="card-tile skill-tile clickable" role="button" tabindex="0"
                    data-ui="customize.open_skill" on:click=move |_| show()
                    on:keydown=move |ev| if ev.key() == "Enter" { keyed() }>
                    <div class="tile-head">
                        <b class="tile-name">{short}</b>
                        // Neither a click nor Enter on the switch opens the sheet.
                        <span data-ui="customize.switch_skill" on:click=|ev| ev.stop_propagation()
                            on:keydown=|ev| ev.stop_propagation()>
                            <Switch on=enabled label=format!("Skill {}", skill.name) change=move |on| {
                                let (toggle, changed) = (toggle.clone(), changed.clone());
                                run(api::switch(Flag::Skill(toggle), on), move |()| changed());
                            } />
                        </span>
                    </div>
                    {match skill.problem.clone() {
                        Some(problem) => view! { <p class="bad">{problem}</p> }.into_any(),
                        None => view! { <p class="muted">{skill.description.clone()}</p> }.into_any(),
                    }}
                </div>
            }
        })
        .collect_view();
    view! {
        <section class="skill-pack" class:off=off>
            <div class="skill-pack-head">
                <b title=about>{title}</b>
                {official.then(|| super::workshop::card::mark(Tier::Official))}
                <span class="muted">{state}</span>
                <span class="grow"></span>
                {switch}
            </div>
            <div class="cards">{tiles}</div>
        </section>
    }
    .into_any()
}

/// A skill's sheet: when the agent reaches for it, where it comes from, the files beside
/// it and its instructions.
fn skill_sheet(
    node: NodeText,
    packs: RwSignal<Option<Vec<SkillPack>>>,
    sheet: RwSignal<Option<NodeText>>,
    open: RwSignal<Option<String>>,
    text: RwSignal<String>,
) -> AnyView {
    let close = move || sheet.set(None);
    // Focused when it opens, so Escape closes it before anything is clicked.
    let dialog = NodeRef::<leptos::html::Div>::new();
    dialog.on_load(|element| {
        let _ = element.focus();
    });
    let field = |key: &str| {
        node.metadata
            .iter()
            .find(|(field, _)| field == key)
            .map(|(_, value)| value.clone())
            .filter(|value| !value.is_empty())
    };
    let pack = packs.with_untracked(|packs| {
        packs
            .iter()
            .flatten()
            .find(|pack| pack.skills.iter().any(|skill| skill.name == node.name))
            .map(|pack| match pack.builtin {
                true => "Duskcode".to_owned(),
                false if pack.title.is_empty() => pack.name.clone(),
                false => pack.title.clone(),
            })
    });
    let (source, mut author) = (field("source"), field("author"));
    // The author goes unsaid when it is the source again.
    if author == source {
        author = None;
    }
    let facts = [
        ("Source", source),
        ("Author", author),
        ("Pack", pack),
        ("License", field("license")),
        ("Version", field("version")),
    ]
    .into_iter()
    .filter_map(|(key, value)| Some((key, value?)))
    .map(|(key, value)| view! { <dt class="muted">{key}</dt><dd>{value}</dd> })
    .collect::<Vec<_>>();
    let facts =
        (!facts.is_empty()).then(|| view! { <h4>"About"</h4><dl class="skill-facts">{facts}</dl> });
    let when = field("description").unwrap_or_else(|| "Its file gives no description.".to_owned());
    let body = split_front_matter(&node.text)
        .map_or(node.text.as_str(), |(_, body)| body)
        .trim()
        .to_owned();
    let files = (!node.files.is_empty()).then(|| {
        let files = node
            .files
            .iter()
            .map(|file| view! { <li>{file.clone()}</li> })
            .collect_view();
        view! { <h4>"Files"</h4><ul class="skill-files">{files}</ul> }
    });
    let (name, whole) = (node.name.clone(), node.text.clone());
    view! {
        <div class="overlay" on:click=move |_| close()>
            <div class="window skill-sheet" node_ref=dialog role="dialog" aria-modal="true" aria-label=node.name.clone()
                tabindex="-1" on:click=|ev| ev.stop_propagation()
                on:keydown=move |ev| if ev.key() == "Escape" { close() }>
                <div class="window-head"><b>{node.name.clone()}</b><span class="grow"></span>
                    <button class="ghost" data-ui="customize.edit_skill" on:click=move |_| {
                        text.set(whole.clone());
                        open.set(Some(name.clone()));
                        close();
                    }>"Edit"</button>
                    <button class="icon" aria-label="Close" data-ui="customize.close_skill" on:click=move |_| close()><Icon name=IconName::Close /></button></div>
                <div class="skill-sheet-body">
                    <h4>"When it is used"</h4>
                    <p>{when}</p>
                    {facts}
                    {files}
                    <h4>"Instructions"</h4>
                    <pre class="skill-text">{body}</pre>
                </div>
            </div>
        </div>
    }
    .into_any()
}
