//! A ruleset's achievements (web/js/achievements.js): its look's `achievements` line names an
//! openachievements manifest and the triggers that say when each happens. Every name a trigger
//! uses must be something the ruleset has, every achievement must have a way to be unlocked, and
//! the icons must be there: a typo would otherwise only show as an achievement nobody can earn.
use openinn::{load_dir, Game};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;

const EVENTS: &[&str] = &[
    "phase", "arrive", "serve", "leave", "over", "idle", "away", "restart",
];
const OPS: &[&str] = &[">=", "<=", "==", "!=", ">", "<"];

#[test]
fn achievements_name_what_the_ruleset_has() {
    let games = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../games");
    let mut seen = 0;
    let mut dirs: Vec<_> = std::fs::read_dir(&games)
        .unwrap()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort();
    for dir in dirs {
        let rs = load_dir(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
        let line = rs
            .look
            .iter()
            .find(|(k, _)| k == "achievements")
            .map(|(_, v)| v.clone());
        let Some(line) = line else {
            assert!(
                !dir.join("achievements.json").exists(),
                "{}: achievements.json, but no `achievements` line in its look",
                dir.display()
            );
            continue;
        };
        seen += 1;
        let words: Vec<&str> = line.split_whitespace().collect();
        let read = |f: &str| -> Value {
            let p = dir.join(f);
            let text =
                std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
            serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
        };
        let manifest = read(words[0]);
        let triggers = read(words.get(1).copied().unwrap_or("triggers.json"));
        let g = Game::new(rs.clone(), "1");
        check(&dir.display().to_string(), &dir, &g, &manifest, &triggers);
    }
    assert!(seen >= 1, "no ruleset has achievements");
}

/// The ruleset's names, by kind.
struct Names {
    phases: BTreeSet<String>,
    guests: BTreeSet<String>,
    services: BTreeSet<String>,
    combos: BTreeSet<String>,
    units: BTreeSet<String>,
    rooms: BTreeSet<String>,
    layers: BTreeSet<String>,
    globals: BTreeSet<String>,
    idle: BTreeSet<String>,
    stats: BTreeSet<String>,
}

fn ids(v: &Value) -> BTreeSet<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| x["id"].as_str().map(String::from))
        .collect()
}

fn names(g: &Game) -> Names {
    let cat = g.rs.catalog();
    let snap = serde_json::to_value(g.snapshot()).unwrap();
    let mut idle = BTreeSet::new();
    for k in [
        "resources",
        "generators",
        "upgrades",
        "actions",
        "milestones",
        "prestiges",
    ] {
        idle.extend(ids(&snap["idle"][k]));
    }
    Names {
        phases: ids(&cat["phases"]),
        guests: ids(&cat["guests"]),
        services: ids(&cat["services"]),
        combos: ids(&cat["combos"]),
        units: ids(&cat["units"]),
        rooms: ids(&cat["rooms"]),
        layers: ids(&cat["layers"]),
        globals: snap["globals"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p[0].as_str().unwrap().to_string())
            .collect(),
        idle,
        stats: snap["stats"].as_object().unwrap().keys().cloned().collect(),
    }
}

/// A test: a value, or "<op> <value>".
fn test_ok(t: &Value) -> bool {
    match t {
        Value::String(s) => {
            let s = s.trim();
            match OPS.iter().find(|op| s.starts_with(*op)) {
                Some(op) => !s[op.len()..].trim().is_empty(),
                None => true,
            }
        }
        Value::Number(_) | Value::Bool(_) => true,
        _ => false,
    }
}

/// The plain value a test compares with, for names of things.
fn operand(t: &Value) -> Option<String> {
    let s = t.as_str()?.trim();
    let s = OPS
        .iter()
        .find(|op| s.starts_with(*op))
        .map_or(s, |op| s[op.len()..].trim());
    Some(s.to_string())
}

fn fact_ok(n: &Names, fact: &str) -> Result<(), String> {
    let parts: Vec<&str> = fact.split('.').collect();
    let has = |set: &BTreeSet<String>, x: &str, what: &str| {
        if set.contains(x) {
            Ok(())
        } else {
            Err(format!("{fact}: no {what} {x}"))
        }
    };
    match parts.as_slice() {
        ["guests"] | ["day"] | ["run"] | ["open"] | ["combos"] | ["idle", "milestones"] => Ok(()),
        ["global", r] => has(&n.globals, r, "global"),
        ["stats", k] => has(&n.stats, k, "stats field"),
        ["units", u] => has(&n.units, u, "unit"),
        ["cells", r] => has(&n.rooms, r, "room"),
        ["combos", c] => has(&n.combos, c, "combo"),
        ["max", l] => has(&n.layers, l, "layer"),
        ["max", l, r] => has(&n.layers, l, "layer").and(has(&n.rooms, r, "room")),
        ["idle", x] => has(&n.idle, x, "idle id"),
        _ => Err(format!("{fact}: not a fact")),
    }
}

