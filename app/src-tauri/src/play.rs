//! How to play the followed build, act by act: what each skill is for and a
//! short rotation for packs, bosses and trouble. The researched guide's own
//! words come first (its act notes, its skill notes, its boss rotation); the
//! skill coach's rotations when it was asked about that act; else rotations
//! read from the game data (a skill's tags say whether it's a buff, a curse,
//! a movement skill, an area hit…).

use lifeline_data::game::Gem;
use lifeline_data::GameData;
use lifeline_model::{usable_skills, Archetype, BuildDesign, SpecStage};
use lifeline_pob::PobBuild;
use serde_json::{json, Value};

use crate::state::AppState;

/// What a skill does in a fight.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Role {
    /// The build's main skill (from the guide).
    Main,
    Clear,
    Single,
    /// Curses and marks.
    Debuff,
    Warcry,
    /// A buff you press for a fight (not kept on).
    Burst,
    Movement,
    /// Pressed to avoid a hit (the guide says so).
    Defence,
    /// Kept on: auras, heralds, persistent buffs, Spirit gems.
    AlwaysOn,
    Minion,
    Other,
}

impl Role {
    fn label(self) -> &'static str {
        match self {
            Role::Main => "Main skill",
            Role::Clear => "Clear",
            Role::Single => "Single target",
            Role::Debuff => "Curse / mark",
            Role::Warcry => "Warcry",
            Role::Burst => "Burst buff",
            Role::Movement => "Movement",
            Role::Defence => "Defence",
            Role::AlwaysOn => "Always on",
            Role::Minion => "Minions",
            Role::Other => "Utility",
        }
    }
}

fn has(g: &Gem, tag: &str) -> bool {
    g.tags.iter().any(|t| t.eq_ignore_ascii_case(tag))
}

/// A skill's role from its game-data tags (`main` = it's the guide's main skill).
fn role_of(g: Option<&Gem>, main: bool) -> Role {
    let Some(g) = g else { return if main { Role::Main } else { Role::Other } };
    if has(g, "minion") {
        return Role::Minion;
    }
    if has(g, "persistent") || g.kind == "spirit" || has(g, "herald") || has(g, "aura") {
        return Role::AlwaysOn;
    }
    if main {
        return Role::Main;
    }
    if has(g, "curse") || has(g, "mark") {
        return Role::Debuff;
    }
    if has(g, "warcry") {
        return Role::Warcry;
    }
    if has(g, "travel") {
        return Role::Movement;
    }
    if has(g, "buff") {
        return Role::Burst;
    }
    let hits = has(g, "attack") || has(g, "spell");
    if hits && ["area", "chaining", "nova", "projectile", "sustained"].iter().any(|t| has(g, t)) {
        return Role::Clear;
    }
    if hits {
        return Role::Single;
    }
    Role::Other
}

/// The guide's own word on a skill's job, when its note gives one.
fn role_from_note(note: &str, tags: Role) -> Role {
    let n = note.to_lowercase();
    if matches!(tags, Role::AlwaysOn | Role::Minion | Role::Main) {
        tags
    } else if n.contains("defensive") || n.starts_with("defence") || n.contains("before a big hit") {
        Role::Defence
    } else if n.starts_with("boss skill") {
        Role::Single
    } else if n.starts_with("clear") || n.contains("your clear skill") {
        Role::Clear
    } else {
        tags
    }
}

/// A note that only says nothing changed.
fn filler(note: &str) -> bool {
    let n = note.trim().trim_end_matches('.').to_lowercase();
    n.is_empty() || n == "unchanged" || n == "final setup" || n == "same as before"
}

/// The guide's act step for `stage`.
fn act_step<'a>(a: Option<&'a Archetype>, stage: &str) -> Option<&'a lifeline_model::catalog::ActStep> {
    a?.act_plan.iter().find(|x| x.stage.eq_ignore_ascii_case(stage))
}

/// The guide's note on a skill: this act's, else the latest act before it
/// that mentions the skill.
fn skill_note(a: Option<&Archetype>, stage_index: usize, chosen: &[&SpecStage], gem: &str) -> Option<String> {
    let a = a?;
    chosen[..=stage_index].iter().rev().find_map(|st| {
        act_step(Some(a), &st.stage)?
            .skills
            .iter()
            .find(|s| s.gem.eq_ignore_ascii_case(gem))
            .map(|s| s.note.trim().to_owned())
            .filter(|n| !filler(n))
    })
}

