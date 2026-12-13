//! The game's own art for the pages: gem icons (hosted by RePoE, converted
//! from the game files) and passive icons with their frames (GGG's tree
//! export sprite sheets). Nothing here reads the game: these are public files.

use std::collections::HashMap;
use std::time::{Duration, SystemTime};

use lifeline_data::REPOE_BASE;
use serde_json::{json, Value};

use crate::state::AppState;

const ART_BASE: &str = "https://raw.githubusercontent.com/grindinggear/poe2-skilltree-export/master/assets";
/// Sprite-sheet descriptors are re-read daily so they keep matching the sheet
/// GitHub serves after a tree update.
const SHEET_MAX_AGE: Duration = Duration::from_secs(24 * 3600);
/// Support text shown on hover: a few lines at most.
const EFFECTS_SHOWN: usize = 6;

/// A sprite-sheet descriptor (`skills.json`, `frame.json`), cached in the app
/// data folder; an old copy is used when GitHub can't be reached.
fn sheet(state: &AppState, name: &str) -> Option<Value> {
    let dir = state.data_dir.join("art");
    let _ = std::fs::create_dir_all(&dir);
    let cache = dir.join(format!("{name}.json"));
    let fresh = std::fs::metadata(&cache)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok())
        .is_some_and(|age| age < SHEET_MAX_AGE);
    let downloaded = (!fresh)
        .then(|| crate::builds::http_get(&format!("{ART_BASE}/{name}.json")).ok())
        .flatten()
        .filter(|t| serde_json::from_str::<Value>(t).is_ok());
    if let Some(t) = &downloaded {
        let _ = std::fs::write(&cache, t);
    }
    let text = downloaded.or_else(|| std::fs::read_to_string(&cache).ok())?;
    let v: Value = serde_json::from_str(&text).ok()?;
    let frames = v["frames"].as_object()?;
    let rect = |f: &Value| -> Option<[u64; 4]> {
        let f = &f["frame"];
        Some([f["x"].as_u64()?, f["y"].as_u64()?, f["w"].as_u64()?, f["h"].as_u64()?])
    };
    let frames: serde_json::Map<String, Value> = frames
        .iter()
        .filter_map(|(k, f)| Some((k.clone(), json!(rect(f)?))))
        .collect();
    Some(json!({
        "url": format!("{ART_BASE}/{name}.webp"),
        "w": v["meta"]["size"]["w"], "h": v["meta"]["size"]["h"],
        "frames": frames,
    }))
}

/// Everything the pages need to draw gems and passives as the game does:
/// `skills` / `supports` map a lower-case gem name to `[icon, description,
/// effects]` (icon under `gem_base`), supports with their level after; `passives` is the tree's icon sheet
/// (keys like `notableActive:<node icon>`); `frames` the rings around them.
pub fn icons(state: &AppState) -> Value {
    let mut skills: HashMap<String, (u64, Value)> = HashMap::new();
    let mut supports: HashMap<String, (u64, Value)> = HashMap::new();
    if let Ok(data) = crate::gamedata::load(state) {
        for g in data.gems() {
            let Some(icon) = &g.icon else { continue };
            // A support's level: the Uncut Support Gem level it's cut from
            // (1–5; 0 for lineage and other gems that aren't cut).
            let entry = if g.kind == "support" {
                json!([icon, g.description, g.support_effects.iter().take(EFFECTS_SHOWN).collect::<Vec<_>>(), g.crafting_level])
            } else {
                json!([icon, g.description, []])
            };
            // Several gems can share a name (a unique's or a weapon's own
            // copy): the one you can cut wins.
            let map = if g.kind == "support" { &mut supports } else { &mut skills };
            let rank = g.crafting_level.min(1);
            let key = g.name.trim().to_lowercase();
            if map.get(&key).map_or(true, |(r, _)| rank > *r) {
                map.insert(key, (rank, entry));
            }
        }
    }
    let flat = |m: HashMap<String, (u64, Value)>| m.into_iter().map(|(k, (_, v))| (k, v)).collect::<serde_json::Map<_, _>>();
    json!({
        "gem_base": format!("{REPOE_BASE}/"),
        "skills": flat(skills),
        "supports": flat(supports),
        "passives": sheet(state, "skills"),
        "frames": sheet(state, "frame"),
    })
}
