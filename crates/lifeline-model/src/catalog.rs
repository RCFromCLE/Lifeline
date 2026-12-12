//! The researched build catalog: hardcore-viable endgame archetypes per
//! class and ascendancy, shipped with the app (`data/builds.json`). The
//! build wizard filters and ranks these; the build architect turns the
//! chosen one into a full staged build. Every name is checked against game
//! data by [`check`].

use lifeline_data::{GameData, PassiveTree, TreeNode};
use serde::{Deserialize, Serialize};

use crate::design::SkillDesign;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Ratings {
    /// 1 (low) – 5 (high) unless noted.
    pub damage: u8,
    pub tankiness: u8,
    pub clear_speed: u8,
    pub bossing: u8,
    /// 1 = works on almost no currency, 5 = needs expensive uniques.
    pub budget: u8,
    /// 1 = press one button, 5 = demanding.
    pub complexity: u8,
    /// How safe it is to take through endgame on one life.
    pub hardcore: u8,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Archetype {
    /// kebab-case, unique: `huntress-amazon-lightning-spear`.
    pub id: String,
    pub class: String,
    pub ascendancy: String,
    pub name: String,
    /// Two sentences at most.
    pub summary: String,
    /// melee, ranged, caster, minion, totem, trap, …
    pub style: Vec<String>,
    /// physical, lightning, cold, fire, chaos, plus mechanics: crit, bleed,
    /// poison, ignite, shock, freeze, …
    pub damage: Vec<String>,
    /// life, energy shield, armour, evasion, block, deflection, …
    pub defences: Vec<String>,
    pub ratings: Ratings,
    pub main_skill: String,
    /// Endgame skill setups (the main skill first).
    pub skills: Vec<SkillDesign>,
    /// What to use while levelling, in order (Act 1 first).
    #[serde(default)]
    pub leveling: Vec<SkillDesign>,
    /// Optional early skills (Acts 1–2) to try beside the plan's few: drops
    /// and gem cuts the plan doesn't need, for a thin early kit.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub leveling_options: Vec<ActSkill>,
    #[serde(default)]
    pub keystones: Vec<String>,
    /// Notables the tree is built around.
    #[serde(default)]
    pub key_passives: Vec<String>,
    /// Ascendancy passives in the order to take them.
    pub ascendancy_passives: Vec<String>,
    #[serde(default)]
    pub key_uniques: Vec<String>,
    /// Weapon type and gear priorities, briefly.
    #[serde(default)]
    pub gear: String,
    #[serde(default)]
    pub strengths: Vec<String>,
    #[serde(default)]
    pub weaknesses: Vec<String>,
    #[serde(default)]
    pub league_start: bool,
    pub sources: Vec<String>,
    /// Video guides (YouTube links), shown as "Watch" in the app.
    #[serde(default)]
    pub videos: Vec<String>,
    /// The campaign act by act (Act 1 … Endgame): what to use and do.
    #[serde(default)]
    pub act_plan: Vec<ActStep>,
    /// The boss burst, step by step, for builds that hinge on one.
    #[serde(default)]
    pub boss_rotation: Vec<String>,
    /// The guide's dated versions (publish date, patch), newest first.
    #[serde(default)]
    pub versions: Vec<BuildVersion>,
    /// When Lifeline added the build (YYYY-MM-DD).
    #[serde(default)]
    pub added: String,
}

/// One dated version of a build's guide.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BuildVersion {
    /// Patch it's for: "1.0" or "1.0.1".
    pub game_version: String,
    /// Published or updated: "YYYY-MM-DD", or "YYYY-MM" when only the month is known.
    pub date: String,
    #[serde(default)]
    pub note: String,
    /// The page that shows the date.
    #[serde(default)]
    pub url: String,
    /// The patch was worked out from the date, not stated by the guide.
    #[serde(default)]
    pub inferred: bool,
}

/// "YYYY-MM-DD" or "YYYY-MM".
fn is_date(s: &str) -> bool {
    let parts: Vec<&str> = s.split('-').collect();
    let num = |x: &str, n: usize| x.len() == n && x.bytes().all(|b| b.is_ascii_digit());
    matches!(parts.as_slice(), [y, m] if num(y, 4) && num(m, 2))
        || matches!(parts.as_slice(), [y, m, d] if num(y, 4) && num(m, 2) && num(d, 2))
}

/// "1.0" or "1.0.1".
fn is_game_version(s: &str) -> bool {
    let parts: Vec<&str> = s.split('.').collect();
    (2..=3).contains(&parts.len()) && parts.iter().all(|x| !x.is_empty() && x.bytes().all(|b| b.is_ascii_digit()))
}

