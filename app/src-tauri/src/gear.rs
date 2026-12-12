//! What to wear, act by act, for the followed build: each stage's gear goals
//! (or the imported build's items) with the levels the stage is played at,
//! which slots change from the stage before, and when the build moves into
//! its final setup (its main skill on its endgame weapon).

use lifeline_data::{GameData, REPOE_BASE};
use lifeline_model::{item_parts, supports, usable_skills, Archetype, SpecStage};
use lifeline_pob::{PobBuild, Stage};
use serde_json::{json, Value};

use crate::state::AppState;

/// PoB slots in the order a character sheet lists them.
const SLOT_ORDER: [&str; 12] = [
    "Weapon 1",
    "Weapon 2",
    "Weapon 1 Swap",
    "Weapon 2 Swap",
    "Helmet",
    "Body Armour",
    "Gloves",
    "Boots",
    "Amulet",
    "Ring 1",
    "Ring 2",
    "Belt",
];

fn slot_label(slot: &str) -> String {
    match slot {
        "Weapon 1" => "Weapon".into(),
        "Weapon 2" => "Off-hand".into(),
        "Weapon 1 Swap" => "Weapon swap".into(),
        "Weapon 2 Swap" => "Off-hand swap".into(),
        "Ring 1" | "Ring 2" => "Ring".into(),
        s => s.into(),
    }
}

fn slot_rank(slot: &str) -> usize {
    SLOT_ORDER.iter().position(|s| *s == slot).unwrap_or(SLOT_ORDER.len())
}

/// "TowerShield", "One Hand Mace" → what a player calls it.
fn class_label(class: &str) -> String {
    if class.contains("Shield") {
        return "Shield".into();
    }
    if let Some(kind) = supports::weapon_kind(class) {
        // Keep "One Hand Mace" / "Two Hand Mace": which one matters.
        if class.starts_with("One Hand") || class.starts_with("Two Hand") {
            return class.into();
        }
        return kind.into();
    }
    class.into()
}

/// One slot of a stage, read from its item text.
struct Slot {
    slot: String,
    raw: String,
    unique: Option<String>,
    base: Option<String>,
    /// The item's own name (rares from a real build); goals have none.
    name: Option<String>,
    stats: Vec<String>,
    goal: bool,
}

fn read_slot(slot: &str, raw: &str) -> Slot {
    let p = item_parts(raw);
    let goal = p.header.first().is_some_and(|h| h.ends_with(" goal"));
    let (unique, name, base) = match (p.rarity.as_str(), p.header.as_slice()) {
        ("UNIQUE", [n, b, ..]) => (Some(n.clone()), None, Some(b.clone())),
        ("UNIQUE", [n]) => (Some(n.clone()), None, None),
        (_, [_, b, ..]) if goal => (None, None, Some(b.clone())),
        ("RARE", [n, b, ..]) => (None, Some(n.clone()), Some(b.clone())),
        (_, [b, ..]) => (None, None, Some(b.clone())),
        _ => (None, None, None),
    };
    // A goal without a base names its slot instead ("Weapon 1").
    let base = base.filter(|b| !SLOT_ORDER.contains(&b.as_str()) && !b.starts_with("Flask") && !b.starts_with("Charm"));
    Slot {
        slot: slot.to_owned(),
        raw: raw.trim().to_owned(),
        unique,
        base,
        name,
        stats: p.mods,
        goal,
    }
}

fn base_named<'a>(data: &'a GameData, name: &str) -> Option<&'a lifeline_data::game::Base> {
    data.bases.iter().find(|b| b.name.eq_ignore_ascii_case(name.trim()))
}

/// Weapon kinds that come one- and two-handed: a picture of either could
/// show the wrong one.
const EITHER_HAND: [&str; 3] = ["Mace", "Sword", "Axe"];

