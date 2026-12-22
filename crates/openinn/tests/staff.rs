//! The crew at work, as the view draws them (`snapshot().staff`, crewwork.rs): who is at which
//! station, who serves whom, only while the doors are open, the same on every replay, and nothing
//! of it in a ruleset without crew. tests/staff/ is a counter with a kitchen behind.

mod bot;

use openinn::{load_dir, Command, Game, Snapshot, StaffView, TaskKind};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

fn rules() -> openinn::Ruleset {
    load_dir(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/staff")).unwrap()
}

fn ok(g: &mut Game, json: &str) {
    g.apply(serde_json::from_str(json).unwrap())
        .unwrap_or_else(|e| panic!("{json}: {e}"));
}

/// The counter at y = 1 (three seats), the kitchen behind it at y = 2: grill, board, sink.
fn shop(seed: &str, hire: &[&str]) -> Game {
    let mut g = Game::new(rules(), seed);
    for (x, y, room) in [
        (3, 1, "hall"),
        (2, 1, "hall"),
        (4, 1, "hall"),
        (2, 2, "kitchen"),
        (3, 2, "kitchen"),
        (4, 2, "kitchen"),
    ] {
        ok(
            &mut g,
            &format!(r#"{{"do":"dig","x":{x},"y":{y},"room":"{room}"}}"#),
        );
    }
    for (x, y, unit) in [
        (2, 1, "seat"),
        (3, 1, "seat"),
        (4, 1, "seat"),
        (2, 2, "grill"),
        (3, 2, "board"),
        (4, 2, "sink"),
    ] {
        ok(
            &mut g,
            &format!(r#"{{"do":"build","x":{x},"y":{y},"unit":"{unit}"}}"#),
        );
    }
    for s in hire {
        ok(&mut g, &format!(r#"{{"do":"hire","staff":"{s}"}}"#));
    }
    g
}

/// Plays a night tick by tick; every snapshot of it.
fn night(g: &mut Game) -> Vec<Snapshot> {
    if g.snapshot().build {
        g.apply(Command::Next).unwrap();
    }
    let mut out = Vec::new();
    while !g.snapshot().build && !g.over {
        g.apply(Command::Tick { n: 1 }).unwrap();
        let s = g.snapshot();
        if !s.build {
            out.push(s);
        }
    }
    out
}

fn tasks(snaps: &[Snapshot]) -> Vec<&StaffView> {
    snaps.iter().flat_map(|s| s.staff.iter()).collect()
}

#[test]
fn the_owner_alone_cooks_and_serves_in_turn() {
    let mut g = shop("alone", &[]);
    assert!(g.snapshot().staff.is_empty(), "nobody is drawn by day");
    let snaps = night(&mut g);
    let all = tasks(&snaps);
    assert!(all.iter().all(|m| m.name == "Emi" && m.staff == "owner"));
    let units: BTreeSet<&str> = all
        .iter()
        .filter(|m| m.task == TaskKind::Work)
        .filter_map(|m| m.unit.as_deref())
        .collect();
    // One pair of hands, the stations seen to in turn over the night (the sink washes while she
    // carries plates: nobody is drawn at it then).
    assert!(
        units.contains("grill") && units.contains("board"),
        "{units:?}"
    );
    assert!(all.iter().any(|m| m.task == TaskKind::Serve));
    // The day after: nobody drawn again.
    assert!(g.snapshot().staff.is_empty());
}

#[test]
fn each_kind_does_its_own_work() {
    let mut g = shop("crew", &["cook", "server", "dishwasher"]);
    let snaps = night(&mut g);
    let mut seen: BTreeMap<(String, TaskKind), BTreeSet<String>> = BTreeMap::new();
    for s in &snaps {
        assert_eq!(s.staff.len(), 4, "the four on shift, every tick");
        // Never two at one station.
        let mut at = BTreeSet::new();
        for m in s.staff.iter().filter(|m| m.task == TaskKind::Work) {
            assert!(at.insert(m.at.unwrap()), "two at {:?}", m.at);
        }
        for m in &s.staff {
            seen.entry((m.staff.clone(), m.task))
                .or_default()
                .insert(m.unit.clone().unwrap_or_default());
            match m.task {
                TaskKind::Serve => {
                    // Serving a guest who is in, at the seat they are served at.
                    let guest = m.guest.expect("whom");
                    if m.since + 1 == s.phase_tick {
                        let gv = s.guests.iter().find(|g| g.id == guest).expect("the guest");
                        assert_eq!([gv.x, gv.y, gv.z], m.at.unwrap());
                    }
                    assert_eq!(m.work.as_deref(), Some("Floor"));
                }
                TaskKind::Work => assert!(m.work.is_some() && m.unit.is_some()),
                TaskKind::Clear => assert_eq!(m.unit.as_deref(), Some("seat")),
                TaskKind::Idle => assert!(m.guest.is_none()),
            }
        }
    }
    let did =
        |staff: &str, task: TaskKind| seen.get(&(staff.into(), task)).cloned().unwrap_or_default();
    assert!(did("cook", TaskKind::Work).contains("grill"), "{seen:?}");
    assert_eq!(did("cook", TaskKind::Serve), BTreeSet::new());
    assert!(did("server", TaskKind::Serve).contains("seat"), "{seen:?}");
    assert!(!did("server", TaskKind::Work).contains("grill"));
    assert_eq!(
        did("dishwasher", TaskKind::Work),
        BTreeSet::from(["sink".to_string()])
    );
    assert!(did("dishwasher", TaskKind::Serve).is_empty());
}

#[test]
fn off_shift_is_not_drawn() {
    let mut g = shop("shift", &["cook"]);
    let cook = night(&mut g)[0]
        .staff
        .iter()
        .find(|m| m.staff == "cook")
        .unwrap()
        .id;
    ok(
        &mut g,
        &format!(r#"{{"do":"shift","member":{cook},"on":false}}"#),
    );
    let snaps = night(&mut g);
    assert!(tasks(&snaps).iter().all(|m| m.id != cook));
    assert!(tasks(&snaps).iter().any(|m| m.name == "Emi"));
}

#[test]
fn a_replay_draws_the_same_crew() {
    let mut g = shop("replay", &["cook", "server"]);
    let mut first = Vec::new();
    for _ in 0..2 {
        first.extend(
            night(&mut g)
                .into_iter()
                .map(|s| serde_json::to_string(&s.staff).unwrap()),
        );
    }
    let again = Game::replay(rules(), "replay", &g.commands).unwrap();
    assert_eq!(again.fingerprint(), g.fingerprint());
    assert_eq!(
        serde_json::to_string(&again.snapshot()).unwrap(),
        serde_json::to_string(&g.snapshot()).unwrap()
    );
    // Tick by tick, too: the same commands one tick at a time give the same tasks.
    let mut h = shop("replay", &["cook", "server"]);
    let mut second = Vec::new();
    for _ in 0..2 {
        second.extend(
            night(&mut h)
                .into_iter()
                .map(|s| serde_json::to_string(&s.staff).unwrap()),
        );
    }
    assert_eq!(first, second);
}

#[test]
fn rulesets_without_crew_have_no_staff() {
    let dir = bot::dungeon_dir();
    let mut g = Game::new(load_dir(&dir).unwrap(), "3");
    bot::season_with_nights(&mut g, &bot::plan_for(&dir), 2);
    let json = serde_json::to_value(g.snapshot()).unwrap();
    assert!(json.get("staff").is_none());
    while g.snapshot().build {
        g.apply(Command::Next).unwrap();
    }
    g.apply(Command::Tick { n: 5 }).unwrap();
    assert!(serde_json::to_value(g.snapshot())
        .unwrap()
        .get("staff")
        .is_none());
}