/// One stage of an archetype's campaign plan.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ActStep {
    /// "Act 1" … "Act 6", "Endgame".
    pub stage: String,
    /// Character levels this stage covers, e.g. "1-17".
    #[serde(default)]
    pub levels: String,
    #[serde(default)]
    pub skills: Vec<ActSkill>,
    /// Which companions to tame and when.
    #[serde(default)]
    pub companions: String,
    /// Notables or tree areas to path to, in order.
    #[serde(default)]
    pub passives: Vec<String>,
    /// Ascendancy points taken this stage.
    #[serde(default)]
    pub ascendancy: Vec<String>,
    #[serde(default)]
    pub gear: String,
    #[serde(default)]
    pub notes: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ActSkill {
    pub gem: String,
    #[serde(default)]
    pub supports: Vec<String>,
    /// Character level to start using it (when it can be cut).
    #[serde(default)]
    pub from_level: Option<u32>,
    /// Why, or when to switch.
    #[serde(default)]
    pub note: String,
}

/// Problems with one archetype's names and numbers (empty = good).
pub fn check(a: &Archetype, tree: &PassiveTree, data: &GameData) -> Vec<String> {
    let mut p = Vec::new();
    if a.id.is_empty() || a.id.contains(' ') {
        p.push(format!("id '{}' must be kebab-case", a.id));
    }
    let asc_id = match tree.ascendancy(&a.class, &a.ascendancy) {
        Some(asc) => Some(asc.id.clone()),
        None => {
            p.push(format!("'{}' isn't a released {} ascendancy", a.ascendancy, a.class));
            None
        }
    };
    let r = &a.ratings;
    for (k, v) in [
        ("damage", r.damage),
        ("tankiness", r.tankiness),
        ("clear_speed", r.clear_speed),
        ("bossing", r.bossing),
        ("budget", r.budget),
        ("complexity", r.complexity),
        ("hardcore", r.hardcore),
    ] {
        if !(1..=5).contains(&v) {
            p.push(format!("rating {k} must be 1–5"));
        }
    }
    if a.sources.is_empty() {
        p.push("needs at least one source URL".into());
    }
    for url in a.sources.iter().chain(&a.videos) {
        if !url.starts_with("https://") {
            p.push(format!("'{url}' must be an https:// link"));
        }
    }
    for v in &a.versions {
        if !is_date(&v.date) {
            p.push(format!("version date '{}' must be YYYY-MM-DD or YYYY-MM", v.date));
        }
        if !is_game_version(&v.game_version) {
            p.push(format!("game version '{}' must look like 1.0 or 1.0.1", v.game_version));
        }
        if !v.url.is_empty() && !v.url.starts_with("https://") {
            p.push(format!("'{}' must be an https:// link", v.url));
        }
    }
    // A month-only date ("2026-09") may sit on either side of a day in that month.
    let older = |x: &str, y: &str| if x.len() == 7 || y.len() == 7 { x[..7.min(x.len())] < y[..7.min(y.len())] } else { x < y };
    if a.versions.windows(2).any(|w| older(&w[0].date, &w[1].date)) {
        p.push("versions must be newest first".into());
    }
    if !a.added.is_empty() && !is_date(&a.added) {
        p.push(format!("added date '{}' must be YYYY-MM-DD", a.added));
    }
    let check_skill = |s: &SkillDesign, p: &mut Vec<String>| {
        let Some(gem) = data.gem_named(&s.gem) else {
            let near: Vec<&str> = data.find_gems(&s.gem, 3).iter().map(|g| g.name.as_str()).collect();
            p.push(format!("unknown gem '{}' (close: {})", s.gem, near.join(", ")));
            return;
        };
        if gem.kind == "support" {
            p.push(format!("'{}' is a support, not a skill", gem.name));
            return;
        }
        for sup in &s.supports {
            match data.support_named(sup).or_else(|| data.gem_named(sup)) {
                None => {
                    let near: Vec<&str> = data
                        .find_gems(sup, 4)
                        .iter()
                        .filter(|g| g.kind == "support")
                        .map(|g| g.name.as_str())
                        .collect();
                    p.push(format!("unknown support '{sup}' (close: {})", near.join(", ")));
                }
                Some(sg) if !GameData::may_support(sg, gem) => {
                    p.push(format!("'{}' can't support '{}' (game rules)", sg.name, gem.name))
                }
                Some(_) => {}
            }
        }
    };
    if data.gem_named(&a.main_skill).is_none() {
        p.push(format!("main_skill '{}' isn't a gem name", a.main_skill));
    }
    if a.skills.is_empty() {
        p.push("needs skills".into());
    }
    for s in a.skills.iter().chain(&a.leveling) {
        check_skill(s, &mut p);
    }
    for step in &a.act_plan {
        for s in &step.skills {
            let design = SkillDesign { gem: s.gem.clone(), supports: s.supports.clone() };
            let before = p.len();
            check_skill(&design, &mut p);
            for msg in &mut p[before..] {
                *msg = format!("{}: {msg}", step.stage);
            }
        }
    }
    let planned: Vec<String> = a
        .skills
        .iter()
        .chain(&a.leveling)
        .map(|s| s.gem.to_lowercase())
        .chain(a.act_plan.iter().flat_map(|st| st.skills.iter().map(|s| s.gem.to_lowercase())))
        .collect();
    let mut seen: Vec<String> = Vec::new();
    for s in &a.leveling_options {
        let design = SkillDesign { gem: s.gem.clone(), supports: s.supports.clone() };
        let before = p.len();
        check_skill(&design, &mut p);
        let key = s.gem.to_lowercase();
        if planned.contains(&key) {
            p.push(format!("'{}' is already in the build", s.gem));
        }
        if seen.contains(&key) {
            p.push(format!("'{}' is listed twice", s.gem));
        }
        seen.push(key);
        if s.from_level.is_some_and(|l| l > 31) {
            p.push(format!("'{}' from level {} isn't early", s.gem, s.from_level.unwrap_or_default()));
        }
        for msg in &mut p[before..] {
            *msg = format!("leveling option: {msg}");
        }
    }
    let main_ok = |n: &TreeNode| {
        n.ascendancy_id.is_none()
            && n.unlock_constraint
                .as_ref()
                .and_then(|u| u.ascendancy.as_deref())
                .map_or(true, |x| asc_id.as_deref() == Some(x))
    };
    for name in a.keystones.iter().chain(&a.key_passives) {
        let found = tree.nodes_named_as(name, Some(&a.class), None);
        if !found.iter().any(|&id| tree.node(id).is_some_and(main_ok)) {
            p.push(format!("passive '{name}' not found in the main tree as a {} sees it (use the exact name)", a.class));
        }
    }
    if let Some(asc) = asc_id.as_deref() {
        for name in &a.ascendancy_passives {
            if tree.nodes_named(name, Some(asc)).is_empty() {
                p.push(format!("'{name}' isn't a {} passive", a.ascendancy));
            }
        }
    }
    for u in &a.key_uniques {
        if !data.find_uniques(u, 1).first().is_some_and(|x| x.name.eq_ignore_ascii_case(u.trim())) {
            p.push(format!("unique '{u}' not found"));
        }
    }
    p
}

