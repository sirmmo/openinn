//! Expected guests, treats and who sits where: `expect` brings a guest of a kind at a tick of the next
//! open phase (`with`: to sit beside an earlier expected guest), `treat` gives a guest a service on the
//! house, and `seating` says which seat of a unit each guest holds. A game that uses none of them
//! plays (and fingerprints) exactly as before.
use openinn::{load, Command, Event, Game};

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

fn game(text: &str, seed: &str) -> Game {
    let mut g = Game::new(load(&[("t.inn".into(), text.into())]).unwrap(), seed);
    for x in 0..8 {
        g.apply(Command::Dig {
            x,
            y: 1,
            z: 0,
            room: "hall".into(),
        })
        .unwrap();
    }
    for (x, unit) in [
        (1, "counter"),
        (2, "counter"),
        (3, "counter"),
        (5, "loo"),
        (7, "table"),
    ] {
        g.apply(Command::Build {
            x,
            y: 1,
            z: 0,
            unit: unit.into(),
        })
        .unwrap();
    }
    g
}

/// No one comes by chance: only the expected.
fn shut(text: &str) -> String {
    text.replace("    arrive 0.25\n", "    arrive 0\n")
}

fn expect(g: &mut Game, kind: &str, at: u32, with: Option<usize>) {
    g.apply(Command::Expect {
        guest: kind.into(),
        at,
        with,
    })
    .unwrap();
}

/// Runs the open phase tick by tick, with a hook after every tick; returns every event.
fn night(g: &mut Game, mut each: impl FnMut(&mut Game, &[Event])) -> Vec<Event> {
    g.apply(Command::Next).unwrap();
    let mut log = Vec::new();
    while !g.snapshot().build && !g.over {
        let e = g.apply(Command::Tick { n: 1 }).unwrap();
        each(g, &e);
        log.extend(e);
    }
    log
}

#[test]
fn an_expected_guest_comes_at_their_tick_and_only_then() {
    let text = shut(INN);
    let mut g = game(&text, "expect");
    expect(&mut g, "solo", 30, None);
    expect(&mut g, "group", 50, None);
    let mut came = Vec::new();
    let log = night(&mut g, |g, e| {
        for ev in e {
            if let Event::Arrive { kind, expected, .. } = ev {
                came.push((kind.clone(), *expected, g.snapshot().phase_tick));
            }
        }
    });
    assert_eq!(
        came,
        vec![("solo".into(), true, 31), ("group".into(), true, 51)],
        "{came:?}"
    );
    assert!(
        log.iter().any(|e| matches!(e, Event::Serve { .. })),
        "the expected guests were served"
    );
    // The expected lapse with the night: the next night nobody comes.
    let next = night(&mut g, |_, _| {});
    assert!(!next.iter().any(|e| matches!(e, Event::Arrive { .. })));
}

