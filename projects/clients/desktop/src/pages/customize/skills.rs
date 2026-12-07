//! Skills grouped by the pack they came in, each pack with its own switch and the mark
//! Official when duskcode made it; the user's own skills last. A row opens the skill's
//! sheet. Its Workshop offers single skills and packs; a pack's skills show here once it is
//! installed.

use crate::ui::Reported;
use dusk_protocol::{
    catalog::{SkillInfo, SkillPack},
    client::Switch as CoreSwitch,
    config::Settings,
    plugin::Tier,
};
use gpui_kit::{
    component::{ActiveTheme, switch::Switch, tooltip::Tooltip},
    prelude::FluentBuilder,
    *,
};

use super::{
    card, grid, matches,
    plugins::{Scope, workshop},
};
use crate::{
    modal::detail::Detail,
    ui::{Type, size},
    workspace::Workspace,
};

pub fn installed(
    ws: &Workspace,
    settings: &Settings,
    query: &str,
    cx: &mut Context<Workspace>,
) -> Div {
    let shown: Vec<&SkillInfo> = settings
        .skills
        .iter()
        .filter(|skill| {
            matches(
                query,
                &[
                    &skill.name,
                    &skill.description,
                    skill.source.as_deref().unwrap_or_default(),
                ],
            )
        })
        .collect();
    if shown.is_empty() {
        return if query.is_empty() {
            div().child(workshop::nothing_installed(Scope::Skills, cx))
        } else {
            div().child(crate::ui::empty(
                gpui_kit::component::IconName::Search,
                "No skill matches that word.",
                Some(super::clear_search("skills-empty-clear", cx)),
                cx,
            ))
        };
    }
    // Until the packs are read, any skill would show as the user's own.
    let Some(packs) = ws.workshop.packs.as_deref() else {
        return div().child(crate::ui::widgets::muted("Loading...", cx));
    };
    // duskcode's own packs first; the core's order otherwise.
    let mut ordered: Vec<&SkillPack> = packs.iter().collect();
    ordered.sort_by_key(|pack| !pack.official);
    let mut page = div().flex().flex_col().gap(px(size::GAP_XL));
    for pack in ordered {
        let skills: Vec<&SkillInfo> = shown
            .iter()
            .copied()
            .filter(|skill| pack.skills.iter().any(|own| own.name == skill.name))
            .collect();
        if !skills.is_empty() {
            page = page.child(section(Some(pack), &skills, cx));
        }
    }
    let loose: Vec<&SkillInfo> = shown
        .iter()
        .copied()
        .filter(|skill| {
            !packs
                .iter()
                .any(|pack| pack.skills.iter().any(|own| own.name == skill.name))
        })
        .collect();
    if !loose.is_empty() {
        page = page.child(section(None, &loose, cx));
    }
    page
}

/// A pack's head over a card of its skills; with no pack, the user's own skills.
fn section(pack: Option<&SkillPack>, skills: &[&SkillInfo], cx: &mut Context<Workspace>) -> Div {
    let muted = cx.theme().muted_foreground;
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
    let id = pack.map_or("loose", |pack| pack.name.as_str()).to_owned();
    let mut head = div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(size::GAP_S))
        .px(px(size::GAP_XS))
        .child(
            div()
                .id(SharedString::from(format!("skill-pack-title-{id}")))
                .body()
                .font_weight(FontWeight::SEMIBOLD)
                .truncate()
                .child(title)
                .tooltip(move |window, cx| Tooltip::new(about.clone()).build(window, cx)),
        )
        .when(pack.is_some_and(|pack| pack.official), |head| {
            head.child(workshop::tier::mark(Tier::Official, cx))
        });
    let on = match pack {
        Some(pack) => pack.skills.iter().filter(|skill| skill.enabled).count(),
        None => skills.iter().filter(|skill| skill.enabled).count(),
    };
    let count = match pack {
        Some(pack) => pack.skills.len(),
        None => skills.len(),
    };
    let off = pack.is_some_and(|pack| !pack.enabled);
    head = head
        .child(div().meta().text_color(muted).child(match off {
            true => "Off: its skills are hidden".to_owned(),
            false => format!("{on} of {count} on"),
        }))
        .child(div().flex_1());
    if let Some(pack) = pack {
        let name = pack.name.clone();
        head = head.child(
            Switch::new(SharedString::from(format!("skill-pack-{}", pack.name)))
                .checked(pack.enabled)
                .tooltip("Off hides all its skills")
                .on_click(cx.listener(move |ws, on: &bool, _, cx| {
                    crate::ui::reported::report("customize.switch_skill_pack", cx);
                    ws.pack_switch(CoreSwitch::SkillPack(name.clone()), *on, cx)
                })),
        );
    }
    let mut rows = grid(cx);
    for skill in skills {
        // The skill's own switch, whatever its pack's.
        let enabled = pack
            .and_then(|pack| pack.skills.iter().find(|own| own.name == skill.name))
            .map_or(skill.enabled, |own| own.enabled);
        rows = rows.child(row(pack, skill, enabled, cx));
    }
    div()
        .flex()
        .flex_col()
        .gap(px(size::GAP_S))
        .child(head)
        .child(rows.when(off, |rows| rows.opacity(0.55)))
}

fn row(
    pack: Option<&SkillPack>,
    skill: &SkillInfo,
    enabled: bool,
    cx: &mut Context<Workspace>,
) -> Stateful<Div> {
    let danger = cx.theme().danger;
    // The pack is the context, so a skill goes by its own name.
    let short = pack
        .and_then(|pack| skill.name.strip_prefix(&format!("{}/", pack.name)))
        .unwrap_or(&skill.name)
        .to_owned();
    let open = skill.name.clone();
    let switched = skill.name.clone();
    card::render(
        card::Card {
            id: SharedString::from(format!("skill-card-{}", skill.name)),
            name: short,
            kind: String::new(),
            description: skill
                .problem
                .clone()
                .unwrap_or_else(|| skill.description.clone()),
            state: skill
                .problem
                .as_ref()
                .map(|_| ("Problem".to_owned(), danger)),
            icon: None,
        },
        Switch::new(SharedString::from(format!("skill-{}", skill.name)))
            .checked(enabled)
            .on_click(cx.listener(move |ws, on: &bool, _, cx| {
                crate::ui::reported::report("customize.switch_skill", cx);
                ws.pack_switch(CoreSwitch::Skill(switched.clone()), *on, cx)
            })),
        cx,
    )
    .on_press(
        "customize.open_skill",
        cx.listener(move |ws, _, _, cx| {
            ws.open_detail(
                Detail::Skill {
                    name: open.clone(),
                    file: None,
                },
                cx,
            );
        }),
    )
}
