//! How the character lines up with the build being followed, for the stage
//! that fits its level: passives allocated (from the game log) against the
//! plan, and the skills and supports planned for the stage (the game doesn't
//! log gems, so those are the plan to socket).

use std::collections::HashSet;

use serde_json::{json, Value};

use lifeline_data::game::GameData;
use lifeline_data::PassiveTree;
use lifeline_model::SpecStage;
use lifeline_pob::PobBuild;

use crate::state::AppState;

/// Whether a passive (its game id, as the log names it) is in the followed
/// build's plan, in any stage.
pub fn on_plan(state: &AppState, id: &str) -> bool {
    let Ok(tree) = crate::builds::load_tree(state) else { return false };
    let guard = state.imported.lock().unwrap();
    let Some(imported) = guard.as_ref() else { return false };
    imported.build.specs.iter().any(|s| {
        s.nodes
            .iter()
            .any(|&n| tree.node_for(n, s.ascendancy_internal_id.as_deref()).is_some_and(|x| x.id == id))
    })
}

/// A planned passive not taken yet.
struct Missing {
    node: u32,
    /// "keystone", "notable" (a major passive), or "minor".
    kind: &'static str,
    name: String,
    ascendancy: bool,
    icon: String,
    /// The later stage it's planned for; `None` for the current stage.
    stage: Option<String>,
}

/// The passives still to take: the current stage's, in the order they're
/// taken (outward from the class start, then the ascendancy's) with the stat
/// to pick on each "+5 to any Attribute" node, then each later stage's after
/// them. Done early with a stage (Act 1 at level 14), the next passive is the
/// next stage's.
fn passives_left(
    tree: &PassiveTree,
    build: &PobBuild,
    chosen: &[&SpecStage],
    current: &SpecStage,
    allocated: &HashSet<String>,
    data: Option<&GameData>,
) -> Vec<Missing> {
    let class = build.class_name.as_deref();
    let start = class.and_then(|cl| tree.class_start(cl));
    let still_to_take = |stage: &SpecStage| -> Vec<Missing> {
        let spec = &build.specs[stage.spec_index];
        let asc = spec.ascendancy_internal_id.as_deref();
        let planned: Vec<(u32, String)> = spec
            .nodes
            .iter()
            .filter(|&&n| tree.is_plannable(n))
            .filter_map(|&n| tree.node_for(n, asc).map(|x| (n, x.id.clone())))
            .collect();
        let main_planned: HashSet<u32> = planned
            .iter()
            .map(|(n, _)| *n)
            .filter(|n| tree.node(*n).is_some_and(|x| x.ascendancy_id.is_none()))
            .collect();
        let order = lifeline_model::attributes::allocation_order(tree, start, &main_planned);
        let needs = lifeline_model::attributes::stage_needs(tree, build, stage.stage_key, data);
        let picks = lifeline_model::attributes::plan(tree, &order, &needs).choices;
        let id_of = |n: u32| planned.iter().find(|(m, _)| *m == n).map(|(_, id)| id.clone()).unwrap_or_default();
        order
            .iter()
            .chain(planned.iter().map(|(n, _)| n).filter(|n| !main_planned.contains(n)))
            .copied()
            .filter(|n| !allocated.contains(&id_of(*n)))
            .map(|n| {
                let kind = match tree.node(n) {
                    Some(x) if x.is_keystone => "keystone",
                    Some(x) if x.is_notable => "notable",
                    _ => "minor",
                };
                let name = match picks.get(&n) {
                    Some(lifeline_model::attributes::Attr::Str) => "Attribute → Strength".to_owned(),
                    Some(lifeline_model::attributes::Attr::Dex) => "Attribute → Dexterity".to_owned(),
                    Some(lifeline_model::attributes::Attr::Int) => "Attribute → Intelligence".to_owned(),
                    None => tree.node_as(n, class, asc).map(|x| x.name.clone()).unwrap_or_default(),
                };
                Missing {
                    node: n,
                    kind,
                    name,
                    ascendancy: tree.node(n).is_some_and(|x| x.ascendancy_id.is_some()),
                    icon: tree.node_as(n, class, asc).map(|x| x.icon.clone()).unwrap_or_default(),
                    stage: None,
                }
            })
            .filter(|m| !m.name.is_empty())
            .collect()
    };
    let mut missing = still_to_take(current);
    let mut later: Vec<_> = chosen.iter().filter(|s| s.stage_key > current.stage_key).collect();
    later.sort_by_key(|s| s.stage_key);
    for stage in later {
        let mut seen: HashSet<u32> = missing.iter().map(|m| m.node).collect();
        for mut m in still_to_take(stage) {
            if seen.insert(m.node) {
                m.stage = Some(stage.stage.clone());
                missing.push(m);
            }
        }
    }
    missing
}

