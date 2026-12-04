//! The workshop's blocks (tests/workshop/stall.inn): the calendar and seasons, buying, gathering,
//! gardens, preparing (qualities, recipes, equipment, vehicles), dispensing (efficacy, toxicity,
//! prescriptions), staff, inspections and public preparations, supplies from outside, saves.

use openinn::{efficacy, load_dir, Command, Event, Game};
use std::path::Path;

fn rules() -> openinn::Ruleset {
    load_dir(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/workshop")).unwrap()
}

fn game(seed: &str) -> Game {
    Game::new(rules(), seed)
}

fn cmd(g: &mut Game, json: &str) -> Result<Vec<Event>, String> {
    g.apply(serde_json::from_str(json).unwrap())
}

fn ok(g: &mut Game, json: &str) -> Vec<Event> {
    cmd(g, json).unwrap_or_else(|e| panic!("{json}: {e}"))
}

fn shop(g: &Game) -> openinn::ShopView {
    g.snapshot().shop.unwrap()
}

fn global(g: &Game, id: &str) -> f64 {
    g.snapshot()
        .globals
        .iter()
        .find(|(k, _)| k == id)
        .map(|(_, v)| *v)
        .unwrap()
}

fn lot_of(g: &Game, item: &str) -> u32 {
    shop(g)
        .lots
        .iter()
        .find(|l| l.item == item)
        .unwrap_or_else(|| panic!("no lot of {item}"))
        .id
}

fn build(g: &mut Game, x: usize, y: usize, room: &str, unit: &str) {
    let _ = cmd(
        g,
        &format!(r#"{{"do":"dig","x":{x},"y":{y},"room":"{room}"}}"#),
    );
    ok(
        g,
        &format!(r#"{{"do":"build","x":{x},"y":{y},"unit":"{unit}"}}"#),
    );
}

/// Ends the day: the morning, then the open phase run out.
fn next_day(g: &mut Game) {
    if g.snapshot().build {
        ok(g, r#"{"do":"next"}"#);
    }
    while !g.snapshot().build && !g.over {
        ok(g, r#"{"do":"tick","n":20}"#);
    }
}

#[test]
fn the_catalog_lists_the_workshop() {
    let rs = rules();
    let c = rs.catalog();
    let craft = &c["craft"];
    assert_eq!(craft["calendar"]["seasons"][1]["id"], "winter");
    assert_eq!(craft["ingredients"][0]["quality"]["heat"], 2.0);
    assert_eq!(
        craft["ingredients"][0]["refs"][0]["url"],
        "https://www.wikidata.org/wiki/Q1111359"
    );
    assert_eq!(craft["recipes"][1]["for"][0], "gripes");
    assert_eq!(craft["recipes"][2]["invented"], true);
    assert_eq!(craft["units"][0]["id"], "cupboard");
    // Rulesets without workshop blocks have no `craft` and no `shop`.
    let old =
        load_dir(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../games/dungeon-inn")).unwrap();
    assert!(old.catalog().get("craft").is_none());
    let snap = serde_json::to_value(Game::new(old, "1").snapshot()).unwrap();
    assert!(snap.get("shop").is_none());
}

#[test]
fn the_calendar_turns_seasons_and_years() {
    let mut g = game("cal");
    let s = shop(&g);
    assert_eq!(
        (s.year, s.season.as_str(), s.season_day),
        (1600, "summer", 1)
    );
    let mut seen = Vec::new();
    for _ in 0..5 {
        next_day(&mut g);
        let s = shop(&g);
        seen.push((s.season.clone(), s.season_day, s.year));
    }
    assert_eq!(seen[2], ("winter".to_string(), 1, 1600));
    next_day(&mut g);
    assert!(g.over, "six nights make the season");
    let g2 = game("cal");
    assert_eq!(g2.date(7), (0, 1601, 1));
}

#[test]
fn markets_sell_by_season_and_restock() {
    let mut g = game("market");
    let s = shop(&g);
    let fair = &s.markets[0];
    assert!(
        fair.offers.iter().all(|o| o.ingredient != "henbane"),
        "henbane only in winter"
    );
    let senna = fair
        .offers
        .iter()
        .find(|o| o.ingredient == "senna")
        .unwrap();
    assert!(
        (senna.price - 4.0).abs() <= 0.4 + 1e-9,
        "prices vary by a tenth"
    );
    let money = global(&g, "Coins");
    let ev = ok(
        &mut g,
        r#"{"do":"buy","market":"fair","item":"senna","qty":2}"#,
    );
    assert!(ev
        .iter()
        .any(|e| matches!(e, Event::Bought { qty, .. } if *qty == 2.0)));
    assert!((global(&g, "Coins") - (money - senna.price * 2.0)).abs() < 1e-6);
    assert!(cmd(
        &mut g,
        r#"{"do":"buy","market":"fair","item":"senna","qty":9}"#
    )
    .is_err());
    for _ in 0..3 {
        next_day(&mut g);
    }
    assert!(shop(&g).markets[0]
        .offers
        .iter()
        .any(|o| o.ingredient == "henbane"));
}

#[test]
fn gathering_depends_on_the_season_and_shuts_the_shop() {
    let mut g = game("gather");
    let ev = ok(&mut g, r#"{"do":"gather","site":"meadow"}"#);
    let items = gathered(&ev);
    let names: Vec<_> = items.iter().map(|(i, _)| i.as_str()).collect();
    assert!(names.contains(&"mallow") && names.contains(&"sage"));
    // The trip took the day: it is the next morning, and nobody came.
    assert_eq!(g.day, 2);
    assert!(g.snapshot().build);
    assert_eq!(g.stats.arrived, 0);
    // In winter, no mallow and no rose.
    while shop(&g).season != "winter" {
        next_day(&mut g);
    }
    let ev = ok(&mut g, r#"{"do":"gather","site":"meadow"}"#);
    let items = gathered(&ev);
    assert!(items.iter().all(|(i, _)| i == "sage"), "{items:?}");
    // A helper goes instead, and the shop stays open; there must be one.
    assert!(cmd(&mut g, r#"{"do":"gather","site":"meadow","helper":true}"#).is_err());
    ok(&mut g, r#"{"do":"hire","staff":"boy"}"#);
    let day = g.day;
    ok(&mut g, r#"{"do":"gather","site":"meadow","helper":true}"#);
    assert_eq!(g.day, day);
    assert!(cmd(&mut g, r#"{"do":"gather","site":"meadow","helper":true}"#).is_err());
}

fn gathered(ev: &[Event]) -> Vec<(String, f64)> {
    ev.iter()
        .find_map(|e| match e {
            Event::Gathered { items, .. } => Some(items.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{ev:?}"))
}

#[test]
fn gardens_grow_in_their_season() {
    let mut g = game("garden");
    ok(&mut g, r#"{"do":"dig","x":0,"y":1,"room":"yard"}"#);
    ok(&mut g, r#"{"do":"build","x":0,"y":1,"unit":"sagebed"}"#);
    next_day(&mut g);
    let sage: f64 = shop(&g)
        .lots
        .iter()
        .filter(|l| l.item == "sage")
        .map(|l| l.qty)
        .sum();
    assert_eq!(sage, 1.0);
    next_day(&mut g);
    next_day(&mut g); // winter: nothing grows
    let sage2: f64 = shop(&g)
        .lots
        .iter()
        .filter(|l| l.item == "sage")
        .map(|l| l.qty)
        .sum();
    assert_eq!(sage2, 2.0);
}

#[test]
fn preparing_mixes_qualities_and_finds_recipes() {
    let mut g = game("prep");
    ok(
        &mut g,
        r#"{"do":"buy","market":"fair","item":"sage","qty":4}"#,
    );
    ok(
        &mut g,
        r#"{"do":"buy","market":"fair","item":"rose","qty":2}"#,
    );
    // No mortar yet.
    assert!(cmd(
        &mut g,
        r#"{"do":"prepare","method":"grind","parts":[["sage",2],["rose",1]]}"#
    )
    .unwrap_err()
    .contains("Mortar"));
    build(&mut g, 1, 0, "shop", "mortar");
    let p = g
        .preview("grind", &[("sage".into(), 2.0), ("rose".into(), 1.0)])
        .unwrap();
    assert_eq!(p.recipe.as_deref(), Some("dust"));
    // (2*2 + 1*-1)/3 = 1, (2*2 + 1*1)/3 = 1.67
    assert_eq!(p.quality, vec![1.0, 1.67]);
    assert!(p.problem.is_none());
    // Proportions far from the book's make something else.
    let other = g
        .preview("grind", &[("sage".into(), 1.0), ("rose".into(), 2.0)])
        .unwrap();
    assert_eq!(other.recipe, None);
    assert!(cmd(
        &mut g,
        r#"{"do":"prepare","method":"grind","parts":[["sage",1],["rose",2]],"recipe":"dust"}"#
    )
    .is_err());
    let hours = global(&g, "Hours");
    let ev = ok(
        &mut g,
        r#"{"do":"prepare","method":"grind","parts":[["sage",2],["rose",1]]}"#,
    );
    assert!(ev.iter().any(
        |e| matches!(e, Event::Prepared { recipe: Some(r), doses, .. } if r == "dust" && *doses == 3.0)
    ));
    assert_eq!(global(&g, "Hours"), hours - 1.0);
    let s = shop(&g);
    assert_eq!(s.lots.iter().find(|l| l.item == "sage").unwrap().qty, 2.0);
    assert_eq!(s.lots.iter().find(|l| l.item == "rose").unwrap().qty, 1.0);
    // A vehicle: preserving needs half honey.
    ok(
        &mut g,
        r#"{"do":"buy","market":"fair","item":"senna","qty":2}"#,
    );
    assert!(g
        .preview("preserve", &[("senna".into(), 2.0)])
        .unwrap()
        .problem
        .unwrap()
        .contains("Honey"));
}

#[test]
fn equipment_and_technique_shift_strength() {
    let mut g = game("still");
    build(&mut g, 1, 0, "shop", "still");
    g.apply(Command::Buy {
        market: "fair".into(),
        item: "sage".into(),
        qty: 4.0,
    })
    .unwrap();
    let p = g.preview("distil", &[("sage".into(), 4.0)]).unwrap();
    // Distilling dries by one degree (2 -> 3) and the still makes it 1.1 * 1.2 strong.
    assert_eq!(p.quality, vec![2.0, 3.0]);
    assert_eq!(p.potency, 1.32);
    assert_eq!(p.doses, 2.0);
}

#[test]
fn efficacy_is_the_contrary_of_the_distemper() {
    let rs = rules();
    let c = &rs.craft;
    let chill = c.ailment("chill").unwrap();
    // A chill is cold and moist (-2, -2): hot and dry (2, 2) with enough soothing cures it.
    assert_eq!(efficacy(c, chill, &[2.0, 2.0], &[1.0, 0.0], 1.0), 1.0);
    // One degree off on both axes: 1 - sqrt(2)/4.
    assert_eq!(efficacy(c, chill, &[1.0, 1.0], &[1.0, 0.0], 1.0), 0.65);
    // The wrong way round does nothing.
    assert_eq!(efficacy(c, chill, &[-2.0, -2.0], &[1.0, 0.0], 1.0), 0.0);
    // Without the virtue it wants, only 40%.
    assert_eq!(efficacy(c, chill, &[2.0, 2.0], &[0.0, 0.0], 1.0), 0.4);
}

/// Opens the stall until a guest of `kind` with `ailment` is waiting; returns their id.
fn wait_for(g: &mut Game, kind: &str, ailment: Option<&str>) -> u32 {
    for _ in 0..400 {
        if g.snapshot().build {
            ok(g, r#"{"do":"next"}"#);
        }
        if let Some(x) =
            g.snapshot().guests.iter().find(|x| {
                x.kind == kind && ailment.map_or(true, |a| x.ailment.as_deref() == Some(a))
            })
        {
            return x.id;
        }
        ok(g, r#"{"do":"tick","n":1}"#);
    }
    panic!("no {kind} came");
}

#[test]
fn dispensing_cures_pays_and_reviews() {
    let mut g = game("cure-3");
    ok(
        &mut g,
        r#"{"do":"buy","market":"fair","item":"sage","qty":6}"#,
    );
    let guest = wait_for(&mut g, "villager", Some("chill"));
    let lot = lot_of(&g, "sage");
    let (eff, harm) = g.assess(guest, lot).unwrap();
    // Sage as a simple: hot and dry 2, soothing 1, at the simple's strength 0.8.
    assert_eq!((eff, harm), (0.8, 0.0));
    let money = global(&g, "Coins");
    let rep = global(&g, "Repute");
    let ev = ok(
        &mut g,
        &format!(r#"{{"do":"dispense","guest":{guest},"lot":{lot}}}"#),
    );
    let Event::Dispense {
        efficacy,
        price,
        cured,
        ..
    } = &ev[0]
    else {
        panic!("{ev:?}")
    };
    assert!(*cured && *efficacy >= 0.6);
    assert!((global(&g, "Coins") - money - price).abs() < 1e-6);
    assert!(
        global(&g, "Repute") > rep,
        "a cured guest speaks well of the stall"
    );
    assert!(matches!(&ev[1], Event::Leave { why, .. } if why == "cured"));
    assert_eq!(shop(&g).stats.cured, 1);
}

#[test]
fn poisons_harm_and_bring_an_inquiry() {
    let mut g = game("harm");
    g.apply(Command::Supply {
        market: "town".into(),
        item: "henbane".into(),
        qty: 3.0,
        price: 2.0,
        adulterated: false,
    })
    .unwrap();
    ok(
        &mut g,
        r#"{"do":"buy","market":"town","item":"henbane","qty":2}"#,
    );
    let child = wait_for(&mut g, "child", None);
    let lot = lot_of(&g, "henbane");
    // Henbane is toxic 3 a dose; a child bears 0.4: harm 2.6, past the lethal 2.
    assert_eq!(g.assess(child, lot).unwrap().1, 2.6);
    let rep = global(&g, "Repute");
    let ev = ok(
        &mut g,
        &format!(r#"{{"do":"dispense","guest":{child},"lot":{lot}}}"#),
    );
    assert!(matches!(&ev[0], Event::Dispense { died: true, .. }));
    // An inquiry: the henbane left is a poison not locked away.
    let inq = ev
        .iter()
        .find_map(|e| match e {
            Event::Inspection { why, faults, .. } => Some((why.clone(), faults.clone())),
            _ => None,
        })
        .unwrap();
    assert_eq!(inq.0, "death");
    assert!(inq
        .1
        .iter()
        .any(|f| f.fault == "unlocked" && f.item == "henbane"));
    assert!(global(&g, "Repute") < rep - 10.0);
    assert_eq!(shop(&g).stats.died, 1);
}

#[test]
fn inspections_fine_false_spoiled_and_unlocked_goods() {
    // Find a seed where the fair's sage is false (30% of batches).
    let mut seed = 0;
    let mut g = loop {
        let mut g = game(&format!("insp-{seed}"));
        g.apply(Command::Buy {
            market: "fair".into(),
            item: "sage".into(),
            qty: 1.0,
        })
        .unwrap();
        let lot = lot_of(&g, "sage");
        let ev = g.apply(Command::Assay { lot }).unwrap();
        if matches!(
            &ev[0],
            Event::Assayed {
                adulterated: true,
                ..
            }
        ) {
            break g;
        }
        seed += 1;
        assert!(seed < 100);
    };
    assert_eq!(shop(&g).lots[0].false_known, Some(true));
    // Mallow keeps three days: gather it and let it spoil, while the visits come.
    ok(
        &mut g,
        r#"{"do":"buy","market":"fair","item":"rose","qty":1}"#,
    );
    g.apply(Command::Supply {
        market: "town".into(),
        item: "henbane".into(),
        qty: 3.0,
        price: 2.0,
        adulterated: false,
    })
    .unwrap();
    ok(
        &mut g,
        r#"{"do":"buy","market":"town","item":"henbane","qty":1}"#,
    );
    ok(
        &mut g,
        r#"{"do":"buy","market":"town","item":"henbane","qty":1}"#,
    );
    // One cupboard locks one lot of poison: the other is fined.
    build(&mut g, 1, 0, "shop", "cupboard");
    let mut faults = Vec::new();
    for _ in 0..5 {
        if g.over {
            break;
        }
        if g.snapshot().build {
            for e in g.apply(Command::Next).unwrap() {
                if let Event::Inspection { faults: f, .. } = e {
                    faults.extend(f);
                }
            }
        }
        while !g.snapshot().build && !g.over {
            for e in g.apply(Command::Tick { n: 20 }).unwrap() {
                if let Event::Inspection { faults: f, .. } = e {
                    faults.extend(f);
                }
            }
        }
    }
    let kinds: Vec<_> = faults.iter().map(|f| f.fault.as_str()).collect();
    assert!(kinds.contains(&"false"), "{faults:?}");
    assert!(kinds.contains(&"unlocked"), "{faults:?}");
    assert!(shop(&g).stats.fines > 0.0);
    assert!(
        shop(&g).lots.iter().all(|l| l.item != "sage"),
        "false goods are taken"
    );
}

#[test]
fn public_preparations_are_inspected() {
    let mut g = game("public");
    build(&mut g, 1, 0, "shop", "still");
    ok(&mut g, r#"{"do":"gather","site":"meadow"}"#);
    let have = |g: &Game, i: &str| -> f64 {
        shop(g)
            .lots
            .iter()
            .filter(|l| l.item == i)
            .map(|l| l.qty)
            .sum()
    };
    while have(&g, "rose") < 1.0 {
        ok(
            &mut g,
            r#"{"do":"buy","market":"fair","item":"rose","qty":1}"#,
        );
    }
    let day = g.day;
    let ev = ok(
        &mut g,
        r#"{"do":"prepare","method":"distil","parts":[["mallow",1],["rose",1]]}"#,
    );
    let ceremony = ev
        .iter()
        .find_map(|e| match e {
            Event::Ceremony { ok, recipe, .. } => Some((*ok, recipe.clone())),
            _ => None,
        })
        .unwrap();
    assert_eq!(ceremony.1, "public_water");
    // The ceremony took the day.
    assert_eq!(g.day, day + 1);
    if ceremony.0 {
        assert!(shop(&g).lots.iter().any(|l| l.approved));
    }
}

#[test]
fn prescriptions_and_once_guests() {
    let mut g = game("rx");
    let mut asked = 0;
    let mut lords = 0;
    while !g.over {
        if g.snapshot().build {
            ok(&mut g, r#"{"do":"next"}"#);
            continue;
        }
        for e in g.apply(Command::Tick { n: 1 }).unwrap() {
            if let Event::Arrive { kind, .. } = &e {
                if kind == "lord" {
                    lords += 1;
                }
            }
        }
        if g.snapshot()
            .guests
            .iter()
            .any(|x| x.asks.as_deref() == Some("lenitive"))
        {
            asked += 1;
        }
    }
    assert!(lords <= 1, "the lord comes once");
    assert!(asked > 0, "some villagers bring a prescription");
}

#[test]
fn staff_cost_wages_and_give_time() {
    let mut g = game("staff");
    assert_eq!(global(&g, "Hours"), 6.0);
    ok(&mut g, r#"{"do":"hire","staff":"boy"}"#);
    assert_eq!(global(&g, "Hours"), 8.0);
    assert_eq!(global(&g, "Coins"), 95.0);
    next_day(&mut g);
    assert_eq!(global(&g, "Hours"), 8.0);
    assert!(global(&g, "Coins") <= 94.0);
    ok(&mut g, r#"{"do":"hire","staff":"boy"}"#);
    assert!(
        cmd(&mut g, r#"{"do":"hire","staff":"boy"}"#).is_err(),
        "at most two"
    );
    ok(&mut g, r#"{"do":"dismiss","staff":"boy"}"#);
    assert_eq!(global(&g, "Helpers"), 1.0);
}

#[test]
fn saves_replay_to_the_same_fingerprint() {
    let mut g = game("replay");
    ok(
        &mut g,
        r#"{"do":"buy","market":"fair","item":"sage","qty":3}"#,
    );
    ok(&mut g, r#"{"do":"gather","site":"meadow"}"#);
    let guest = wait_for(&mut g, "villager", None);
    let lot = lot_of(&g, "sage");
    ok(
        &mut g,
        &format!(r#"{{"do":"dispense","guest":{guest},"lot":{lot}}}"#),
    );
    next_day(&mut g);
    let again = Game::replay(rules(), "replay", &g.commands).unwrap();
    assert_eq!(again.fingerprint(), g.fingerprint());
    let other = Game::new(rules(), "other");
    assert_ne!(
        other.fingerprint(),
        Game::new(rules(), "replay").fingerprint()
    );
}
