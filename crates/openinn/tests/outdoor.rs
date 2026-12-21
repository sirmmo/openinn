//! Outdoor rooms: dug and furnished like the others, joined to rooms indoors only through doors.
//! A ruleset without them plays as before (the built-in rulesets' tests).

use openinn::{load, Event, Game};

const RULES: &str = r#"
inn porch
    grid 6 4
    entrance 2 0 hall
    money Cash
    reputation Rep 1
    start Cash 500
    nights 2
    guests 4
end
phase day
    build
end
phase night
    length 60
    open
    night
    arrive 0.2
end
room hall
end
room porch
    outdoor covered
end
room yard
    outdoor
end
need Air
    urgent 30
end
unit bench
    seats 2
    cost 0
end
service air
    at bench
    need Air 100
    time 2
end
guest smoker
    purse 5 5
    stay 20 30
    patience 6
    need Air 0 50
end
"#;

/// The hall (2..3, 0..1) with a covered porch beside it at (4, 0..1) and a bench out there.
fn porch(door: bool) -> Game {
    let rs = load(&[("porch.inn".into(), RULES.into())]).unwrap();
    let mut g = Game::new(rs, "porch");
    let walls = if door {
        r#"[{"x":3,"y":1,"side":"e","door":true}]"#
    } else {
        "[]"
    };
    let plan = format!(
        r#"{{"do":"plan","cells":[{{"x":3,"y":0,"room":"hall"}},{{"x":2,"y":1,"room":"hall"}},{{"x":3,"y":1,"room":"hall"}},
        {{"x":4,"y":0,"room":"porch"}},{{"x":4,"y":1,"room":"porch"}},{{"x":5,"y":1,"room":"yard"}}],"walls":{walls}}}"#
    );
    g.apply(serde_json::from_str(&plan).unwrap()).unwrap();
    g.apply(serde_json::from_str(r#"{"do":"build","x":4,"y":1,"unit":"bench"}"#).unwrap())
        .unwrap();
    g
}

fn night(g: &mut Game) -> Vec<Event> {
    let mut ev = g
        .apply(serde_json::from_str(r#"{"do":"next"}"#).unwrap())
        .unwrap();
    while !g.snapshot().build && !g.over {
        ev.extend(
            g.apply(serde_json::from_str(r#"{"do":"tick","n":5}"#).unwrap())
                .unwrap(),
        );
    }
    ev
}

#[test]
fn outdoor_rooms_are_read_and_listed() {
    let rs = load(&[("porch.inn".into(), RULES.into())]).unwrap();
    let c = rs.catalog();
    let room = |id: &str| {
        c["rooms"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] == id)
            .unwrap()
            .clone()
    };
    assert_eq!(room("porch")["outdoor"], true);
    assert_eq!(room("porch")["covered"], true);
    assert_eq!(room("yard")["covered"], false);
    assert_eq!(room("hall")["outdoor"], false);
    let bad = RULES.replace("outdoor covered", "outdoor roofed");
    assert!(load(&[("porch.inn".into(), bad)]).is_err());
}

#[test]
fn without_a_door_the_porch_is_out_of_reach() {
    let mut g = porch(false);
    let ev = night(&mut g);
    assert!(
        !ev.iter().any(|e| matches!(e, Event::Serve { .. })),
        "served through a wall"
    );
    assert!(ev
        .iter()
        .any(|e| matches!(e, Event::Leave { why, .. } if why.starts_with("no "))));
}

#[test]
fn through_a_door_guests_step_out() {
    let mut g = porch(true);
    let ev = night(&mut g);
    assert!(ev
        .iter()
        .any(|e| matches!(e, Event::Serve { service, .. } if service == "air")));
    // Outdoor cells join each other as usual (the porch and the yard).
    g.apply(serde_json::from_str(r#"{"do":"build","x":5,"y":1,"unit":"bench"}"#).unwrap())
        .unwrap();
    // Taking the door away closes the gap again.
    g.apply(serde_json::from_str(r#"{"do":"unwall","x":3,"y":1,"side":"e"}"#).unwrap())
        .unwrap();
    let ev = night(&mut g);
    assert!(!ev.iter().any(|e| matches!(e, Event::Serve { .. })));
}
