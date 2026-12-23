//! Seats held for the visit: units with `hold` keep a guest's seat for the whole visit, and guests choose
//! their seat by their `sits` lines, the layers they like and dislike, and the walk.
use openinn::{load, Command, Event, Game};
use std::collections::HashMap;

const INN: &str = r#"
inn t
    name Seat Test
    grid 8 3
    entrance 0 0 hall
    money Gold
    reputation Rep 2
    start Gold 5000
    nights 2
    guests 12
end
phase day
    build
end
phase night
    length 200
    open
    night
    arrive 0.25
end
layer Noise
    decay 0.4
    diffuse 0.1
    max 30
end
room hall
    cost 1
end
need Welcome
    urgent 50
end
need Hunger
    urgent 40
end
need Toilet
    urgent 30
end
unit counter
    in hall
    seats 2
    hold
end
unit table
    in hall
    seats 4
    hold
end
unit loo
    in hall
    seats 1
end
unit radio
    in hall
    seats 0
end
unitRule hum
    appliesTo radio
    map Noise out 6 radius 1
end
service sitdown
    at counter table
    need Welcome 100
    price 1
    time 3
end
service food
    at counter table
    need Hunger 60
    price 5
    time 8
end
service flush
    at loo
    need Toilet 100
    time 4
end
guest solo
    purse 100 100
    stay 120 120
    patience 30
    need Welcome 0 100
    need Hunger 1 20
    need Toilet 0.6 0
    sits counter 1
end
guest group
    purse 100 100
    stay 120 120
    patience 30
    need Welcome 0 100
    need Hunger 1 20
    need Toilet 0.6 0
    sits table 1
end
"#;

/// The same inn with one quiet kind of guest, who minds noise, instead of solo and group.
fn quiet_inn() -> String {
    let at = INN.find("guest solo").unwrap();
    INN[..at].to_string()
        + "guest quiet\n    purse 100 100\n    stay 60 60\n    patience 30\n    need Welcome 0 100\n    dislike map Noise greater 1 0.01\nend\n"
}

fn game(text: &str) -> Game {
    Game::new(load(&[("t.inn".into(), text.into())]).unwrap(), "seats")
}

fn build(g: &mut Game, x: usize, unit: &str) {
    g.apply(Command::Build {
        x,
        y: 1,
        z: 0,
        unit: unit.into(),
    })
    .unwrap();
}

/// The hall along y = 1 under the entrance, with a counter by the door, a loo, a table at the
/// far end.
fn hall(text: &str) -> Game {
    let mut g = game(text);
    for x in 0..8 {
        g.apply(Command::Dig {
            x,
            y: 1,
            z: 0,
            room: "hall".into(),
        })
        .unwrap();
    }
    g
}

/// Plays a night tick by tick; returns every event with the snapshot it came after.
fn night(g: &mut Game) -> Vec<(Event, openinn::Snapshot)> {
    g.apply(Command::Next).unwrap();
    let mut log = Vec::new();
    while !g.snapshot().build && !g.over {
        let before = g.snapshot();
        for u in &before.units {
            let k = g.rs.unit(&u.unit).unwrap();
            assert!(
                u.seated <= g.rs.units[k].seats,
                "{} holds {} seats",
                u.unit,
                u.seated
            );
        }
        for e in g.apply(Command::Tick { n: 1 }).unwrap() {
            log.push((e, before.clone()));
        }
    }
    log
}

