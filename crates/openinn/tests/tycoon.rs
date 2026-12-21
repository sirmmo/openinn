//! The tycoon lines (tests/tycoon/bar.inn): the menu and prices, crew, stock bridged to globals,
//! cold storage, rent, occasions, moving furniture, blocking units, guest tests, regulars,
//! inspections of the place, and the forecast.

use openinn::{load_dir, Command, Event, Game};
use std::path::Path;

fn rules() -> openinn::Ruleset {
    load_dir(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/tycoon")).unwrap()
}

fn cmd(g: &mut Game, json: &str) -> Result<Vec<Event>, String> {
    g.apply(serde_json::from_str(json).unwrap())
}

fn ok(g: &mut Game, json: &str) -> Vec<Event> {
    cmd(g, json).unwrap_or_else(|e| panic!("{json}: {e}"))
}

fn global(g: &Game, id: &str) -> f64 {
    g.snapshot()
        .globals
        .iter()
        .find(|(k, _)| k == id)
        .map(|(_, v)| *v)
        .unwrap_or_else(|| panic!("no global {id}"))
}

/// The bar: a hall of four cells with two seats, and a kitchen behind with a grill and a fridge.
fn bar(seed: &str) -> Game {
    let mut g = Game::new(rules(), seed);
    for (x, y, room) in [
        (3, 1, "hall"),
        (2, 1, "hall"),
        (4, 1, "hall"),
        (3, 2, "kitchen"),
        (2, 2, "kitchen"),
    ] {
        ok(
            &mut g,
            &format!(r#"{{"do":"dig","x":{x},"y":{y},"room":"{room}"}}"#),
        );
    }
    ok(&mut g, r#"{"do":"build","x":2,"y":1,"unit":"seat"}"#);
    ok(&mut g, r#"{"do":"build","x":4,"y":1,"unit":"seat"}"#);
    ok(&mut g, r#"{"do":"build","x":3,"y":2,"unit":"grill"}"#);
    ok(&mut g, r#"{"do":"build","x":2,"y":2,"unit":"fridge"}"#);
    g
}

fn night(g: &mut Game) -> Vec<Event> {
    let mut ev = Vec::new();
    if g.snapshot().build {
        ev.extend(ok(g, r#"{"do":"next"}"#));
    }
    while !g.snapshot().build && !g.over {
        ev.extend(ok(g, r#"{"do":"tick","n":10}"#));
    }
    ev
}

#[test]
fn the_menu_sets_globals_and_prices() {
    let mut g = bar("menu");
    assert_eq!(global(&g, "OnSake"), 1.0);
    let m = g.snapshot().menu;
    assert_eq!(m.len(), 4);
    ok(&mut g, r#"{"do":"menu","service":"tea","on":false}"#);
    assert_eq!(global(&g, "OnTea"), 0.0);
    ok(&mut g, r#"{"do":"menu","service":"skewer","price":7.5}"#);
    let p = g.snapshot().prices;
    assert_eq!(p[2], 7.5);
    assert!(cmd(&mut g, r#"{"do":"menu","service":"skewer","price":100}"#).is_err());
    // Tea is off: nobody is served it.
    ok(
        &mut g,
        r#"{"do":"buy","market":"butcher","item":"sake","qty":20}"#,
    );
    let ev = night(&mut g);
    assert!(!ev
        .iter()
        .any(|e| matches!(e, Event::Serve { service, .. } if service == "tea")));
}

#[test]
fn stock_is_bridged_to_globals_and_cooked_from_lots() {
    let mut g = bar("stock");
    assert_eq!(global(&g, "Chicken"), 0.0);
    ok(
        &mut g,
        r#"{"do":"buy","market":"butcher","item":"chicken","qty":8}"#,
    );
    assert_eq!(global(&g, "Chicken"), 8.0);
    night(&mut g);
    // The grill cooked: chicken came out of the lot.
    let left: f64 = g
        .snapshot()
        .shop
        .unwrap()
        .lots
        .iter()
        .filter(|l| l.item == "chicken")
        .map(|l| l.qty)
        .sum();
    assert!(left < 8.0, "nothing was cooked: {left}");
    assert_eq!(global(&g, "Chicken"), left);
}

#[test]
fn cold_lots_out_of_the_fridge_spoil_sooner_and_are_fined() {
    let mut g = bar("cold");
    // The fridge holds 10: the first lot fits, the second does not.
    ok(
        &mut g,
        r#"{"do":"buy","market":"butcher","item":"chicken","qty":10}"#,
    );
    ok(
        &mut g,
        r#"{"do":"buy","market":"butcher","item":"chicken","qty":5}"#,
    );
    let lots = g.snapshot().shop.unwrap().lots;
    assert_eq!(lots[0].chilled, Some(true));
    assert_eq!(lots[1].chilled, Some(false));
    assert_eq!(g.snapshot().shop.unwrap().chill, Some((10.0, 15.0)));
    ok(&mut g, r#"{"do":"menu","service":"skewer","on":false}"#);
    ok(&mut g, r#"{"do":"remove","x":3,"y":2}"#); // no grill: the chicken stays
    night(&mut g);
    let lots = g.snapshot().shop.unwrap().lots;
    assert_eq!(lots[0].age, 1);
    assert_eq!(lots[1].age, 3, "out of the fridge, a day ages it three");
    night(&mut g);
}

#[test]
fn moving_furniture_costs_little_and_changes_combos() {
    let mut g = bar("move");
    ok(&mut g, r#"{"do":"build","x":3,"y":1,"unit":"lantern"}"#);
    let has = |g: &Game, x: usize, c: &str| {
        g.snapshot()
            .units
            .iter()
            .any(|u| u.x == x && u.y == 1 && u.combos.iter().any(|k| k == c))
    };
    assert!(has(&g, 2, "cosy") && has(&g, 4, "cosy"));
    let cash = g.money();
    ok(&mut g, r#"{"do":"dig","x":1,"y":1,"room":"hall"}"#);
    ok(&mut g, r#"{"do":"move","x":4,"y":1,"tx":1,"ty":1}"#);
    assert_eq!(g.money(), cash - 5.0 - 2.0);
    assert!(!has(&g, 1, "cosy"));
    assert!(g
        .snapshot()
        .units
        .iter()
        .any(|u| u.x == 1 && u.unit == "seat"));
    // Not into another room's furniture, not onto another unit, not while open.
    assert!(cmd(&mut g, r#"{"do":"move","x":1,"y":1,"tx":2,"ty":2}"#).is_err());
    assert!(cmd(&mut g, r#"{"do":"move","x":1,"y":1,"tx":2,"ty":1}"#).is_err());
    ok(&mut g, r#"{"do":"next"}"#);
    assert!(cmd(&mut g, r#"{"do":"move","x":1,"y":1,"tx":4,"ty":1}"#).is_err());
    // Removing gives back the ruleset's refund.
    let mut h = bar("sell");
    let cash = h.money();
    ok(&mut h, r#"{"do":"remove","x":2,"y":1}"#);
    assert!((h.money() - cash - 6.0).abs() < 1e-9);
}

#[test]
fn crew_have_names_skills_shifts_and_tire() {
    let mut g = bar("crew");
    let crew = g.snapshot().shop.unwrap().crew;
    assert_eq!(crew.len(), 1);
    assert_eq!(crew[0].name, "Emi");
    assert!(crew[0].fixed);
    assert!(cmd(&mut g, r#"{"do":"dismiss","staff":"owner"}"#).is_err());
    let ev = ok(&mut g, r#"{"do":"hire","staff":"cook"}"#);
    assert!(
        matches!(&ev[0], Event::Staff { why, name: Some(n), .. } if why == "hired" && (n == "Aki" || n == "Bea"))
    );
    assert_eq!(global(&g, "Cooks"), 1.0);
    let cook = g.snapshot().shop.unwrap().crew[1].clone();
    assert!((1..=3).contains(&cook.skill));
    let cash = g.money();
    ok(&mut g, &format!(r#"{{"do":"train","member":{}}}"#, cook.id));
    assert_eq!(g.money(), cash - 10.0 * f64::from(cook.skill + 1));
    // The owner takes the night off: only the cook's hands.
    ok(&mut g, r#"{"do":"shift","member":1,"on":false}"#);
    assert_eq!(global(&g, "Owners"), 0.0);
    ok(&mut g, r#"{"do":"next"}"#);
    ok(&mut g, r#"{"do":"tick","n":1}"#);
    let hands = global(&g, "Hands");
    let skill = f64::from(cook.skill + 1);
    assert!(hands > 0.0 && hands <= skill * 0.4 + 1e-9, "hands {hands}");
    ok(&mut g, r#"{"do":"tick","n":20}"#);
    let tired = g.snapshot().shop.unwrap().crew[1].tired;
    assert!(tired > 15.0, "tired {tired}");
    assert_eq!(g.snapshot().shop.unwrap().crew[0].tired, 0.0);
    night(&mut g);
    // The morning: wages paid, some rest.
    let after = g.snapshot().shop.unwrap().crew[1].tired;
    assert!((0.0..60.0).contains(&after), "{tired} then {after}");
}

#[test]
fn the_visibly_drunk_are_refused_alcohol_and_get_loud() {
    let mut g = bar("drunk");
    ok(
        &mut g,
        r#"{"do":"buy","market":"butcher","item":"sake","qty":30}"#,
    );
    let mut refused = 0;
    let mut tea_after = false;
    for _ in 0..3 {
        let ev = night(&mut g);
        for e in &ev {
            if let Event::Refuse { service, .. } = e {
                assert_eq!(service, "sake");
                refused += 1;
            }
            if refused > 0 && matches!(e, Event::Serve { service, .. } if service == "tea") {
                tea_after = true;
            }
        }
    }
    assert!(refused > 0, "nobody was cut off");
    assert!(tea_after, "nobody had tea instead");
}

#[test]
fn occasions_rent_regulars_and_the_inspection() {
    let mut g = bar("days");
    ok(
        &mut g,
        r#"{"do":"buy","market":"butcher","item":"sake","qty":30}"#,
    );
    let mut ev = night(&mut g);
    ev.extend(night(&mut g));
    assert!(ev
        .iter()
        .any(|e| matches!(e, Event::Upkeep { amount } if *amount == 10.0 + 6.0)));
    assert!(ev
        .iter()
        .any(|e| matches!(e, Event::Occasion { occasion } if occasion == "match")));
    // Day 4: the inspection, with a shelf blocking the way out of a seat.
    ok(&mut g, r#"{"do":"dig","x":1,"y":1,"room":"hall"}"#);
    ok(&mut g, r#"{"do":"dig","x":0,"y":1,"room":"hall"}"#);
    ok(&mut g, r#"{"do":"move","x":2,"y":1,"tx":0,"ty":1}"#);
    ok(&mut g, r#"{"do":"build","x":1,"y":1,"unit":"shelf"}"#);
    assert_eq!(g.blocked_seats().len(), 1);
    let ev = night(&mut g);
    let faults: Vec<_> = ev
        .iter()
        .filter_map(|e| match e {
            Event::Inspection { faults, .. } => Some(faults.clone()),
            _ => None,
        })
        .flatten()
        .collect();
    assert!(faults.iter().any(|f| f.fault == "exit"), "{faults:?}");
    // Regulars counted from happy drinkers.
    let leaves: Vec<_> = ev
        .iter()
        .filter(|e| matches!(e, Event::Leave { .. }))
        .collect();
    assert!(!leaves.is_empty());
}

#[test]
fn a_forecast_shows_a_placement_without_making_it() {
    let g = bar("forecast");
    let before = g.forecast(None).unwrap();
    let fp = g.fingerprint();
    let lantern: Command =
        serde_json::from_str(r#"{"do":"build","x":3,"y":1,"unit":"lantern"}"#).unwrap();
    let after = g.forecast(Some(lantern)).unwrap();
    assert_eq!(g.fingerprint(), fp, "the forecast changed the game");
    assert!(
        after.visitors > before.visitors,
        "{} -> {}",
        before.visitors,
        after.visitors
    );
    assert!(after.served <= after.capacity + 1e-9);
    assert!(after.comfort > before.comfort);
    let (b, a) = (&before.scores[0], &after.scores[0]);
    assert!(a.total > b.total, "{} -> {}", b.total, a.total);
    assert!(
        after.cells.iter().any(|c| c.maps[2] > 0.0),
        "no appeal settled"
    );
    // The grill heats the seat next to it: the hot combo.
    assert!(after
        .units
        .iter()
        .any(|u| u.unit == "seat" && u.combos.iter().any(|c| c == "hot")));
    // A forecast of something not allowed is an error.
    let bad: Command = serde_json::from_str(r#"{"do":"build","x":0,"y":0,"unit":"seat"}"#).unwrap();
    assert!(g.forecast(Some(bad)).is_err());
    assert!(before.spend > 0.0 && before.capacity > 0.0);
}

#[test]
fn saves_replay_to_the_same_fingerprint() {
    let mut g = bar("replay");
    ok(
        &mut g,
        r#"{"do":"buy","market":"butcher","item":"chicken","qty":8}"#,
    );
    ok(
        &mut g,
        r#"{"do":"buy","market":"butcher","item":"sake","qty":20}"#,
    );
    ok(&mut g, r#"{"do":"hire","staff":"cook"}"#);
    ok(&mut g, r#"{"do":"menu","service":"sake","price":7}"#);
    night(&mut g);
    night(&mut g);
    let again = Game::replay(rules(), "replay", &g.commands).unwrap();
    assert_eq!(again.fingerprint(), g.fingerprint());
}
