//! Follows `Client.txt` and keeps the character current: who it is, its
//! level, where it is in the campaign, and which passives it has taken.

use std::time::Duration;

use lifeline_gamefiles::client_log::{self, plain_text, EventKind, LogEvent, LogTailer};
use lifeline_gamefiles::paths;
use tauri::{AppHandle, Emitter, Manager};

use crate::state::{AppState, Character, FeedItem};

/// Lines of playthrough log kept (and shown on the dashboard).
const FEED_LIMIT: usize = 200;

/// Hideouts, trials and other side areas the player visits mid-campaign.
fn is_side_area(area_id: &str) -> bool {
    let id = area_id.to_ascii_lowercase();
    ["hideout", "trial", "sanctum", "ultimatum", "chaos", "labyrinth", "menagerie", "tutorial"]
        .iter()
        .any(|k| id.contains(k))
}

/// Applies one event: whether the character changed, and the line it adds
/// to the playthrough log (kind, text), if any.
fn apply(c: &mut Character, e: &LogEvent) -> (bool, Option<(&'static str, String)>) {
    match &e.kind {
        // A party member levelled up: the log words it the same as yours.
        EventKind::LevelUp { character, .. } if c.strangers.contains(character) => (false, None),
        EventKind::LevelUp { character, class, level } => {
            if c.name.as_deref() != Some(character.as_str()) {
                // Switching characters: keep each one's allocated passives.
                let mut others = std::mem::take(&mut c.others);
                let previous = c.name.take().map(|old| {
                    others.insert(old.clone(), std::mem::take(&mut c.allocated));
                    (old, std::mem::take(&mut c.class), c.level)
                });
                let allocated = others.remove(character).unwrap_or_default();
                *c = Character {
                    zone: c.zone.clone(),
                    area_id: c.area_id.clone(),
                    area_level: c.area_level,
                    act: c.act,
                    allocated,
                    others,
                    strangers: std::mem::take(&mut c.strangers),
                    previous,
                    ..Character::default()
                };
                c.name = Some(character.clone());
            }
            c.class = class.clone();
            c.level = *level;
            (true, Some(("level", format!("{character} reached level {level}"))))
        }
        EventKind::AreaGenerated { area_id, area_level, .. } => {
            c.area_id = area_id.clone();
            c.area_level = *area_level;
            // Hideouts and trials aren't on the campaign map: stay in the act
            // the character was in, so the plan doesn't jump to another stage.
            match client_log::campaign_act(area_id) {
                Some(act) => c.act = Some(act),
                None if is_side_area(area_id) => {}
                None => c.act = None,
            }
            (true, None)
        }
        EventKind::SceneEntered { name } => {
            c.zone = name.clone();
            let act = c.act.map_or(String::new(), |a| format!(" · Act {a}"));
            (true, Some(("zone", format!("{name} (area {}){act}", c.area_level))))
        }
        EventKind::Slain { character } if c.name.as_deref() == Some(character.as_str()) => {
            (false, Some(("death", format!("{character} was slain in {}", c.zone))))
        }
        EventKind::PassiveAllocated { id, name } => {
            c.allocated.insert(id.clone());
            (true, Some(("passive", format!("Allocated {}", plain_text(name)))))
        }
        EventKind::PassiveUnallocated { id, name } => {
            c.allocated.remove(id);
            (true, Some(("passive", format!("Refunded {}", plain_text(name)))))
        }
        EventKind::PassivePointsReceived { count, weapon_set } => {
            let kind = if *weapon_set { "weapon set " } else { "" };
            (false, Some(("reward", format!("Quest reward: {count} {kind}passive points"))))
        }
        // Someone else in your area: never you. If the log had already taken
        // them for you (their level-up came before they joined), go back.
        EventKind::PlayerJoinedArea { character } | EventKind::PlayerLeftArea { character } => {
            c.strangers.insert(character.clone());
            if c.name.as_deref() != Some(character.as_str()) {
                return (false, None);
            }
            // Passives taken since the mistaken switch were yours.
            let mine = std::mem::take(&mut c.allocated);
            c.others.remove(character);
            match c.previous.take() {
                Some((name, class, level)) => {
                    let mut allocated = c.others.remove(&name).unwrap_or_default();
                    allocated.extend(mine);
                    c.name = Some(name);
                    c.class = class;
                    c.level = level;
                    c.allocated = allocated;
                }
                None => {
                    c.name = None;
                    c.class.clear();
                    c.level = 0;
                    c.allocated = mine;
                }
            }
            (true, None)
        }
        // Rewards are logged for party members too: only yours count.
        EventKind::PermanentBonus { character, .. } if c.name.as_deref().is_some_and(|n| n != character) => (false, None),
        EventKind::PermanentBonus { bonus, lost, .. } => {
            let what = if *lost { "removed" } else { "gained" };
            (false, Some(("reward", format!("Permanent buff {what}: {}", plain_text(bonus)))))
        }
        EventKind::BuildPlannerLoaded { path } => {
            let file = path.rsplit(['/', '\\']).next().unwrap_or(path);
            (false, Some(("planner", format!("Game loaded planner build {file}"))))
        }
        _ => (false, None),
    }
}

/// A passive was just taken in game: when it's on the plan, the chime plays
/// and the overlay shows it as done.
fn passive_taken(app: &AppHandle, state: &AppState, id: &str, name: &str) {
    if !crate::alignment::on_plan(state, id) {
        return;
    }
    if state.settings.lock().unwrap().passive_sound {
        crate::chime::play();
    }
    let _ = app.emit("passive-taken", plain_text(name));
}

pub fn spawn_log_watcher(app: AppHandle) {
    std::thread::spawn(move || {
        // Keep looking (every 15 s) in case the game is installed or moved later.
        let mut warned = false;
        let path = loop {
            if let Some(p) = paths::find_client_log() {
                break p;
            }
            if !warned {
                warned = true;
                let _ = app.emit("notice", "Game log not found yet. Start PoE2 once; still looking.");
            }
            std::thread::sleep(Duration::from_secs(15));
        };
        let mut tailer = LogTailer::from_start(&path);
        let mut backfilled = false;
        crate::debug_log(&app.state::<AppState>(), &format!("log watcher started on {}", path.display()));
        loop {
            let started = std::time::Instant::now();
            if let Ok(lines) = tailer.poll() {
                let state = app.state::<AppState>();
                let mut changed = false;
                for line in lines {
                    if let Some(event) = client_log::parse_line(&line) {
                        let (did, note) = apply(&mut state.character.lock().unwrap(), &event);
                        changed |= did;
                        if let Some((kind, text)) = note {
                            let item = FeedItem { time: event.timestamp.clone(), kind: kind.into(), text };
                            {
                                let mut feed = state.feed.lock().unwrap();
                                feed.push(item.clone());
                                let excess = feed.len().saturating_sub(FEED_LIMIT);
                                feed.drain(..excess);
                            }
                            // The first read of the log arrives all at once (below).
                            if backfilled {
                                let _ = app.emit("feed", &item);
                            }
                        }
                        // Live play only: the first read of the log is history.
                        if let (true, EventKind::PassiveAllocated { id, name }) = (backfilled, &event.kind) {
                            passive_taken(&app, &state, id, name);
                        }
                    }
                }
                if changed || !backfilled {
                    let character = state.character.lock().unwrap().clone();
                    let _ = app.emit("character", &character);
                }
                if !backfilled {
                    // The dashboard may have asked for the log before it was read.
                    let _ = app.emit("feed-all", state.feed.lock().unwrap().clone());
                    let c = state.character.lock().unwrap().clone();
                    crate::debug_log(
                        &state,
                        &format!("log read in {:?}: {:?} level {} in {}", started.elapsed(), c.name, c.level, c.zone),
                    );
                }
                backfilled = true;
            }
            std::thread::sleep(Duration::from_millis(400));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(kind: EventKind) -> LogEvent {
        LogEvent { timestamp: String::new(), kind }
    }

    fn area(id: &str, level: u32) -> LogEvent {
        ev(EventKind::AreaGenerated { area_id: id.into(), area_level: level, seed: 1 })
    }

    #[test]
    fn hideouts_keep_the_act_and_alts_keep_their_passives() {
        let mut c = Character::default();
        apply(&mut c, &area("G2_3", 20));
        assert_eq!(c.act, Some(2));
        apply(&mut c, &area("HideoutFelled", 20));
        assert_eq!(c.act, Some(2), "a hideout keeps the act");
        apply(&mut c, &area("MapUberBoss", 75));
        assert_eq!(c.act, None);

        let level = |name: &str, level: u32| ev(EventKind::LevelUp { character: name.into(), class: "Huntress".into(), level });
        apply(&mut c, &level("Main", 20));
        apply(&mut c, &ev(EventKind::PassiveAllocated { id: "evasion11".into(), name: "Evasion".into() }));
        apply(&mut c, &level("Alt", 2));
        assert!(c.allocated.is_empty());
        apply(&mut c, &level("Main", 21));
        assert!(c.allocated.contains("evasion11"), "back on the main, its passives are restored");
    }

    #[test]
    fn party_members_are_never_you() {
        // The order a real party log gave: the friend's level-up came before
        // their "joined" line.
        let mut c = Character::default();
        let level = |name: &str, class: &str, level: u32| ev(EventKind::LevelUp { character: name.into(), class: class.into(), level });
        apply(&mut c, &level("FeaturingSwords", "Duelist", 10));
        apply(&mut c, &ev(EventKind::PassiveAllocated { id: "melee1".into(), name: "Melee".into() }));
        apply(&mut c, &level("YooReal", "Monk", 3));
        assert_eq!(c.name.as_deref(), Some("YooReal"), "can't tell yet");
        apply(&mut c, &ev(EventKind::PassiveAllocated { id: "life1".into(), name: "Life".into() }));
        apply(&mut c, &ev(EventKind::PlayerJoinedArea { character: "YooReal".into() }));
        assert_eq!(c.name.as_deref(), Some("FeaturingSwords"), "back to you once they join");
        assert_eq!((c.class.as_str(), c.level), ("Duelist", 10));
        assert!(c.allocated.contains("melee1") && c.allocated.contains("life1"), "your passives, including the one taken meanwhile");

        // Known now: their next level-up, deaths and rewards don't touch you.
        apply(&mut c, &level("YooReal", "Monk", 4));
        assert_eq!(c.name.as_deref(), Some("FeaturingSwords"));
        let bonus = EventKind::PermanentBonus { character: "YooReal".into(), bonus: "+10% to Cold Resistance".into(), lost: false };
        assert_eq!(apply(&mut c, &ev(bonus)).1, None, "their rewards aren't yours");
        let bonus = EventKind::PermanentBonus { character: "FeaturingSwords".into(), bonus: "+10% to Cold Resistance".into(), lost: false };
        assert!(apply(&mut c, &ev(bonus)).1.is_some());

        // A friend already seen joining never takes over, even as the first name.
        let mut c = Character::default();
        apply(&mut c, &ev(EventKind::PlayerLeftArea { character: "BooKahki".into() }));
        apply(&mut c, &level("BooKahki", "Ranger", 3));
        assert_eq!(c.name, None);
        // A real switch to your alt still works.
        apply(&mut c, &level("Main", "Duelist", 20));
        apply(&mut c, &level("Alt", "Witch", 2));
        assert_eq!(c.name.as_deref(), Some("Alt"));
    }

    /// Replays a real log: `LIFELINE_CLIENT_LOG=<Client.txt> cargo test -p
    /// lifeline-app replays -- --ignored --nocapture` prints who it ends on.
    #[test]
    #[ignore]
    fn replays_a_real_log() {
        let path = std::env::var("LIFELINE_CLIENT_LOG").expect("LIFELINE_CLIENT_LOG");
        let bytes = std::fs::read(path).unwrap();
        let mut c = Character::default();
        for line in String::from_utf8_lossy(&bytes).lines() {
            if let Some(e) = client_log::parse_line(line) {
                apply(&mut c, &e);
            }
        }
        println!("ends on {:?} ({} level {}), {} other players known", c.name, c.class, c.level, c.strangers.len());
        assert!(c.name.as_ref().map_or(true, |n| !c.strangers.contains(n)));
    }

    #[test]
    fn log_lines_for_the_playthrough() {
        let mut c = Character::default();
        let line = |c: &mut Character, k: EventKind| apply(c, &ev(k)).1;
        let lvl = EventKind::LevelUp { character: "Main".into(), class: "Sorceress".into(), level: 7 };
        assert_eq!(line(&mut c, lvl), Some(("level", "Main reached level 7".into())));
        apply(&mut c, &area("G1_3", 6));
        let zone = EventKind::SceneEntered { name: "The Grim Tangle".into() };
        assert_eq!(line(&mut c, zone), Some(("zone", "The Grim Tangle (area 6) · Act 1".into())));
        assert_eq!(line(&mut c, EventKind::Slain { character: "Main".into() }).map(|x| x.0), Some("death"));
        assert_eq!(line(&mut c, EventKind::Slain { character: "SomeoneElse".into() }), None, "only your own deaths");
        let took = EventKind::PassiveAllocated { id: "spell1".into(), name: "Spell Damage".into() };
        assert_eq!(line(&mut c, took), Some(("passive", "Allocated Spell Damage".into())));
        let planner = EventKind::BuildPlannerLoaded { path: "C:/x/BuildPlanner/Act 1 - Flameblast.build".into() };
        assert_eq!(line(&mut c, planner), Some(("planner", "Game loaded planner build Act 1 - Flameblast.build".into())));
    }
}