fn tonight_ok(n: &Names, k: &str) -> Result<(), String> {
    match k.split_once('.') {
        None if ["served", "arrived", "happy", "angry", "kinds"].contains(&k) => Ok(()),
        Some(("served", s)) if n.services.contains(s) => Ok(()),
        Some(("arrived", g)) if n.guests.contains(g) => Ok(()),
        _ => Err(format!("tonight {k}: not a tally")),
    }
}

/// A `where` field that names something of the ruleset: phase, guest kind, service, combo, idle id.
fn where_ok(n: &Names, on: &str, k: &str, t: &Value) -> Result<(), String> {
    let Some(v) = operand(t) else { return Ok(()) };
    let bad = |what: &str| Err(format!("where {k}: no {what} {v}"));
    match (on, k) {
        ("phase", "phase") if !n.phases.contains(&v) => bad("phase"),
        ("arrive" | "serve" | "leave", "kind") if !n.guests.contains(&v) => bad("guest kind"),
        ("serve", "service") if !n.services.contains(&v) => bad("service"),
        ("serve", "combos") if !n.combos.contains(&v) => bad("combo"),
        ("idle", "kind")
            if !["unlock", "milestone", "upgrade", "prestige"].contains(&v.as_str()) =>
        {
            bad("idle event kind")
        }
        ("idle", "id") if !n.idle.contains(&v) => bad("idle id"),
        _ => Ok(()),
    }
}

fn conds(
    v: &Value,
    what: &str,
    ok: &mut dyn FnMut(&str, &Value) -> Result<(), String>,
) -> Result<(), String> {
    if v.is_null() {
        return Ok(());
    }
    let m = v.as_object().ok_or(format!("{what}: not an object"))?;
    for (k, t) in m {
        if !test_ok(t) {
            return Err(format!("{what} {k}: not a test: {t}"));
        }
        ok(k, t)?;
    }
    Ok(())
}

fn check(name: &str, dir: &Path, g: &Game, manifest: &Value, triggers: &Value) {
    let n = names(g);
    let fail = |m: String| panic!("{name}: {m}");
    let stats: BTreeSet<String> = ids(&manifest["stats"]);
    let achievements = manifest["achievements"].as_array().expect("achievements");
    assert!(!achievements.is_empty(), "{name}: no achievements");

    // A trigger for a stat: an event, a fact's gain or its best.
    for (id, t) in triggers["stats"].as_object().into_iter().flatten() {
        if !stats.contains(id) {
            fail(format!(
                "trigger for stat {id}, which the manifest does not have"
            ));
        }
        let r = if let Some(on) = t["on"].as_str() {
            if !EVENTS.contains(&on) {
                fail(format!("stat {id}: no event {on}"));
            }
            conds(&t["where"], "where", &mut |k, v| where_ok(&n, on, k, v))
        } else if let Some(f) = t["delta"].as_str().or(t["best"].as_str()) {
            fact_ok(&n, f)
        } else {
            Err("no on, delta or best".into())
        };
        r.unwrap_or_else(|e| fail(format!("stat {id}: {e}")));
    }
    for s in &stats {
        if triggers["stats"].get(s).is_none() {
            fail(format!("stat {s} has no trigger"));
        }
    }

    let trig = triggers["achievements"]
        .as_object()
        .cloned()
        .unwrap_or_default();
    for (id, t) in &trig {
        if !achievements.iter().any(|a| a["id"] == id.as_str()) {
            fail(format!(
                "trigger for {id}, which the manifest does not have"
            ));
        }
        let mut r = Ok(());
        if let Some(on) = t["on"].as_str() {
            if !EVENTS.contains(&on) {
                fail(format!("{id}: no event {on}"));
            }
            r = r.and(conds(&t["where"], "where", &mut |k, v| {
                where_ok(&n, on, k, v)
            }));
        }
        r = r
            .and(conds(&t["when"], "when", &mut |k, _| fact_ok(&n, k)))
            .and(conds(&t["night"], "night", &mut |k, _| fact_ok(&n, k)))
            .and(conds(&t["tonight"], "tonight", &mut |k, _| {
                tonight_ok(&n, k)
            }));
        if t["on"].is_null()
            && t["when"].is_null()
            && t["night"].is_null()
            && t["tonight"].is_null()
        {
            r = r.and(Err("no on, when, night or tonight".into()));
        }
        r.unwrap_or_else(|e| fail(format!("{id}: {e}")));
    }

    for a in achievements {
        let id = a["id"].as_str().unwrap();
        let by_stat =
            a["stat"].as_str().is_some_and(|s| stats.contains(s)) && a["threshold"].is_number();
        if !by_stat && !trig.contains_key(id) {
            fail(format!("{id} has neither a stat threshold nor a trigger"));
        }
        let icon = a["icon"]
            .as_str()
            .unwrap_or_else(|| panic!("{name}: {id} has no icon"));
        assert!(
            dir.join(icon).is_file(),
            "{name}: {id}: icon {icon} is missing"
        );
    }
}
