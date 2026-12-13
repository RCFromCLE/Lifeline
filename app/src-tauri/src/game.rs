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
pub(crate) fn apply(c: &mut Character, e: &LogEvent) -> (bool, Option<(&'static str, String)>) {
    match &e.kind {
        // A party member levelled up: the log words it the same as yours.
        EventKind::LevelUp { character, .. } if c.strangers.contains(character) => (false, None),
        EventKind::LevelUp { character, class, level } if c.name.is_some() && !c.logged_in && c.name.as_deref() != Some(character.as_str()) => {
            // No trip to character select since your last level-up, so you
            // can't have changed character: this is someone in your party.
            match &c.previous {
                // Unless it's the one you were before: then the one taken for
                // you after the login was the party member.
                Some((old, ..)) if old == character => {
                    let wrong = c.name.clone().unwrap_or_default();
                    c.strangers.insert(wrong.clone());
                    back_to_previous(c, &wrong);
                    c.class = class.clone();
                    c.level = *level;
                    (true, Some(("level", format!("{character} reached level {level}"))))
                }
                _ => {
                    c.strangers.insert(character.clone());
                    (false, None)
                }
            }
        }
        EventKind::LevelUp { character, class, level } => {
            c.logged_in = false;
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
            back_to_previous(c, character);
            (true, None)
        }
        EventKind::LoggedIn => {
            c.logged_in = true;
            (false, None)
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

/// Undoes a switch to `wrong`, a party member taken for you: back to the
/// character before, keeping the passives taken meanwhile (only you allocate
/// passives in your log).
fn back_to_previous(c: &mut Character, wrong: &str) {
    let mine = std::mem::take(&mut c.allocated);
    c.others.remove(wrong);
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
        apply(&mut c, &ev(EventKind::LoggedIn));
        apply(&mut c, &level("Alt", 2));
        assert!(c.allocated.is_empty());
        apply(&mut c, &ev(EventKind::LoggedIn));
        apply(&mut c, &level("Main", 21));
        assert!(c.allocated.contains("evasion11"), "back on the main, its passives are restored");
    }

    #[test]
    fn party_members_are_never_you() {
        let mut c = Character::default();
        let level = |name: &str, class: &str, level: u32| ev(EventKind::LevelUp { character: name.into(), class: class.into(), level });
        let took = |id: &str| ev(EventKind::PassiveAllocated { id: id.into(), name: "x".into() });

        // The order a real party log gave: the friend's level-up came before
        // their "joined" line, but without a trip to character select.
        apply(&mut c, &ev(EventKind::LoggedIn));
        apply(&mut c, &level("FeaturingSwords", "Duelist", 10));
        apply(&mut c, &took("melee1"));
        apply(&mut c, &level("YooReal", "Monk", 3));
        assert_eq!(c.name.as_deref(), Some("FeaturingSwords"), "no login since: not a switch");
        apply(&mut c, &took("life1"));
        apply(&mut c, &level("YooReal", "Monk", 4));
        apply(&mut c, &level("FeaturingSwords", "Duelist", 11));
        assert_eq!((c.class.as_str(), c.level), ("Duelist", 11));
        assert!(c.allocated.contains("melee1") && c.allocated.contains("life1"), "every passive stays yours");

        // Known now: their deaths and rewards don't touch you, even after a login.
        let bonus = EventKind::PermanentBonus { character: "YooReal".into(), bonus: "+10% to Cold Resistance".into(), lost: false };
        assert_eq!(apply(&mut c, &ev(bonus)).1, None, "their rewards aren't yours");
        let bonus = EventKind::PermanentBonus { character: "FeaturingSwords".into(), bonus: "+10% to Cold Resistance".into(), lost: false };
        assert!(apply(&mut c, &ev(bonus)).1.is_some());
        apply(&mut c, &ev(EventKind::LoggedIn));
        apply(&mut c, &level("YooReal", "Monk", 5));
        assert_eq!(c.name.as_deref(), Some("FeaturingSwords"));

        // Right after a login a new friend's level-up can come first: taken for
        // you until they join, or until you level up yourself.
        apply(&mut c, &ev(EventKind::LoggedIn));
        apply(&mut c, &level("RealYo", "Monk", 5));
        assert_eq!(c.name.as_deref(), Some("RealYo"), "can't tell yet");
        apply(&mut c, &took("life2"));
        apply(&mut c, &level("FeaturingSwords", "Duelist", 12));
        assert_eq!((c.name.as_deref(), c.level), (Some("FeaturingSwords"), 12), "back to you");
        assert!(c.allocated.contains("melee1") && c.allocated.contains("life2"), "including the passive taken meanwhile");
        apply(&mut c, &ev(EventKind::LoggedIn));
        apply(&mut c, &level("RealYo", "Monk", 6));
        assert_eq!(c.name.as_deref(), Some("FeaturingSwords"), "known now");

        // Or until they join.
        let mut c = Character::default();
        apply(&mut c, &level("Main", "Duelist", 10));
        apply(&mut c, &took("melee1"));
        apply(&mut c, &ev(EventKind::LoggedIn));
        apply(&mut c, &level("Friend", "Monk", 3));
        apply(&mut c, &took("life1"));
        apply(&mut c, &ev(EventKind::PlayerJoinedArea { character: "Friend".into() }));
        assert_eq!((c.name.as_deref(), c.level), (Some("Main"), 10), "back to you once they join");
        assert!(c.allocated.contains("melee1") && c.allocated.contains("life1"));

        // A friend already seen joining never takes over, even as the first name.
        let mut c = Character::default();
        apply(&mut c, &ev(EventKind::PlayerLeftArea { character: "BooKahki".into() }));
        apply(&mut c, &level("BooKahki", "Ranger", 3));
        assert_eq!(c.name, None);
        // A real switch to your alt, through character select, still works.
        apply(&mut c, &level("Main", "Duelist", 20));
        apply(&mut c, &ev(EventKind::LoggedIn));
        apply(&mut c, &level("Alt", "Witch", 2));
        assert_eq!(c.name.as_deref(), Some("Alt"));
    }

    /// Your buddy's case: their Lifeline, your level-ups in their log. The
    /// notable they took between yours stays taken.
    #[test]
    fn a_party_members_level_up_never_loses_your_passives() {
        let mut c = Character::default();
        let level = |name: &str, level: u32| ev(EventKind::LevelUp { character: name.into(), class: "Monk".into(), level });
        apply(&mut c, &ev(EventKind::LoggedIn));
        apply(&mut c, &level("RealYo", 8));
        apply(&mut c, &level("FeaturingSwords", 11));
        apply(&mut c, &ev(EventKind::PassiveAllocated { id: "evasion_and_energy_shield35_".into(), name: "Mindful Awareness".into() }));
        apply(&mut c, &level("RealYo", 9));
        assert_eq!(c.name.as_deref(), Some("RealYo"));
        assert!(c.allocated.contains("evasion_and_energy_shield35_"));
    }

    /// Replays a real log: `LIFELINE_CLIENT_LOG=<Client.txt> cargo test -p
    /// lifeline-app replays -- --ignored --nocapture` prints who it ends on.
    #[test]
    #[ignore]
    fn replays_a_real_log() {
        let path = std::env::var("LIFELINE_CLIENT_LOG").expect("LIFELINE_CLIENT_LOG");
        let bytes = std::fs::read(path).unwrap();
        let mut c = Character::default();
        let mut you = Vec::new();
        for line in String::from_utf8_lossy(&bytes).lines() {
            if let Some(e) = client_log::parse_line(line) {
                apply(&mut c, &e);
                if c.name.is_some() && you.last() != Some(&c.name) {
                    you.push(c.name.clone());
                }
            }
        }
        println!("you were: {:?}", you.iter().flatten().collect::<Vec<_>>());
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