/// The art to show: the unique's, the base's, else (for a weapon goal that
/// names no base and a kind that comes only one way) the first base of that kind.
fn slot_icon(s: &Slot, data: Option<&GameData>, weapon_kind: Option<&str>) -> Option<String> {
    let data = data?;
    if let Some(u) = &s.unique {
        if let Some(icon) = data.uniques.iter().find(|x| x.name.eq_ignore_ascii_case(u.trim())).and_then(|x| x.icon.clone()) {
            return Some(icon);
        }
    }
    if let Some(b) = &s.base {
        // A named base that isn't in the game data gets no stand-in picture.
        return base_named(data, b).and_then(|b| b.icon.clone());
    }
    if s.unique.is_some() {
        return None;
    }
    let kind = weapon_kind.filter(|k| s.slot == "Weapon 1" && !EITHER_HAND.contains(k))?;
    data.bases
        .iter()
        .filter(|b| supports::weapon_kind(&b.item_class) == Some(kind) && b.icon.is_some())
        .min_by_key(|b| b.drop_level)
        .and_then(|b| b.icon.clone())
}

/// What a stage holds: its slots in sheet order, from the build's item set.
fn stage_slots(build: &PobBuild, stage: Stage) -> Vec<Slot> {
    let Some(set) = lifeline_model::items_for_stage(build, stage) else { return Vec::new() };
    let mut out: Vec<Slot> = set
        .slots
        .iter()
        .filter(|s| !s.slot.starts_with("Flask") && !s.slot.starts_with("Charm"))
        .filter_map(|s| build.items.get(&s.item_id).map(|raw| read_slot(&s.slot, raw)))
        .collect();
    out.sort_by_key(|s| slot_rank(&s.slot));
    out
}

pub fn gear_plan(state: &AppState) -> Value {
    // Load (maybe download) game data and find the catalog entry before
    // taking the build lock: both take locks of their own.
    let data = crate::gamedata::load(state).ok();
    let data = data.as_deref();
    let archetype = crate::wizard::followed_archetype(state);
    let c = state.character.lock().unwrap().clone();
    let guard = state.imported.lock().unwrap();
    let Some(imported) = guard.as_ref() else {
        return json!({"build": null, "note": "Follow a build in Lifeline to see what to wear in each act."});
    };
    let chosen: Vec<_> = imported.stages.iter().filter(|s| s.chosen).collect();
    if chosen.is_empty() {
        return json!({"build": imported.name, "note": "This build has no stages."});
    }
    let now = crate::ai::current_stage(c.act, c.area_level);
    let current = chosen
        .iter()
        .position(|s| s.stage_key == now)
        .or_else(|| chosen.iter().rposition(|s| s.stage_key <= now))
        .unwrap_or(0);
    let gem_name = |id: &str| crate::gamedata::gem_display(state, id);
    plan(&imported.name, &imported.build, &chosen, current, data, archetype.as_ref(), &gem_name)
}

