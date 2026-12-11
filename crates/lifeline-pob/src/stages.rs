//! Turning a build's titled specs into playthrough stages (PLAN.md §5).
//!
//! Two signals are combined: what the guide author called the spec, and how
//! many passive points it spends (PoB's own level estimate). Explicit act
//! labels win; everything else falls back to the estimated level.

use std::sync::OnceLock;

use regex::Regex;

/// Where in the playthrough a stage sits. Campaign layout of 1.0: Acts 1–6,
/// then endgame from area level 65.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Stage {
    Act(u8),
    Endgame,
}

/// The last campaign act.
pub const LAST_ACT: u8 = 6;

/// What a spec/set title says about its stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StageHint {
    Act(u8),
    EarlyMaps,
    Endgame,
    /// "Level 75", "lvl 90".
    Level(u32),
    /// "Leveling 3" — an ordinal within a leveling sequence.
    LevelingStep(u32),
    /// "Leveling" / "Campaign" without a number.
    Leveling,
}

struct TitlePatterns {
    act: Regex,
    early_maps: Regex,
    level: Regex,
    leveling_step: Regex,
    endgame: Regex,
    leveling: Regex,
}

fn patterns() -> &'static TitlePatterns {
    static P: OnceLock<TitlePatterns> = OnceLock::new();
    P.get_or_init(|| {
        let re = |s: &str| Regex::new(s).expect("static regex");
        TitlePatterns {
            act: re(r"(?i)\bact\s*(\d{1,2})\b"),
            early_maps: re(r"(?i)\b(?:early|start(?:ing)?)\s*maps?\b"),
            level: re(r"(?i)\b(?:level|lvl)\s*(\d{1,3})\b"),
            leveling_step: re(r"(?i)\blevell?ing\s*(\d{1,2})\b"),
            endgame: re(r"(?i)\b(?:end\s*-?\s*game|maps?|mapping|pinnacles?|bossing|main\s*tree|final)\b"),
            leveling: re(r"(?i)\b(?:levell?ing|campaign)\b"),
        }
    })
}

/// Reads a stage hint from a title. "Act N" counts only for the six acts
/// the campaign has; any other number says nothing about the stage.
pub fn classify_title(title: &str) -> Option<StageHint> {
    let p = patterns();
    if let Some(c) = p.act.captures(title) {
        let n: u8 = c[1].parse().ok()?;
        if (1..=LAST_ACT).contains(&n) {
            return Some(StageHint::Act(n));
        }
    }
    if p.early_maps.is_match(title) {
        return Some(StageHint::EarlyMaps);
    }
    if let Some(c) = p.level.captures(title) {
        return c[1].parse().ok().map(StageHint::Level);
    }
    if let Some(c) = p.leveling_step.captures(title) {
        return c[1].parse().ok().map(StageHint::LevelingStep);
    }
    if p.endgame.is_match(title) {
        return Some(StageHint::Endgame);
    }
    if p.leveling.is_match(title) {
        return Some(StageHint::Leveling);
    }
    None
}

/// Campaign area-level bands for 1.0 (poe2db Act pages): Act 1 1–15, Act 2
/// 16–31 (town 32), Act 3 33–45, Act 4 46–53, Act 5 54–60, Act 6 61–64,
/// endgame 65+. Character level tracks area level closely during the
/// campaign, so this maps an estimated level to a stage.
/// Character level at the end of each stage at a safe hardcore pace:
/// Act 1 16–18, Act 2 30–32, Act 3 46–48 (owner, from play, 2026-10-03),
/// Act 4 56–58 (careful hardcore play runs 3–5 levels over the act's last
/// area). Acts 5 and 6 are new in 1.0 and not yet measured from play: 60–62
/// and 64–66 are estimates from their last area levels (60 and 64).
/// Maps from 65. `POE2_1_0_ACTS` holds monster area levels of each act's
/// quests, which is not what a character reaches.
pub fn stage_end_levels(stage: Stage) -> (u32, u32) {
    match stage {
        Stage::Act(1) => (16, 18),
        Stage::Act(2) => (30, 32),
        Stage::Act(3) => (46, 48),
        Stage::Act(4) => (56, 58),
        Stage::Act(5) => (60, 62),
        Stage::Act(_) => (64, 66),
        Stage::Endgame => (65, 100),
    }
}

