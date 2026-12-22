//! What the view relies on to sit guests on chairs: a guest being served stands in the cell of
//! the unit serving them (units take one cell, one to a cell), and no more guests are served at a
//! unit than it has seats. And every ruleset's `seats-<unit>` look lines name a seating unit and
//! read as anchors.
mod bot;

use openinn::{load_dir, Command, Game};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

fn rulesets() -> Vec<PathBuf> {
    let games = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../games");
    let mut dirs: Vec<_> = std::fs::read_dir(&games)
        .unwrap()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort();
    dirs
}

fn cost(g: &Game, c: &Command) -> f64 {
    match c {
        Command::Dig { room, .. } => g.rs.room(room).map_or(0.0, |r| g.rs.rooms[r].cost),
        Command::Build { unit, .. } => g.rs.unit(unit).map_or(0.0, |u| g.rs.units[u].cost),
        _ => 0.0,
    }
}

/// Every tick of a few nights: each guest being served is in the cell of a unit giving that
/// service, and no unit serves more guests than its seats.
fn check_served_guests(dir: &Path, nights: u32) -> usize {
    let rs = load_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
    let plan = bot::plan_for(dir);
    let mut g = Game::new(rs, "seats");
    let mut done = vec![false; plan.len()];
    let mut seen = 0;
    while !g.over && g.nights_done < nights {
        let snap = g.snapshot();
        if snap.build {
            for (i, c) in plan.iter().enumerate() {
                if !done[i] && g.money() - cost(&g, c) >= bot::RESERVE && g.apply(c.clone()).is_ok()
                {
                    done[i] = true;
                }
            }
            g.apply(Command::Next).expect("next");
            continue;
        }
        let units: HashMap<_, _> = snap
            .units
            .iter()
            .map(|u| ((u.x, u.y, u.z), u.unit.as_str()))
            .collect();
        let mut at: HashMap<(usize, usize, usize), u32> = HashMap::new();
        for guest in &snap.guests {
            let Some(busy) = &guest.busy else { continue };
            let s = g.rs.service(busy).unwrap();
            let cell = (guest.x, guest.y, guest.z);
            let unit = units.get(&cell).unwrap_or_else(|| {
                panic!(
                    "{}: guest {} served {busy} at {cell:?}, where no unit stands",
                    dir.display(),
                    guest.id
                )
            });
            let k = g.rs.unit(unit).unwrap();
            assert!(
                g.rs.services[s].units.contains(&k),
                "{}: guest {} served {busy} at a {unit}, which does not give it",
                dir.display(),
                guest.id
            );
            *at.entry(cell).or_default() += 1;
            seen += 1;
        }
        for (cell, n) in at {
            let k = g.rs.unit(units[&cell]).unwrap();
            assert!(
                n <= g.rs.units[k].seats,
                "{}: {n} guests at the {} at {cell:?}",
                dir.display(),
                units[&cell]
            );
        }
        g.apply(Command::Tick { n: 1 }).expect("tick");
    }
    seen
}

#[test]
fn served_guests_stand_at_the_unit_serving_them() {
    for dir in rulesets() {
        let seen = check_served_guests(&dir, 3);
        assert!(seen > 0, "{}: nobody was served", dir.display());
    }
}

#[test]
fn seat_anchors_name_seating_units() {
    for dir in rulesets() {
        let rs = load_dir(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
        for (key, line) in &rs.look {
            let Some(id) = key.strip_prefix("seats-") else {
                continue;
            };
            let k = rs
                .unit(id)
                .unwrap_or_else(|| panic!("{}: look {key}: no unit {id}", dir.display()));
            assert!(
                rs.units[k].seats > 0,
                "{}: look {key}: the {id} seats nobody",
                dir.display()
            );
            let anchors: Vec<&str> = line.split_whitespace().collect();
            assert!(
                !anchors.is_empty(),
                "{}: look {key} has no anchors",
                dir.display()
            );
            for a in anchors {
                let parts: Vec<&str> = a.split(':').collect();
                assert!(
                    (2..=5).contains(&parts.len())
                        && parts.iter().enumerate().all(|(i, p)| {
                            (i == 2 && p.is_empty())
                                || (i == 4 && *p == "stand")
                                || p.parse::<f64>().is_ok()
                        }),
                    "{}: look {key}: {a} is not x:z:degrees:y[:stand]",
                    dir.display()
                );
            }
        }
    }
}