/// The gear plan for `chosen` stages (one per act, in order), `current`
/// being the one the character is in.
fn plan(
    name: &str,
    build: &PobBuild,
    chosen: &[&SpecStage],
    current: usize,
    data: Option<&GameData>,
    archetype: Option<&Archetype>,
    gem_name: &dyn Fn(&str) -> String,
) -> Value {
    // Per stage: its skills (names), its main-hand weapon and off-hand.
    let skills_at = |stage: Stage| -> Vec<String> {
        usable_skills(build, stage, data).iter().map(|s| gem_name(&s.id)).collect()
    };
    let main_skill = archetype
        .map(|a| a.main_skill.clone())
        .filter(|m| !m.is_empty())
        .or_else(|| chosen.last().and_then(|s| skills_at(s.stage_key).into_iter().next()));

    let mut stages = Vec::new();
    let mut prev: Vec<Slot> = Vec::new();
    let mut setups: Vec<(bool, Option<String>)> = Vec::new();
    for (i, st) in chosen.iter().enumerate() {
        let slots = stage_slots(build, st.stage_key);
        let refs = usable_skills(build, st.stage_key, data);
        let skills: Vec<String> = refs.iter().map(|s| gem_name(&s.id)).collect();
        let skill_weapon = data.and_then(|d| {
            refs.iter()
                .filter_map(|s| d.gem_by_id(&s.id))
                .find_map(|g| supports::weapon_of(g).map(str::to_owned))
        });
        let class_of = |slot: &str| {
            slots
                .iter()
                .find(|s| s.slot == slot)
                .and_then(|s| s.base.as_deref())
                .and_then(|b| data.and_then(|d| base_named(d, b)))
                .map(|b| b.item_class.clone())
        };
        let weapon_class = class_of("Weapon 1");
        let weapon_kind = weapon_class.as_deref().and_then(supports::weapon_kind).map(str::to_owned).or(skill_weapon);
        let weapon = weapon_class.as_deref().map(class_label).or_else(|| weapon_kind.clone());
        let offhand = class_of("Weapon 2").map(|c: String| class_label(&c));
        let uses_main = main_skill.as_ref().is_some_and(|m| skills.iter().any(|s| s.eq_ignore_ascii_case(m)));
        setups.push((uses_main, weapon_kind.clone()));

        let changed = |s: &Slot| !prev.iter().any(|p| p.slot == s.slot && p.raw == s.raw);
        let changes: Vec<String> = if i == 0 {
            Vec::new()
        } else {
            let mut c: Vec<String> = slots.iter().filter(|s| changed(s)).map(|s| slot_label(&s.slot)).collect();
            c.dedup();
            c
        };
        let guide = archetype
            .and_then(|a| a.act_plan.iter().find(|x| x.stage.eq_ignore_ascii_case(&st.stage)))
            .map(|x| x.gear.clone())
            .filter(|g| !g.is_empty())
            .or_else(|| {
                // The guide's own endgame gear line for the last stage.
                (i + 1 == chosen.len())
                    .then(|| archetype.map(|a| a.gear.clone()))
                    .flatten()
                    .filter(|g| !g.is_empty())
            });
        let slot_json: Vec<Value> = slots
            .iter()
            .map(|s| {
                json!({
                    "slot": slot_label(&s.slot),
                    "unique": s.unique,
                    "base": s.base,
                    "name": s.name,
                    "stats": s.stats,
                    "keys": s.stats.iter().map(|x| stat_key(x)).collect::<Vec<_>>(),
                    "goal": s.goal,
                    // A weapon goal without a base: the kind to look for.
                    "any": (s.slot == "Weapon 1" && s.base.is_none() && s.unique.is_none()).then(|| weapon.clone()).flatten(),
                    "icon": slot_icon(s, data, weapon_kind.as_deref()),
                    "new": i > 0 && changed(s),
                })
            })
            .collect();
        stages.push(json!({
            "stage": st.stage,
            "levels": [st.level_from, st.level_to],
            "current": i == current,
            "weapon": weapon,
            "offhand": offhand,
            "skills": skills.iter().take(4).collect::<Vec<_>>(),
            "slots": slot_json,
            "changes": changes,
            "guide": guide,
        }));
        prev = slots;
    }

    // The final setup starts at the first stage from which every later stage
    // uses the main skill on the endgame weapon.
    let end_weapon = setups.last().and_then(|(_, w)| w.clone());
    let final_from = (0..setups.len())
        .rev()
        .take_while(|&i| setups[i].0 && (end_weapon.is_none() || setups[i].1 == end_weapon))
        .last();
    let last = stages.last().cloned().unwrap_or(Value::Null);
    let defence = defence(archetype, &prev, data);
    let key_uniques: Vec<Value> = archetype
        .map(|a| {
            a.key_uniques
                .iter()
                .map(|u| {
                    let icon = data
                        .and_then(|d| d.uniques.iter().find(|x| x.name.eq_ignore_ascii_case(u.trim())))
                        .and_then(|x| x.icon.clone());
                    json!({"name": u, "icon": icon})
                })
                .collect()
        })
        .unwrap_or_default();
    json!({
        "build": name,
        "art_base": format!("{REPOE_BASE}/"),
        "current": current,
        "defence": defence,
        "stages": stages,
        "final": {
            "from": final_from,
            "stage": final_from.map(|i| chosen[i].stage.clone()),
            "level": final_from.map(|i| chosen[i].level_from),
            "main_skill": main_skill,
            "weapon": last["weapon"],
            "offhand": last["offhand"],
            "key_uniques": key_uniques,
        },
    })
}

/// The defence layers gear scales: (name, word in guides and gear goals,
/// the attribute its bases need).
const LAYERS: [(&str, &str, &str); 3] =
    [("Armour", "armour", "str"), ("Evasion", "evasion", "dex"), ("Energy shield", "energy shield", "int")];