#[test]
fn a_guest_keeps_one_seat_for_the_whole_visit() {
    let mut g = hall(INN);
    build(&mut g, 1, "counter");
    build(&mut g, 4, "loo");
    build(&mut g, 7, "table");
    let log = night(&mut g);
    let mut seat: HashMap<u32, (usize, usize)> = HashMap::new();
    let (mut meals, mut flushes, mut kept) = (0, 0, 0);
    for (e, _) in &log {
        if let Event::Serve {
            guest,
            service,
            x,
            y,
            ..
        } = e
        {
            if service == "flush" {
                flushes += 1;
                continue;
            }
            meals += 1;
            match seat.get(guest) {
                Some(&at) => {
                    assert_eq!(at, (*x, *y), "guest {guest} moved seats");
                    kept += 1;
                }
                None => {
                    seat.insert(*guest, (*x, *y));
                }
            }
        }
    }
    assert!(
        meals > 20 && kept > 10 && flushes > 3,
        "{meals} meals, {kept} at a kept seat, {flushes} flushes"
    );
    // Guests hold their seat while away at the loo: the snapshot says where it is.
    let held_away = log.iter().any(|(_, s)| {
        s.guests
            .iter()
            .any(|q| q.busy.as_deref() == Some("flush") && q.seat.is_some())
    });
    assert!(held_away, "nobody at the loo held a seat");
}

#[test]
fn guests_choose_the_seats_they_like() {
    // Four guests in at most: a seat each wherever they like.
    let mut g = hall(&INN.replace("    guests 12", "    guests 4"));
    build(&mut g, 1, "counter");
    build(&mut g, 7, "table");
    let mut log = night(&mut g);
    log.extend(night(&mut g));
    // Who sat down where: the counter is by the door, the table at the far end.
    let mut at: HashMap<(String, usize), u32> = HashMap::new();
    let mut kinds: HashMap<u32, String> = HashMap::new();
    for (e, _) in &log {
        match e {
            Event::Arrive { guest, kind, .. } => {
                kinds.insert(*guest, kind.clone());
            }
            Event::Serve {
                guest, service, x, ..
            } if service == "sitdown" => {
                *at.entry((kinds[guest].clone(), *x)).or_default() += 1;
            }
            _ => {}
        }
    }
    let n = |k: &str, x: usize| at.get(&(k.to_string(), x)).copied().unwrap_or(0);
    assert!(n("group", 7) >= 3 && n("group", 1) == 0, "{at:?}");
    assert!(n("solo", 1) > n("solo", 7), "{at:?}");
}

#[test]
fn nobody_leaves_for_want_of_a_seat_while_one_is_free() {
    let mut g = hall(INN);
    build(&mut g, 1, "counter");
    build(&mut g, 7, "table");
    let log = night(&mut g);
    let mut tables = 0;
    for (e, before) in &log {
        if let Event::Serve { service, x, .. } = e {
            if service == "sitdown" && *x == 7 {
                tables += 1;
            }
        }
        if let Event::Leave { why, .. } = e {
            if why == "no welcome to be had" {
                let held: u32 = before.units.iter().map(|u| u.seated).sum();
                assert_eq!(
                    held, 6,
                    "a guest left without a seat while {} of 6 were held",
                    held
                );
            }
        }
    }
    assert!(tables > 5, "the far table seated {tables}");
}

#[test]
fn noise_puts_a_guest_off_a_nearer_seat() {
    let first_seat = |radio: bool| {
        let mut g = hall(&quiet_inn());
        build(&mut g, 2, "table");
        build(&mut g, 6, "table");
        if radio {
            build(&mut g, 3, "radio");
        }
        night(&mut g).into_iter().find_map(|(e, _)| match e {
            Event::Serve { service, x, .. } if service == "sitdown" => Some(x),
            _ => None,
        })
    };
    assert_eq!(first_seat(false), Some(2), "the nearer table, in quiet");
    assert_eq!(
        first_seat(true),
        Some(6),
        "the far table, away from the radio"
    );
}

#[test]
fn seating_lines_are_checked() {
    let bad = INN.replace("sits table 1", "sits sofa 1");
    let e = load(&[("t.inn".into(), bad)]).unwrap_err().to_string();
    assert!(e.contains("sofa"), "{e}");
    let rs = load(&[(
        "t.inn".into(),
        INN.replace("    guests 12", "    guests 12\n    seating 0.2 50"),
    )])
    .unwrap();
    assert_eq!(rs.inn.seating, (0.2, 50.0));
    let cat = rs.catalog();
    assert_eq!(cat["units"][0]["hold"], true);
    assert_eq!(cat["units"][2]["hold"], false);
}