pub fn alignment(state: &AppState) -> Value {
    // Load (maybe download) game data before taking the build lock.
    let data = crate::gamedata::load(state).ok();
    // Before the build lock: finding the catalog entry takes it too.
    let options = crate::wizard::followed_archetype(state).map(|a| a.leveling_options).unwrap_or_default();
    // The character and tree before the build: never wait on one lock while holding another.
    let c = state.character.lock().unwrap().clone();
    let tree_now = state.tree.lock().unwrap().clone();
    let guard = state.imported.lock().unwrap();
    let Some(imported) = guard.as_ref() else {
        return json!({"build": null, "note": "No build is being followed yet. Pick one in Builds."});
    };
    let Some(tree) = tree_now else {
        return json!({"build": imported.name, "note": "Passive tree data isn't loaded yet."});
    };
    let stage = crate::ai::current_stage(c.act, c.area_level);
    let chosen: Vec<_> = imported.stages.iter().filter(|s| s.chosen).collect();
    let current = chosen
        .iter()
        .find(|s| s.stage_key == stage)
        .or_else(|| chosen.iter().filter(|s| s.stage_key <= stage).max_by_key(|s| s.stage_key))
        .or(chosen.first())
        .copied();
    let Some(current) = current else {
        return json!({"build": imported.name, "note": "This build has no stages."});
    };
    let spec = &imported.build.specs[current.spec_index];
    let asc = spec.ascendancy_internal_id.as_deref();

    // Passives: planned for this stage vs allocated in game.
    // As the build's class sees them: classes sharing a start have their own passives around it.
    let class = imported.build.class_name.as_deref();
    let name_of = |n: u32| tree.node_as(n, class, asc).map(|x| x.name.clone()).unwrap_or_default();
    let planned: Vec<(u32, String)> = spec
        .nodes
        .iter()
        .filter(|&&n| tree.is_plannable(n))
        .filter_map(|&n| tree.node_for(n, asc).map(|x| (n, x.id.clone())))
        .collect();
    let planned_ids: HashSet<&str> = planned.iter().map(|(_, id)| id.as_str()).collect();
    let all_planned: HashSet<String> = imported
        .build
        .specs
        .iter()
        .flat_map(|s| s.nodes.iter().filter_map(|&n| tree.node_for(n, s.ascendancy_internal_id.as_deref()).map(|x| x.id.clone())))
        .collect();
    let done = planned.iter().filter(|(_, id)| c.allocated.contains(id)).count();
    let missing = passives_left(&tree, &imported.build, &chosen, current, &c.allocated, data.as_deref());
    let off_plan: Vec<String> = c
        .allocated
        .iter()
        .filter(|id| !all_planned.contains(*id) && !planned_ids.contains(id.as_str()))
        .filter_map(|id| tree.node_by_id(id).map(name_of))
        .filter(|n| !n.is_empty())
        .collect();

    // Skills planned for this stage, with supports the player can use by then.
    let skills: Vec<Value> = lifeline_model::usable_skills(&imported.build, current.stage_key, data.as_deref())
        .iter()
        .map(|s| {
            json!({
                "skill": crate::gamedata::gem_display(state, &s.id),
                "attr": crate::gamedata::gem_attribute(state, &s.id),
                "supports": s.support_skills.iter().map(|x| crate::gamedata::gem_display(state, &x.id)).collect::<Vec<_>>(),
                "support_attrs": s.support_skills.iter().map(|x| crate::gamedata::gem_attribute(state, &x.id)).collect::<Vec<_>>(),
            })
        })
        .collect();

    // Optional early skills (Acts 1–2) beside the plan's few, minus any the
    // plan already uses at this stage.
    let early = matches!(stage, lifeline_pob::Stage::Act(n) if n <= 2);
    let in_plan: HashSet<String> = skills
        .iter()
        .filter_map(|s| s["skill"].as_str().map(str::to_lowercase))
        .collect();
    let options: Vec<Value> = if early {
        options
            .iter()
            .filter(|o| !in_plan.contains(&o.gem.to_lowercase()))
            .map(|o| {
                let attr = data
                    .as_deref()
                    .and_then(|d| d.gem_named(&o.gem))
                    .map(|g| crate::gamedata::gem_attribute(state, &g.id))
                    .unwrap_or_default();
                json!({"skill": o.gem, "attr": attr, "supports": o.supports, "from_level": o.from_level, "note": o.note})
            })
            .collect()
    } else {
        Vec::new()
    };

    let total = planned.len();
    json!({
        "build": imported.name,
        "source": imported.source,
        "stage": current.stage,
        "character": {"name": c.name, "class": c.class, "level": c.level, "act": c.act},
        "passives": {
            "planned": total,
            "allocated_of_plan": done,
            "percent": (done * 100).checked_div(total).unwrap_or(0),
            // `stage` is set on passives from a later stage than this one.
            "missing": missing
                .iter()
                .map(|m| json!({"name": m.name, "kind": m.kind, "notable": m.kind != "minor", "ascendancy": m.ascendancy, "icon": m.icon, "stage": m.stage}))
                .collect::<Vec<_>>(),
            "off_plan": off_plan,
            "allocated_total": c.allocated.len(),
        },
        "skills": skills,
        "options": options,
        "note": "Allocated passives come from the game log (only allocations Lifeline has seen). The game doesn't log gems, so the skills are the plan to socket.",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A real build and log: `LIFELINE_ALIGN_CHECK=<repoe dir>|<tree.json>|<build.json>|<Client.txt>
    /// cargo test -p lifeline-app real_next_passives -- --ignored --nocapture`
    /// prints the stage you're in and the next passives.
    #[test]
    #[ignore]
    fn real_next_passives() {
        let spec = std::env::var("LIFELINE_ALIGN_CHECK").expect("LIFELINE_ALIGN_CHECK");
        let parts: Vec<&str> = spec.split('|').collect();
        let files = lifeline_data::REPOE_FILES
            .iter()
            .map(|f| (f.to_string(), std::fs::read_to_string(format!("{}/{f}.json", parts[0])).unwrap()))
            .collect();
        let data = GameData::parse("local", &files).unwrap();
        let tree = PassiveTree::from_json(&std::fs::read_to_string(parts[1]).unwrap()).unwrap();
        let saved: Value = serde_json::from_str(&std::fs::read_to_string(parts[2]).unwrap()).unwrap();
        let design: lifeline_model::BuildDesign = serde_json::from_value(saved["design"].clone()).unwrap();
        let realized = lifeline_model::realize(&design, &tree, &data).unwrap();
        let stages = lifeline_model::plan_stages(&realized.build, Some(&tree));
        let chosen: Vec<&SpecStage> = stages.iter().filter(|s| s.chosen).collect();
        let mut c = crate::state::Character::default();
        for line in String::from_utf8_lossy(&std::fs::read(parts[3]).unwrap()).lines() {
            if let Some(e) = lifeline_gamefiles::client_log::parse_line(line) {
                crate::game::apply(&mut c, &e);
            }
        }
        let here = crate::ai::current_stage(c.act, c.area_level);
        let current = chosen
            .iter()
            .find(|s| s.stage_key == here)
            .or_else(|| chosen.iter().filter(|s| s.stage_key <= here).max_by_key(|s| s.stage_key))
            .or(chosen.first())
            .copied()
            .unwrap();
        let left = passives_left(&tree, &realized.build, &chosen, current, &c.allocated, Some(&data));
        println!("{:?} level {} in {} → {}: {} left in the plan", c.name, c.level, c.zone, current.stage, left.len());
        for m in left.iter().take(8) {
            println!("  {} {}", m.name, m.stage.as_deref().map(|s| format!("[{s}]")).unwrap_or_default());
        }
        assert!(!left.is_empty(), "the plan isn't finished at this level");
    }
}