/// Layers named in a defence or stat line ("armour", "+80 to Evasion
/// Rating", "max ES"); armour break is offence, not a layer.
fn layers_in(text: &str) -> [bool; 3] {
    let t = text.to_lowercase().replace('_', " ");
    let es = t.contains("energy shield") || t.split(|c: char| !c.is_alphanumeric()).any(|w| w == "es");
    [t.contains("armour") && !t.contains("break"), t.contains("evasion"), es]
}

/// What the build scales to survive: armour, evasion and/or energy shield
/// (from the guide's defences, else from the endgame gear), its health
/// pool, and the armour bases that give it.
fn defence(archetype: Option<&Archetype>, end: &[Slot], data: Option<&GameData>) -> Value {
    let any = |v: &[[bool; 3]]| -> [bool; 3] { [0, 1, 2].map(|i| v.iter().any(|x| x[i])) };
    let guide_text: Vec<&str> = archetype.map(|a| a.defences.iter().map(String::as_str).collect()).unwrap_or_default();
    let from_guide = any(&guide_text.iter().map(|d| layers_in(d)).collect::<Vec<_>>());
    // Gear: armour slots' base types (str/dex/int bases) and goal stats.
    let armour_slots = ["Helmet", "Body Armour", "Gloves", "Boots", "Weapon 2"];
    let from_gear = any(
        &end.iter()
            .filter(|s| armour_slots.contains(&s.slot.as_str()))
            .flat_map(|s| {
                let base = s.base.as_deref().and_then(|b| data.and_then(|d| base_named(d, b)));
                let by_base = base
                    .and_then(|b| b.tags.iter().find(|t| t.ends_with("_armour") || t.ends_with("_shield")))
                    .map(|t| LAYERS.map(|(_, _, attr)| t.split('_').any(|p| p == attr)));
                s.stats.iter().map(|x| layers_in(x)).chain(by_base)
            })
            .collect::<Vec<_>>(),
    );
    let (found, from) = if from_guide.iter().any(|x| *x) { (from_guide, "guide") } else { (from_gear, "gear") };
    let layers: Vec<&str> = (0..3).filter(|&i| found[i]).map(|i| LAYERS[i].0).collect();
    // Nothing to go on at all: no guide and no gear.
    if archetype.is_none() && end.is_empty() {
        return Value::Null;
    }
    let ci = archetype.is_some_and(|a| {
        a.keystones.iter().chain(&a.defences).any(|k| k.to_lowercase().contains("chaos inoculation"))
    });
    // Which health to stack first: energy shield under Chaos Inoculation, or
    // when the guide scales energy shield and never names life; else life.
    // Life counts when the defences list it, or the guide's gear notes ask
    // for it on gear ("life and resistances on everything else",
    // "life-based"); Eternal Life or life recoup don't.
    let notes = archetype
        .map(|a| format!("{} {} {}", a.gear, a.summary, a.weaknesses.join(" ")).to_lowercase())
        .unwrap_or_default();
    let life_named = guide_text.iter().any(|d| {
        let l = d.to_lowercase();
        l == "life" || l.starts_with("life ") || l.contains("maximum life")
    }) || ["life-based", "life and resist", "life and res ", "maximum life", "life on every", "life on all"]
        .iter()
        .any(|p| notes.contains(p));
    let es_first = ci
        || (found[2] && !life_named && !guide_text.is_empty())
        || (guide_text.is_empty() && found[2] && {
            // No guide: whichever the gear goals ask for more.
            let count = |key: &str| end.iter().flat_map(|s| &s.stats).filter(|x| stat_key(x) == key).count();
            count("es") > count("life")
        });
    let pool = if ci {
        "Energy shield pool (Chaos Inoculation: life stays at 1)"
    } else if es_first {
        "Energy shield first, then life"
    } else if found[2] {
        "Life first, then energy shield"
    } else if layers.is_empty() {
        "Life pool (the guide names no armour type)"
    } else {
        "Life pool"
    };
    let attrs: Vec<&str> = (0..3)
        .filter(|&i| found[i])
        .map(|i| ["Strength", "Dexterity", "Intelligence"][i])
        .collect();
    let bases = match layers.len() {
        0 => String::new(),
        1 | 2 => format!("{} bases ({})", layers.join("/"), attrs.join("/")),
        _ => "mixed armour bases".into(),
    };
    // The guide's other layers (block, deflection, leech …), as written.
    let extra: Vec<&str> = guide_text
        .iter()
        .copied()
        .filter(|d| {
            let l = d.to_lowercase().replace('_', " ");
            layers_in(&l) == [false; 3] && l != "life" && !l.contains("chaos inoculation")
        })
        .take(4)
        .collect();

    // What to put on gear, in order: health, resistances, the rest of the
    // health, the defence layers, then damage.
    let mut order: Vec<Value> = Vec::new();
    let mut push = |key: &str, label: &str, why: String| order.push(json!({"key": key, "label": label, "why": why}));
    let base_for = |i: usize| format!("{} bases", ["Strength", "Dexterity", "Intelligence"][i]);
    if es_first {
        let all = if ci { " With Chaos Inoculation it's all your health: life doesn't count." } else { "" };
        push("es", "Energy shield", format!("Flat and % energy shield on {}. Your health comes first.{all}", base_for(2)));
    } else {
        push("life", "Maximum life", "Flat +maximum Life on every armour piece, ring, amulet and belt. Your health comes first.".into());
    }
    let chaos = if ci { "Chaos Inoculation makes you immune to chaos, so skip chaos resistance." } else { "Chaos resistance after." };
    push("res", "Resistances", format!("Fire, cold and lightning to the 75% cap. {chaos}"));
    if es_first && !ci {
        push("life", "Maximum life", "After energy shield and resistances.".into());
    } else if !es_first && found[2] {
        push("es", "Energy shield", format!("From {} and % energy shield rolls, after life and resistances.", base_for(2)));
    }
    for i in 0..2 {
        if found[i] {
            push(
                ["armour", "evasion"][i],
                LAYERS[i].0,
                format!("Mostly from the base: wear {}. Flat and % {} rolls on top.", base_for(i), LAYERS[i].1),
            );
        }
    }
    push("damage", "Damage", "The weapon's damage and + skill levels. Elsewhere, only after the above.".into());
    let first = order.first().map(|p| p["label"].clone()).unwrap_or(Value::Null);
    json!({"layers": layers, "pool": pool, "bases": bases, "extra": extra, "from": from, "priorities": order, "first": first})
}