/// The levels a character plays a stage at: from about where the stage
/// before ends (middle of its range) to the top of this stage's end range.
/// Act 1 1–18, Act 2 17–32, Act 3 31–48, Act 4 47–58, Act 5 57–62, Act 6
/// 61–66, maps from 65.
pub fn stage_level_span(stage: Stage) -> (u32, u32) {
    let middle = |s: Stage| {
        let (low, high) = stage_end_levels(s);
        (low + high) / 2
    };
    let start = match stage {
        Stage::Act(1) => 1,
        Stage::Act(n) => middle(Stage::Act(n.clamp(2, LAST_ACT) - 1)),
        Stage::Endgame => 65,
    };
    (start, stage_end_levels(stage).1)
}

pub fn stage_for_level(level: u32) -> Stage {
    match level {
        0..=15 => Stage::Act(1),
        16..=32 => Stage::Act(2),
        33..=45 => Stage::Act(3),
        46..=53 => Stage::Act(4),
        54..=60 => Stage::Act(5),
        61..=64 => Stage::Act(6),
        _ => Stage::Endgame,
    }
}

/// Final stage for a spec: explicit act/endgame labels win, then a
/// "Level N" label, then the estimated level from points spent.
pub fn resolve_stage(hint: Option<StageHint>, estimated_level: u32) -> Stage {
    match hint {
        Some(StageHint::Act(n)) => Stage::Act(n),
        Some(StageHint::EarlyMaps | StageHint::Endgame) => Stage::Endgame,
        Some(StageHint::Level(level)) => stage_for_level(level),
        Some(StageHint::LevelingStep(_) | StageHint::Leveling) | None => {
            stage_for_level(estimated_level)
        }
    }
}

/// One row of PoB's acts table: the highest quest area level reached in that
/// act and the cumulative passive points granted by quests by then.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActProgress {
    pub area_level: u32,
    pub quest_points: u32,
}

/// Quest passive points of the 1.0 campaign: start, Acts 1–6, then the
/// campaign's end. Each quest reward is a Book of Specialisation worth two
/// points. Acts 1–4 follow PoB2 `src/Data/QuestRewards.lua` (two rewards an
/// act; highest quest area 12 / 28 / 44 / 51). Acts 5 and 6: the 1.0 game
/// data has two books in each (poe2db, quest items under `Act5` and `Act6`),
/// and the last of them drops from the Beast, the fight that ends Act 6, so
/// it only counts from the endgame on. PoB2 had not published a 1.0 table by
/// 2026-12-11; check these rows against it when it does.
pub const POE2_1_0_ACTS: [ActProgress; 8] = [
    ActProgress {
        area_level: 1,
        quest_points: 0,
    },
    ActProgress {
        area_level: 12,
        quest_points: 4,
    },
    ActProgress {
        area_level: 28,
        quest_points: 8,
    },
    ActProgress {
        area_level: 44,
        quest_points: 12,
    },
    ActProgress {
        area_level: 51,
        quest_points: 16,
    },
    ActProgress {
        area_level: 60,
        quest_points: 20,
    },
    ActProgress {
        area_level: 64,
        quest_points: 22,
    },
    ActProgress {
        area_level: 65,
        quest_points: 24,
    },
];