/// The hall with a counter of two seats by the door and nothing else: a full house most nights.
fn small_house(text: &str) -> (Game, Vec<(Event, openinn::Snapshot)>) {
    let mut g = hall(text);
    build(&mut g, 1, "counter");
    let mut log = night(&mut g);
    log.extend(night(&mut g));
    (g, log)
}

#[test]
fn a_full_house_turns_guests_away_at_a_small_cost() {
    let text = INN.replace("    guests 12", "    guests 12\n    turned-away 0.05");
    let (g, log) = small_house(&text);
    let served: std::collections::HashSet<u32> = log
        .iter()
        .filter_map(|(e, _)| match e {
            Event::Serve { guest, .. } => Some(*guest),
            _ => None,
        })
        .collect();
    let (mut turned, mut reviews) = (0, 0);
    for (e, before) in &log {
        if let Event::Leave {
            guest,
            turned: t,
            why,
            ..
        } = e
        {
            if *t {
                turned += 1;
                assert!(
                    !served.contains(guest),
                    "guest {guest} was served, then turned away"
                );
                assert!(
                    why == "no welcome to be had" || why == "closing time",
                    "{why}"
                );
                if why != "closing time" {
                    let held: u32 = before.units.iter().map(|u| u.seated).sum();
                    assert_eq!(held, 2, "turned away with a seat free");
                }
            } else {
                reviews += 1;
            }
        }
    }
    assert!(turned > 3, "{turned} turned away");
    assert_eq!(g.turned, turned);
    // Turned away guests write no review: they are neither happy nor angry.
    assert_eq!(g.stats.happy + g.stats.angry, reviews);
    let s = serde_json::to_value(g.snapshot()).unwrap();
    assert_eq!(s["turned"], turned);
    assert_eq!(g.rs.catalog()["inn"]["turned_away"], 0.05);
    // The same nights without the line: the same guests leave with a review, and it costs more.
    let (plain, plain_log) = small_house(INN);
    assert_eq!(plain.turned, 0);
    assert!(plain_log
        .iter()
        .all(|(e, _)| !matches!(e, Event::Leave { turned: true, .. })));
    assert!(serde_json::to_value(plain.snapshot())
        .unwrap()
        .get("turned")
        .is_none());
    assert!(plain.rs.catalog()["inn"].get("turned_away").is_none());
    let rep = |g: &Game| {
        g.snapshot()
            .globals
            .iter()
            .find(|(k, _)| k == "Rep")
            .unwrap()
            .1
    };
    assert!(
        rep(&g) > rep(&plain),
        "{} with the line, {} without",
        rep(&g),
        rep(&plain)
    );
}

#[test]
fn a_guest_who_was_served_is_never_turned_away() {
    // The counter serves the welcome but not the food: guests sit, then wait for food in vain.
    let text = INN
        .replace("    guests 12", "    guests 12\n    turned-away 0.05")
        .replace(
            "service food\n    at counter table",
            "service food\n    at table",
        );
    let (_, log) = small_house(&text);
    let served: std::collections::HashSet<u32> = log
        .iter()
        .filter_map(|(e, _)| match e {
            Event::Serve { guest, .. } => Some(*guest),
            _ => None,
        })
        .collect();
    let mut hungry = 0;
    for (e, _) in &log {
        if let Event::Leave {
            guest, turned, why, ..
        } = e
        {
            if served.contains(guest) {
                assert!(!turned, "guest {guest} was served, then turned away");
            }
            if why == "no hunger to be had" {
                hungry += 1;
                assert!(!turned, "no table at all is not a full house");
            }
        }
    }
    assert!(hungry > 0, "nobody went hungry");
}