/// What a gear stat line is about, to sort it by priority: "life", "es",
/// "res", "armour", "evasion", "damage" or "other" (movement speed, mana …).
fn stat_key(text: &str) -> &'static str {
    let t = text.to_lowercase();
    let words: Vec<&str> = t.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let has = |w: &str| words.contains(&w);
    if t.contains("resist") || has("res") {
        "res"
    } else if t.contains("energy shield") || has("es") {
        "es"
    } else if has("life") && !["leech", "kill", "recoup", "flask"].iter().any(|w| t.contains(w)) {
        "life"
    } else if t.contains("armour") && !t.contains("break") {
        "armour"
    } else if t.contains("evasion") {
        "evasion"
    } else if ["damage", "phys", "lightning", "fire", "cold", "chaos", "attack speed", "cast speed", "crit", "skill", "spell", "projectile"]
        .iter()
        .any(|w| t.contains(w))
    {
        "damage"
    } else {
        "other"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn states_what_the_build_scales() {
        let a = |defences: &[&str], keystones: &[&str]| Archetype {
            defences: defences.iter().map(|s| s.to_string()).collect(),
            keystones: keystones.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        };
        let d = defence(Some(&a(&["life", "armour", "less damage taken (Lead the Crusade)"], &[])), &[], None);
        assert_eq!(d["layers"], json!(["Armour"]));
        assert_eq!(d["pool"], "Life pool");
        assert_eq!(d["bases"], "Armour bases (Strength)");
        assert_eq!(d["extra"], json!(["less damage taken (Lead the Crusade)"]));

        let d = defence(Some(&a(&["evasion", "energy shield", "block"], &["Chaos Inoculation"])), &[], None);
        assert_eq!(d["layers"], json!(["Evasion", "Energy shield"]));
        assert_eq!(d["bases"], "Evasion/Energy shield bases (Dexterity/Intelligence)");
        assert!(d["pool"].as_str().unwrap().contains("Chaos Inoculation"));

        // No guide: read the endgame gear goals; armour break isn't a layer.
        let body = read_slot("Body Armour", "Rarity: RARE\nBody Armour goal\nBody Armour\nImplicits: 0\n% energy shield\nlife");
        let gloves = read_slot("Gloves", "Rarity: RARE\nGloves goal\nGloves\nImplicits: 0\narmour break");
        let d = defence(None, &[body, gloves], None);
        assert_eq!(d["layers"], json!(["Energy shield"]));
        assert_eq!(d["from"], "gear");
        assert_eq!(defence(None, &[], None), Value::Null);
        // A guide that names no armour type still gets life, then resistances.
        let d = defence(Some(&a(&["block", "leech"], &[])), &[], None);
        assert_eq!(d["first"], "Maximum life");
        assert_eq!(d["bases"], "");
    }

    #[test]
    fn says_what_to_scale_first() {
        let a = |defences: &[&str], keystones: &[&str]| Archetype {
            defences: defences.iter().map(|s| s.to_string()).collect(),
            keystones: keystones.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        };
        let keys = |d: &Value| d["priorities"].as_array().unwrap().iter().map(|p| p["key"].as_str().unwrap().to_owned()).collect::<Vec<_>>();

        // Armour and life: life, resistances, armour, damage.
        let d = defence(Some(&a(&["life", "armour", "block"], &[])), &[], None);
        assert_eq!(keys(&d), ["life", "res", "armour", "damage"]);
        assert_eq!(d["first"], "Maximum life");

        // Chaos Inoculation: energy shield first, life never.
        let d = defence(Some(&a(&["evasion", "energy shield", "block"], &["Chaos Inoculation"])), &[], None);
        assert_eq!(keys(&d), ["es", "res", "evasion", "damage"]);
        assert!(d["priorities"][1]["why"].as_str().unwrap().contains("skip chaos resistance"));

        // Life with some energy shield: life first, energy shield after resistances.
        let d = defence(Some(&a(&["life", "evasion and energy shield hybrid"], &[])), &[], None);
        assert_eq!(keys(&d), ["life", "res", "es", "evasion", "damage"]);
        assert_eq!(d["pool"], "Life first, then energy shield");

        // An energy shield guide that never names life: energy shield first.
        let d = defence(Some(&a(&["energy shield", "ward"], &[])), &[], None);
        assert_eq!(keys(&d), ["es", "res", "life", "damage"]);
        // … unless its gear notes ask for life on gear; Eternal Life doesn't count.
        let mut b = a(&["evasion", "energy_shield"], &[]);
        b.gear = "pure energy shield helmet, life and resistances on everything else".into();
        assert_eq!(defence(Some(&b), &[], None)["first"], "Maximum life");
        b.gear = "a large energy shield pool with Eternal Life".into();
        assert_eq!(defence(Some(&b), &[], None)["first"], "Energy shield");
    }

    /// Every showcase build gets an order to scale its gear in, and CI builds
    /// stack energy shield first.
    #[test]
    fn every_catalog_build_says_what_to_scale_first() {
        let mut firsts = std::collections::BTreeMap::new();
        let mut none = Vec::new();
        for a in lifeline_model::catalog::bundled() {
            let d = defence(Some(&a), &[], None);
            match d["first"].as_str() {
                Some(f) => *firsts.entry(f.to_owned()).or_insert(0) += 1,
                None => none.push(a.id.clone()),
            }
            if a.keystones.iter().any(|k| k == "Chaos Inoculation") {
                assert_eq!(d["first"], "Energy shield", "{}", a.id);
            }
        }
        println!("first: {firsts:?}");
        assert!(none.is_empty(), "every build gets an order: {none:?}");
    }

    #[test]
    fn sorts_gear_stats_by_what_they_do() {
        assert_eq!(stat_key("+80 to maximum Life"), "life");
        assert_eq!(stat_key("fire/cold/lightning res"), "res");
        assert_eq!(stat_key("% ES"), "es");
        assert_eq!(stat_key("armour"), "armour");
        assert_eq!(stat_key("armour break"), "other");
        assert_eq!(stat_key("flat phys/lightning"), "damage");
        assert_eq!(stat_key("+1 melee skills"), "damage");
        assert_eq!(stat_key("life leech"), "other");
        assert_eq!(stat_key("30% movement speed"), "other");
    }

    #[test]
    fn reads_goals_uniques_and_real_items() {
        let goal = read_slot("Weapon 1", "Rarity: RARE\nWeapon 1 goal\nWeapon 1\nImplicits: 0\nflat physical\nattack speed");
        assert!(goal.goal);
        assert_eq!(goal.base, None, "a goal without a base names its slot");
        assert_eq!(goal.stats, ["flat physical", "attack speed"]);

        let based = read_slot("Weapon 2", "Rarity: RARE\nWeapon 2 goal\nTawhoan Tower Shield\nImplicits: 0\narmour");
        assert_eq!(based.base.as_deref(), Some("Tawhoan Tower Shield"));

        let uni = read_slot("Weapon 1", "Rarity: UNIQUE\nSadist's Mercy\nFlanged Mace\nImplicits: 0");
        assert_eq!(uni.unique.as_deref(), Some("Sadist's Mercy"));
        assert_eq!(uni.base.as_deref(), Some("Flanged Mace"));
        assert!(!uni.goal);

        let rare = read_slot("Ring 1", "Rarity: RARE\nDoom Coil\nGrasping Ring\nImplicits: 0\n+92 to maximum Mana");
        assert_eq!(rare.name.as_deref(), Some("Doom Coil"));
        assert_eq!(rare.base.as_deref(), Some("Grasping Ring"));
        assert_eq!(slot_label("Ring 2"), "Ring");
    }

    /// The plan for a real generated build. Opt in with
    /// `LIFELINE_GEAR_CHECK=<repoe dir>|<tree data.json>|<build.json>` and
    /// `cargo test -p lifeline-app gear -- --ignored --nocapture`; prints the plan.
    #[test]
    #[ignore]
    fn plans_a_real_build() {
        let spec = std::env::var("LIFELINE_GEAR_CHECK").expect("LIFELINE_GEAR_CHECK");
        let parts: Vec<&str> = spec.split('|').collect();
        let files = lifeline_data::REPOE_FILES
            .iter()
            .map(|f| (f.to_string(), std::fs::read_to_string(format!("{}/{f}.json", parts[0])).unwrap()))
            .collect();
        let data = GameData::parse("local", &files).unwrap();
        let tree = lifeline_data::PassiveTree::from_json(&std::fs::read_to_string(parts[1]).unwrap()).unwrap();
        let saved: Value = serde_json::from_str(&std::fs::read_to_string(parts[2]).unwrap()).unwrap();
        let design: lifeline_model::BuildDesign = serde_json::from_value(saved["design"].clone()).unwrap();
        let realized = lifeline_model::realize(&design, &tree, &data).unwrap();
        let stages = lifeline_model::plan_stages(&realized.build, Some(&tree));
        let chosen: Vec<&SpecStage> = stages.iter().filter(|s| s.chosen).collect();
        let archetype = lifeline_model::catalog::bundled().into_iter().find(|a| a.name.eq_ignore_ascii_case(design.name.trim()));
        let name = |id: &str| data.gem_by_id(id).map(|g| g.name.clone()).unwrap_or_else(|| id.to_owned());
        let v = plan(&design.name, &realized.build, &chosen, 2, Some(&data), archetype.as_ref(), &name);
        println!("{}", serde_json::to_string_pretty(&v).unwrap());
        assert_eq!(v["stages"].as_array().unwrap().len(), chosen.len());
        assert!(v["stages"][0]["slots"].as_array().is_some_and(|s| !s.is_empty()));
    }

    #[test]
    fn class_labels_read_like_a_player_says_them() {
        assert_eq!(class_label("TowerShield"), "Shield");
        assert_eq!(class_label("One Hand Mace"), "One Hand Mace");
        assert_eq!(class_label("Warstaff"), "Quarterstaff");
    }
}