/// Port of PoB2 `buildMode:EstimatePlayerProgress` (src/Modules/Build.lua):
/// the character level at which `points_used` main-tree passives become
/// available. `points_used` excludes class/ascendancy start nodes and
/// ascendancy passives; `weapon_set_points` are the points used in each set.
pub fn estimate_level(acts: &[ActProgress], points_used: u32, extra_points: u32, weapon_set_points: (u32, u32)) -> u32 {
    let shared_weapon_points = i64::from(weapon_set_points.0.min(weapon_set_points.1));
    let mut level = 1;
    for (i, act) in acts.iter().enumerate() {
        level =
            (i64::from(points_used) + 1 - i64::from(act.quest_points) - i64::from(extra_points) - shared_weapon_points)
                .max(i64::from(act.area_level))
                .min(100);
        match acts.get(i + 1) {
            Some(next) if level > i64::from(next.area_level) => continue,
            _ => break,
        }
    }
    level as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_from_real_guides() {
        let c = classify_title;
        assert_eq!(c("Leveling 1 - Bows"), Some(StageHint::LevelingStep(1)));
        assert_eq!(c("Leveling 4 - Spears Swap"), Some(StageHint::LevelingStep(4)));
        assert_eq!(c("Starting Maps/Random Gear"), Some(StageHint::EarlyMaps));
        assert_eq!(c("Proper Uniques Maligaro+Vipers"), None);
        assert_eq!(c("Level 75 Endgame Setup"), Some(StageHint::Level(75)));
        assert_eq!(c("Main Tree 93"), Some(StageHint::Endgame));
        assert_eq!(c("Act 5 / End of Campaign"), Some(StageHint::Act(5)));
        assert_eq!(c("Act 6"), Some(StageHint::Act(6)));
    }

    #[test]
    fn only_the_six_acts_are_acts() {
        assert_eq!(classify_title("Act 3"), Some(StageHint::Act(3)));
        assert_eq!(classify_title("Act 7"), None);
        assert_eq!(classify_title("Act 0"), None);
        assert_eq!(classify_title("Act 9 Endgame"), Some(StageHint::Endgame));
        assert_eq!(classify_title("Early Maps"), Some(StageHint::EarlyMaps));
    }

    #[test]
    fn estimator_follows_the_quest_point_table() {
        // PoB's rule: level = points + 1 - quest points earned by then, never
        // below the area level of the act those quests are in.
        let est = |points| estimate_level(&POE2_1_0_ACTS, points, 0, (0, 0));
        assert_eq!(est(17), 14);
        assert_eq!(est(33), 28);
        assert_eq!(est(47), 40);
        assert_eq!(est(59), 48);
        assert_eq!(est(76), 60);
        assert_eq!(est(87), 65);
        assert_eq!(est(113), 90);
        assert_eq!(est(0), 1);
        assert_eq!(est(500), 100);
    }

    #[test]
    fn shared_weapon_set_points_reduce_the_level() {
        // 33 + 1 - 4 quest points - 4 shared weapon-set points = 26 (Act 2).
        assert_eq!(estimate_level(&POE2_1_0_ACTS, 33, 0, (4, 6)), 26);
        assert!(estimate_level(&POE2_1_0_ACTS, 50, 0, (4, 6)) < estimate_level(&POE2_1_0_ACTS, 50, 0, (0, 0)));
    }

    #[test]
    fn stage_spans_start_where_the_last_stage_ends() {
        assert_eq!(stage_level_span(Stage::Act(1)), (1, 18));
        assert_eq!(stage_level_span(Stage::Act(2)), (17, 32));
        assert_eq!(stage_level_span(Stage::Act(3)), (31, 48));
        assert_eq!(stage_level_span(Stage::Act(4)), (47, 58));
        assert_eq!(stage_level_span(Stage::Act(5)), (57, 62));
        assert_eq!(stage_level_span(Stage::Act(6)), (61, 66));
        assert_eq!(stage_level_span(Stage::Endgame), (65, 100));
    }

    #[test]
    fn stage_resolution() {
        assert_eq!(resolve_stage(Some(StageHint::Act(2)), 50), Stage::Act(2));
        assert_eq!(resolve_stage(Some(StageHint::LevelingStep(5)), 48), Stage::Act(4));
        assert_eq!(resolve_stage(Some(StageHint::Level(75)), 70), Stage::Endgame);
        assert_eq!(resolve_stage(None, 58), Stage::Act(5));
        assert_eq!(resolve_stage(None, 61), Stage::Act(6));
        assert_eq!(resolve_stage(None, 65), Stage::Endgame);
        assert_eq!(resolve_stage(Some(StageHint::EarlyMaps), 64), Stage::Endgame);
    }
}