/// "A, B and C".
fn and_list(names: &[&str]) -> String {
    match names {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

struct Skill<'a> {
    name: String,
    role: Role,
    gem: Option<&'a Gem>,
    /// The guide calls it the clear skill.
    clears: bool,
}

/// Rotations read from the roles: packs, bosses, always on, trouble.
fn auto_rotations(skills: &[Skill]) -> Vec<Value> {
    let of = |r: Role| skills.iter().filter(|s| s.role == r).map(|s| s.name.as_str()).collect::<Vec<_>>();
    let (main, single) = (of(Role::Main), of(Role::Single));
    // The guide's clear skill first.
    let mut clear: Vec<&Skill> = skills.iter().filter(|s| s.role == Role::Clear).collect();
    clear.sort_by_key(|s| !s.clears);
    let clear: Vec<&str> = clear.iter().map(|s| s.name.as_str()).collect();
    let defence = of(Role::Defence);
    let (debuff, warcry, burst, movement) = (of(Role::Debuff), of(Role::Warcry), of(Role::Burst), of(Role::Movement));
    let (always, minions) = (of(Role::AlwaysOn), of(Role::Minion));
    // A movement skill that hits (Shroud, Leap Slam) opens a fight; one that
    // doesn't only gets you out.
    let hitting_move: Vec<&str> = skills
        .iter()
        .filter(|s| s.role == Role::Movement && s.gem.is_some_and(|g| has(g, "attack") || has(g, "spell")))
        .map(|s| s.name.as_str())
        .collect();
    let mut out = Vec::new();

    let mut packs = Vec::new();
    if let Some(m) = hitting_move.first() {
        packs.push(format!("{m} in beside the pack"));
    }
    if let Some(w) = warcry.first() {
        packs.push(format!("{w} as they close in"));
    }
    match (clear.first(), main.first()) {
        (Some(c), _) => packs.push(format!("{c} to clear")),
        (None, Some(m)) => packs.push(format!("{m} to clear")),
        _ => {}
    }
    if let Some(c) = clear.get(1) {
        packs.push(format!("{c} for what's left"));
    }
    if !packs.is_empty() {
        out.push(json!({"situation": "Packs", "steps": packs}));
    }

    let mut boss = Vec::new();
    if !debuff.is_empty() {
        boss.push(format!("{} on the boss first", and_list(&debuff)));
    }
    if let Some(w) = warcry.first() {
        boss.push(format!("{w} before you hit"));
    }
    if !burst.is_empty() {
        boss.push(format!("{} when it's ready", and_list(&burst)));
    }
    let dps: Vec<&str> = main.iter().chain(&single).copied().take(2).collect();
    match dps.as_slice() {
        [] => {
            if let Some(c) = clear.first() {
                boss.push(format!("{c} on the boss"));
            }
        }
        [one] => boss.push(format!("{one}: your damage, keep pressing it")),
        many => boss.push(format!("{}: your damage", and_list(many))),
    }
    boss.push("Dodge roll every telegraphed slam; hit again after it lands".into());
    out.push(json!({"situation": "Bosses", "steps": boss}));

    let mut on = Vec::new();
    if !always.is_empty() {
        let verb = if always.len() == 1 { "it reserves" } else { "they reserve" };
        on.push(format!("{}: turn on once, {verb} Spirit", and_list(&always)));
    }
    if !minions.is_empty() {
        on.push(format!("{}: keep them summoned; resummon after a death", and_list(&minions)));
    }
    if !on.is_empty() {
        out.push(json!({"situation": "Always on", "steps": on}));
    }

    let mut trouble = Vec::new();
    if !defence.is_empty() {
        trouble.push(format!("{} before a big hit", and_list(&defence)));
    }
    trouble.push("Dodge roll out first, then drink a life flask early".to_owned());
    if let Some(m) = movement.first() {
        trouble.push(format!("{m} away from the pack"));
    }
    trouble.push("Back off and fight at the edge: never stand in the middle".into());
    out.push(json!({"situation": "In trouble", "steps": trouble}));
    out
}

/// Gem names the boss rotation mentions that this act's kit doesn't have yet,
/// with the act they come in.
fn later_in(text: &str, kit: &[String], all: &[(String, Vec<String>)]) -> Option<String> {
    let mentioned = |name: &str| text.contains(name);
    all.iter()
        .flat_map(|(stage, names)| names.iter().map(move |n| (stage, n)))
        .filter(|(_, n)| mentioned(n) && !kit.iter().any(|k| k.eq_ignore_ascii_case(n)))
        .map(|(stage, _)| stage.clone())
        .next()
}

/// The play guide for the followed build: one entry per chosen stage.
pub fn play_guide(state: &AppState) -> Value {
    let data = crate::gamedata::load(state).ok();
    let data = data.as_deref();
    let archetype = crate::wizard::followed_archetype(state);
    let design = crate::builds::followed_design(state);
    let coach = state.skills_plan.lock().unwrap().clone();
    let c = state.character.lock().unwrap().clone();
    let guard = state.imported.lock().unwrap();
    let Some(imported) = guard.as_ref() else {
        return json!({"build": null, "note": "Follow a build in Lifeline to see how to play it, act by act."});
    };
    let chosen: Vec<&SpecStage> = imported.stages.iter().filter(|s| s.chosen).collect();
    if chosen.is_empty() {
        return json!({"build": imported.name, "note": "This build has no stages."});
    }
    let now = crate::ai::current_stage(c.act, c.area_level);
    let current = chosen
        .iter()
        .position(|s| s.stage_key == now)
        .or_else(|| chosen.iter().rposition(|s| s.stage_key <= now))
        .unwrap_or(0);
    let design = design.filter(|d| d.name.trim() == imported.name);
    let gem_name = |id: &str| crate::gamedata::gem_display(state, id);
    guide(&imported.name, &imported.build, &chosen, current, data, archetype.as_ref(), design.as_ref(), coach.as_ref(), &gem_name)
}

#[allow(clippy::too_many_arguments)]
fn guide(
    name: &str,
    build: &PobBuild,
    chosen: &[&SpecStage],
    current: usize,
    data: Option<&GameData>,
    archetype: Option<&Archetype>,
    design: Option<&BuildDesign>,
    coach: Option<&Value>,
    gem_name: &dyn Fn(&str) -> String,
) -> Value {
    let main_skill = archetype.map(|a| a.main_skill.trim().to_owned()).filter(|m| !m.is_empty());
    let kits: Vec<(String, Vec<String>)> = chosen
        .iter()
        .map(|st| (st.stage.clone(), usable_skills(build, st.stage_key, data).iter().map(|s| gem_name(&s.id)).collect()))
        .collect();
    let mut stages = Vec::new();
    for (i, st) in chosen.iter().enumerate() {
        let kit = &kits[i].1;
        let skills: Vec<Skill> = kit
            .iter()
            .map(|n| {
                let gem = data.and_then(|d| d.gem_named(n));
                let main = main_skill.as_deref().is_some_and(|m| m.eq_ignore_ascii_case(n));
                let note = skill_note(archetype, i, chosen, n).unwrap_or_default();
                let role = role_from_note(&note, role_of(gem, main));
                let clears = role == Role::Clear && note.to_lowercase().contains("clear");
                Skill { name: n.clone(), role, gem, clears }
            })
            .collect();
        let mut ordered: Vec<&Skill> = skills.iter().collect();
        ordered.sort_by_key(|s| s.role);
        let skill_json: Vec<Value> = ordered
            .iter()
            .map(|s| {
                json!({
                    "name": s.name,
                    "role": s.role.label(),
                    "note": skill_note(archetype, i, chosen, &s.name),
                })
            })
            .collect();

        // The guide's words for this act: its notes, else the design's.
        let step = act_step(archetype, &st.stage);
        let plan = step
            .map(|x| x.notes.trim().to_owned())
            .filter(|n| !filler(n))
            .or_else(|| {
                design
                    .and_then(|d| d.stages.iter().find(|x| x.stage.eq_ignore_ascii_case(&st.stage)))
                    .map(|x| x.notes.trim().to_owned())
                    .filter(|n| !n.is_empty())
            });

        // Rotations: the skill coach's for this act, else read from the roles.
        let coach_here = coach.filter(|p| p["stage"].as_str().is_some_and(|s| s.eq_ignore_ascii_case(&st.stage)));
        let (mut rotations, source) = match coach_here.and_then(|p| p["rotations"].as_array()).filter(|r| !r.is_empty()) {
            Some(r) => (r.clone(), "coach"),
            None => (auto_rotations(&skills), "auto"),
        };
        // The guide's boss rotation once the act has its main skill.
        let has_main = main_skill.as_deref().is_some_and(|m| kit.iter().any(|k| k.eq_ignore_ascii_case(m)));
        let boss_guide = archetype.filter(|a| has_main && !a.boss_rotation.is_empty()).map(|a| {
            let steps: Vec<Value> = a
                .boss_rotation
                .iter()
                .map(|t| json!({"text": t, "later": later_in(t, kit, &kits[i + 1..])}))
                .collect();
            json!({"situation": "Bosses", "steps": steps, "guide": true})
        });
        if let Some(b) = boss_guide {
            match rotations.iter().position(|r| r["situation"] == "Bosses") {
                Some(at) if source == "auto" => rotations[at] = b,
                _ => rotations.insert(1.min(rotations.len()), b),
            }
        }

        stages.push(json!({
            "stage": st.stage,
            "levels": [st.level_from, st.level_to],
            "current": i == current,
            "plan": plan,
            "from_guide": step.is_some_and(|x| !filler(&x.notes)),
            "skills": skill_json,
            "rotations": rotations,
            "source": source,
        }));
    }
    json!({
        "build": name,
        "current": current,
        "main_skill": main_skill,
        "stages": stages,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gem(name: &str, kind: &str, tags: &[&str]) -> Gem {
        Gem {
            id: name.into(),
            name: name.into(),
            kind: kind.into(),
            tags: tags.iter().map(|t| (*t).to_owned()).collect(),
            attribute: String::new(),
            description: None,
            skill_types: Vec::new(),
            skill_type_sets: Vec::new(),
            is_lineage: false,
            crafting_level: 0,
            crafting_types: Vec::new(),
            recommended_supports: Vec::new(),
            support_allowed: Vec::new(),
            support_excluded: Vec::new(),
            support_effects: Vec::new(),
            cast_time_ms: None,
            mana_cost: Vec::new(),
            icon: None,
        }
    }

    #[test]
    fn roles_come_from_the_gem_tags() {
        let herald = gem("Herald of Thunder", "active", &["buff", "attack", "persistent", "area", "herald"]);
        let shroud = gem("Shroud", "active", &["attack", "melee", "area", "duration", "travel"]);
        let blade = gem("Blade of Night", "active", &["attack", "melee", "strike", "area"]);
        let eclipse = gem("Eclipse", "active", &["spell", "buff", "conditional"]);
        let mark = gem("Sniper's Mark", "active", &["mark", "duration"]);
        let cry = gem("Infernal Cry", "active", &["attack", "warcry", "area"]);
        let strike = gem("Falling Thunder", "active", &["attack", "melee", "slam", "projectile", "area"]);
        let cos = gem("Cast on Shock", "spirit", &["buff", "persistent", "trigger", "meta"]);
        let skel = gem("Skeletal Warrior", "active", &["minion", "persistent"]);
        assert_eq!(role_of(Some(&herald), false), Role::AlwaysOn);
        assert_eq!(role_of(Some(&cos), false), Role::AlwaysOn);
        assert_eq!(role_of(Some(&skel), false), Role::Minion);
        assert_eq!(role_of(Some(&shroud), false), Role::Movement);
        assert_eq!(role_of(Some(&blade), false), Role::Clear);
        assert_eq!(role_of(Some(&blade), true), Role::Main);
        assert_eq!(role_of(Some(&eclipse), false), Role::Burst);
        assert_eq!(role_of(Some(&mark), false), Role::Debuff);
        assert_eq!(role_of(Some(&cry), false), Role::Warcry);
        assert_eq!(role_of(Some(&strike), false), Role::Clear);
        assert_eq!(role_of(None, false), Role::Other);
        // The guide's note wins where the tags can't tell.
        assert_eq!(role_from_note("Your defensive button: press it before a big hit", Role::Clear), Role::Defence);
        assert_eq!(role_from_note("Boss skill.", Role::Clear), Role::Single);
        assert_eq!(role_from_note("Spirit gem until Grim Bargain.", Role::AlwaysOn), Role::AlwaysOn);
        assert!(filler("Unchanged.") && filler("Final setup.") && !filler("Final setup, on weapon set 2."));
    }

    #[test]
    fn rotations_name_the_kit() {
        let shroud = gem("Shroud", "active", &["attack", "area", "travel"]);
        let blade = gem("Blade of Night", "active", &["attack", "area"]);
        let herald = gem("Herald of Thunder", "active", &["buff", "persistent", "herald"]);
        let sa = gem("Shadow Assault", "active", &["attack", "strike", "area"]);
        let skills = vec![
            Skill { name: "Shroud".into(), role: role_of(Some(&shroud), false), gem: Some(&shroud), clears: false },
            Skill { name: "Blade of Night".into(), role: role_of(Some(&blade), false), gem: Some(&blade), clears: true },
            Skill { name: "Herald of Thunder".into(), role: role_of(Some(&herald), false), gem: Some(&herald), clears: false },
            Skill { name: "Shadow Assault".into(), role: role_of(Some(&sa), true), gem: Some(&sa), clears: false },
        ];
        let r = auto_rotations(&skills);
        let steps = |s: &str| r.iter().find(|x| x["situation"] == s).unwrap()["steps"].clone();
        assert_eq!(steps("Packs")[0], "Shroud in beside the pack");
        assert_eq!(steps("Packs")[1], "Blade of Night to clear");
        assert!(steps("Bosses")[0].as_str().unwrap().starts_with("Shadow Assault"));
        assert!(steps("Always on")[0].as_str().unwrap().starts_with("Herald of Thunder"));
        assert!(steps("In trouble")[1].as_str().unwrap().starts_with("Shroud"));
    }

    #[test]
    fn boss_steps_say_when_a_skill_arrives() {
        let kit = vec!["Shadow Assault".to_owned(), "Shroud".to_owned()];
        let later = vec![("Act 4".to_owned(), vec!["Eclipse".to_owned(), "Shadow Assault".to_owned()])];
        assert_eq!(later_in("When Glory is full, cast Eclipse", &kit, &later).as_deref(), Some("Act 4"));
        assert_eq!(later_in("Spam Shadow Assault", &kit, &later), None);
    }

    /// A real followed design through the whole guide:
    /// `LIFELINE_PLAY_CHECK=<repoe dir>|<tree data.json>|<build.json>`.
    #[test]
    #[ignore]
    fn plays_a_real_build() {
        let var = std::env::var("LIFELINE_PLAY_CHECK").expect("set LIFELINE_PLAY_CHECK");
        let parts: Vec<&str> = var.split('|').collect();
        let files = lifeline_data::REPOE_FILES
            .iter()
            .map(|f| (f.to_string(), std::fs::read_to_string(format!("{}/{f}.json", parts[0])).unwrap()))
            .collect();
        let data = GameData::parse("local", &files).unwrap();
        let tree = lifeline_data::PassiveTree::from_json(&std::fs::read_to_string(parts[1]).unwrap()).unwrap();
        let saved: Value = serde_json::from_str(&std::fs::read_to_string(parts[2]).unwrap()).unwrap();
        let design: BuildDesign = serde_json::from_value(saved["design"].clone()).unwrap();
        let realized = lifeline_model::realize(&design, &tree, &data).unwrap();
        let stages = lifeline_model::plan_stages(&realized.build, Some(&tree));
        let chosen: Vec<&SpecStage> = stages.iter().filter(|s| s.chosen).collect();
        let archetype = lifeline_model::catalog::bundled().into_iter().find(|a| a.name.eq_ignore_ascii_case(design.name.trim()));
        let name = |id: &str| data.gem_by_id(id).map(|g| g.name.clone()).unwrap_or_else(|| id.to_owned());
        let v = guide(&design.name, &realized.build, &chosen, 1, Some(&data), archetype.as_ref(), Some(&design), None, &name);
        println!("{}", serde_json::to_string_pretty(&v).unwrap());
        assert_eq!(v["stages"].as_array().unwrap().len(), chosen.len());
    }
}