#[test]
fn a_guest_expected_with_another_sits_beside_them() {
    let text = shut(INN);
    let mut g = game(&text, "beside");
    // The first takes the table at the far end (group: `sits table`); the second, a solo who would
    // sit at the counter by the door, comes for them and sits at the table too.
    expect(&mut g, "group", 10, None);
    expect(&mut g, "solo", 25, Some(0));
    let mut seen = Vec::new();
    night(&mut g, |g, _| {
        let s = g.seating();
        if s.len() == 2 && seen.is_empty() {
            seen = s;
        }
    });
    assert_eq!(seen.len(), 2, "both held seats at once");
    assert!(
        seen.iter()
            .all(|s| s.unit == "table" && s.x == 7 && s.expected),
        "{seen:?}"
    );
    let mut slots: Vec<u32> = seen.iter().map(|s| s.slot).collect();
    slots.sort();
    assert_eq!(slots, vec![0, 1], "two seats of one table: {seen:?}");
    // Someone expected to be joined chooses a unit with room for two: a solo (who sits at the
    // counter) waits at a counter with both seats free for the one who comes for them.
    let mut g = game(&text, "awaited");
    expect(&mut g, "solo", 10, None);
    expect(&mut g, "solo", 25, Some(0));
    let mut both = Vec::new();
    night(&mut g, |g, _| {
        let s = g.seating();
        if s.len() == 2 && both.is_empty() {
            both = s;
        }
    });
    assert_eq!(both.len(), 2);
    assert_eq!(
        (both[0].x, both[0].unit.as_str()),
        (both[1].x, both[1].unit.as_str()),
        "{both:?}"
    );
    // Without the `with`, the solo sits at the counter.
    let mut g = game(&text, "beside");
    expect(&mut g, "group", 10, None);
    expect(&mut g, "solo", 25, None);
    let mut units = Vec::new();
    night(&mut g, |g, _| {
        for s in g.seating() {
            if !units.contains(&(s.kind.clone(), s.unit.clone())) {
                units.push((s.kind, s.unit));
            }
        }
    });
    assert!(
        units.contains(&("solo".into(), "counter".into())),
        "{units:?}"
    );
    assert!(g
        .apply(Command::Expect {
            guest: "solo".into(),
            at: 0,
            with: Some(5)
        })
        .is_err());
    assert!(g
        .apply(Command::Expect {
            guest: "nobody".into(),
            at: 0,
            with: None
        })
        .is_err());
}

#[test]
fn seats_are_numbered_lowest_free_first() {
    let mut g = game(INN, "slots");
    let mut ok = 0;
    night(&mut g, |g, _| {
        let s = g.seating();
        for a in &s {
            let mut same: Vec<u32> = s
                .iter()
                .filter(|b| (b.x, b.y) == (a.x, a.y))
                .map(|b| b.slot)
                .collect();
            same.sort();
            let n = same.len();
            same.dedup();
            assert_eq!(same.len(), n, "two guests on one seat: {s:?}");
            let seats = if a.unit == "table" { 4 } else { 2 };
            assert!(a.slot < seats, "{a:?}");
            ok += 1;
        }
    });
    assert!(ok > 50, "seats seen held {ok} times");
}

#[test]
fn a_treat_is_offered_first_and_on_the_house() {
    let text = shut(INN);
    let mut g = game(&text, "treat");
    expect(&mut g, "solo", 5, None);
    let mut treated = false;
    let log = night(&mut g, |g, e| {
        for ev in e {
            if let Event::Arrive { guest, .. } = ev {
                let guest = *guest;
                g.apply(Command::Treat {
                    guest,
                    service: "food".into(),
                })
                .unwrap();
                treated = true;
            }
        }
    });
    assert!(treated);
    for e in &log {
        if let Event::Serve {
            service,
            price,
            free,
            ..
        } = e
        {
            if service == "food" {
                assert!(*free && *price == 0.0, "{e:?}");
                return;
            }
        }
    }
    panic!("the treat was never given: {log:?}");
}

#[test]
fn a_treat_needs_an_open_door_and_a_guest() {
    let mut g = game(INN, "treat");
    assert!(
        g.apply(Command::Treat {
            guest: 1,
            service: "food".into()
        })
        .is_err(),
        "not while building"
    );
    g.apply(Command::Next).unwrap();
    assert!(g
        .apply(Command::Treat {
            guest: 999,
            service: "food".into()
        })
        .is_err());
}

#[test]
fn the_expected_replay_and_fingerprint() {
    let text = shut(INN);
    let mut g = game(&text, "replay");
    expect(&mut g, "solo", 20, None);
    expect(&mut g, "group", 22, Some(0));
    let before = g.fingerprint();
    night(&mut g, |_, _| {});
    let rs = load(&[("t.inn".into(), text.clone())]).unwrap();
    let again = Game::replay(rs, "replay", &g.commands).unwrap();
    assert_eq!(again.fingerprint(), g.fingerprint());
    // A guest still expected is part of the state.
    let mut h = game(&text, "replay");
    assert_ne!(h.fingerprint(), before);
    expect(&mut h, "solo", 20, None);
    expect(&mut h, "group", 22, Some(0));
    assert_eq!(h.fingerprint(), before);
}