/// The catalog shipped with the app (researched; see `data/builds.json`).
pub fn bundled() -> Vec<Archetype> {
    serde_json::from_str(include_str!("../data/builds.json")).unwrap_or_default()
}

/// What the player picked in the build wizard.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Preferences {
    #[serde(default)]
    pub class: Option<String>,
    #[serde(default)]
    pub ascendancy: Option<String>,
    /// "damage", "balanced" (default) or "tanky".
    #[serde(default)]
    pub focus: Option<String>,
    /// Any of melee, ranged, caster, minion; empty = any.
    #[serde(default)]
    pub styles: Vec<String>,
    /// "ssf", "low" or "high".
    #[serde(default)]
    pub budget: Option<String>,
    /// "simple" or "any".
    #[serde(default)]
    pub complexity: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Ranked {
    pub archetype: Archetype,
    /// 0–100 fit for the preferences (hardcore safety always counts).
    pub score: u32,
    /// Short reasons it fits (or doesn't).
    pub reasons: Vec<String>,
}

fn eq(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim())
}

/// Filters the catalog to the class/ascendancy/styles and ranks the rest.
pub fn rank(list: &[Archetype], p: &Preferences) -> Vec<Ranked> {
    let any = |o: &Option<String>| o.as_deref().map_or(true, |s| s.is_empty() || eq(s, "any"));
    let mut out: Vec<Ranked> = list
        .iter()
        .filter(|a| any(&p.class) || eq(&a.class, p.class.as_deref().unwrap_or_default()))
        .filter(|a| any(&p.ascendancy) || eq(&a.ascendancy, p.ascendancy.as_deref().unwrap_or_default()))
        .filter(|a| p.styles.is_empty() || p.styles.iter().any(|s| a.style.iter().any(|x| eq(x, s))))
        .map(|a| {
            let r = &a.ratings;
            // Weights: damage, bossing, clear, tankiness, hardcore. This is a
            // hardcore app: safety always carries the most weight.
            let w: [u32; 5] = match p.focus.as_deref() {
                Some("damage") => [3, 2, 2, 1, 4],
                Some("tanky") => [1, 1, 1, 3, 6],
                _ => [2, 2, 2, 2, 5],
            };
            let vals = [r.damage, r.bossing, r.clear_speed, r.tankiness, r.hardcore].map(u32::from);
            let got: u32 = w.iter().zip(vals).map(|(w, v)| w * v).sum();
            let max: u32 = w.iter().map(|w| w * 5).sum();
            let mut score = (got * 100 / max) as i32;
            let mut reasons = Vec::new();
            match p.budget.as_deref() {
                Some("ssf") => {
                    score -= (i32::from(r.budget) - 1) * 6;
                    if r.budget <= 2 {
                        reasons.push("Works without trading".to_owned());
                    }
                }
                Some("low") => {
                    score -= (i32::from(r.budget) - 2).max(0) * 8;
                    if r.budget >= 4 {
                        reasons.push("Needs expensive gear".to_owned());
                    }
                }
                _ => {}
            }
            if p.complexity.as_deref() == Some("simple") {
                score -= (i32::from(r.complexity) - 2).max(0) * 8;
            }
            if a.league_start && matches!(p.budget.as_deref(), Some("ssf" | "low")) {
                score += 4;
            }
            if r.hardcore <= 2 {
                score -= 10;
            }
            if r.hardcore >= 4 {
                reasons.push(format!("Hardcore-safe ({}/5)", r.hardcore));
            } else if r.hardcore <= 2 {
                reasons.push(format!("Risky in hardcore ({}/5)", r.hardcore));
            }
            if r.tankiness >= 4 {
                reasons.push("Tanky".to_owned());
            }
            if r.damage >= 4 {
                reasons.push("Big damage".to_owned());
            }
            if r.complexity <= 2 {
                reasons.push("Easy to play".to_owned());
            }
            Ranked {
                archetype: a.clone(),
                score: score.clamp(0, 100) as u32,
                reasons,
            }
        })
        .collect();
    out.sort_by(|a, b| b.score.cmp(&a.score).then(b.archetype.ratings.hardcore.cmp(&a.archetype.ratings.hardcore)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arch(id: &str, style: &str, damage: u8, tank: u8, hc: u8, budget: u8) -> Archetype {
        Archetype {
            id: id.into(),
            class: "Huntress".into(),
            ascendancy: "Amazon".into(),
            style: vec![style.into()],
            ratings: Ratings {
                damage,
                tankiness: tank,
                clear_speed: 3,
                bossing: 3,
                budget,
                complexity: 2,
                hardcore: hc,
            },
            ..Default::default()
        }
    }

    #[test]
    fn version_dates_and_patches() {
        assert!(is_date("2026-09-14") && is_date("2026-09"));
        assert!(!is_date("Sep 2026") && !is_date("2026-9-14"));
        assert!(is_game_version("1.0") && is_game_version("1.0.1"));
        assert!(!is_game_version("1.0.") && !is_game_version("v1.0") && !is_game_version("1"));
    }

    #[test]
    fn ranking_follows_focus_style_and_budget() {
        let list = vec![arch("glass", "ranged", 5, 1, 2, 2), arch("wall", "melee", 2, 5, 5, 2), arch("rich", "ranged", 4, 4, 4, 5)];
        let tanky = rank(&list, &Preferences { focus: Some("tanky".into()), ..Default::default() });
        assert_eq!(tanky[0].archetype.id, "wall");
        let dmg = rank(&list, &Preferences { focus: Some("damage".into()), budget: Some("high".into()), ..Default::default() });
        assert_eq!(dmg[0].archetype.id, "rich");
        let cheap = rank(&list, &Preferences { styles: vec!["ranged".into()], budget: Some("ssf".into()), ..Default::default() });
        assert_eq!(cheap.len(), 2, "style filters out melee");
        assert!(cheap.iter().all(|r| r.archetype.style == ["ranged"]));
        let other = rank(&list, &Preferences { class: Some("Witch".into()), ..Default::default() });
        assert!(other.is_empty());
    }

    #[test]
    fn bundled_catalog_parses() {
        let text = include_str!("../data/builds.json");
        let parsed: Result<Vec<Archetype>, _> = serde_json::from_str(text);
        assert!(parsed.is_ok(), "data/builds.json doesn't match the schema: {:?}", parsed.err());
    }
}