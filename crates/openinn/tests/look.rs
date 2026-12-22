//! Free text keeps `//`: look values (licence credits, `model-base`) and names, texts and
//! references hold addresses whole, while `#` still starts a comment. Look text is for the client,
//! so it never changes a season.
mod bot;

use openinn::{load, load_dir, Game};
use std::path::{Path, PathBuf};

const CREDIT: &str =
    "CC-BY-4.0 3D models by vinish.dev (https://vinish.dev/free-3d-models/), CC BY 4.0";

const RULES: &str = r#"
inn porch
    name The Porch (https://example.org/porch)   # a comment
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
    text See https://example.org/hall for more. # not this
end
need Air
    urgent 30
end
unit bench
    name Bench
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
look porch
    licence-x CC-BY-4.0 3D models by vinish.dev (https://vinish.dev/free-3d-models/), CC BY 4.0
    model-base https://ingmmo.com/nagori/      # where Foundry fetches the models
    background 080b17
end
"#;

fn look_of(rs: &openinn::Ruleset, key: &str) -> String {
    rs.look
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.clone())
        .unwrap_or_else(|| panic!("no look line {key}"))
}

#[test]
fn look_values_keep_their_addresses() {
    let rs = load(&[("porch.inn".into(), RULES.into())]).unwrap();
    assert_eq!(look_of(&rs, "licence-x"), CREDIT);
    assert_eq!(look_of(&rs, "model-base"), "https://ingmmo.com/nagori/");
    assert_eq!(
        look_of(&rs, "background"),
        "080b17",
        "`#` still starts a comment"
    );
    let c = rs.catalog();
    assert_eq!(c["look"]["licence-x"], CREDIT);
    assert_eq!(c["look"]["model-base"], "https://ingmmo.com/nagori/");
}

#[test]
fn names_and_texts_keep_their_addresses() {
    let rs = load(&[("porch.inn".into(), RULES.into())]).unwrap();
    let c = rs.catalog();
    assert_eq!(c["inn"]["name"], "The Porch (https://example.org/porch)");
    let hall = c["rooms"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == "hall")
        .unwrap();
    assert_eq!(hall["text"], "See https://example.org/hall for more.");
}

#[test]
fn rule_lines_still_take_double_slash_for_a_comment() {
    let rules = RULES.replace("    seats 2\n", "    seats 2 // two at a time\n");
    let rs = load(&[("porch.inn".into(), rules)]).unwrap();
    assert_eq!(rs.units[rs.unit("bench").unwrap()].seats, 2);
}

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

#[test]
fn the_built_in_credits_come_out_whole() {
    for dir in rulesets() {
        let rs = load_dir(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
        let credits: Vec<_> = rs
            .look
            .iter()
            .filter(|(k, _)| k.starts_with("licence-"))
            .collect();
        assert!(!credits.is_empty(), "{}: no licence lines", dir.display());
        for (k, v) in credits {
            assert!(
                !v.ends_with("(https:") && v.contains("://") && v.ends_with("CC0"),
                "{}: {k} is cut: {v:?}",
                dir.display()
            );
        }
    }
}

/// A ruleset's files with every look value cut at `//`, as GlassBox's tokeniser read them.
fn cut_looks(dir: &Path) -> Vec<(String, String)> {
    let mut names: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            let n = p.file_name().unwrap().to_string_lossy();
            n.ends_with(".inn")
                || n.ends_with(".gbx")
                || n.ends_with(".idle")
                || n.ends_with(".toml")
        })
        .collect();
    names.sort();
    names
        .iter()
        .map(|p| {
            let text = std::fs::read_to_string(p).unwrap();
            let mut in_look = false;
            let cut: Vec<&str> = text
                .lines()
                .map(|l| {
                    let head = l.split_whitespace().next().unwrap_or("");
                    if head == "look" {
                        in_look = true;
                    } else if head == "end" {
                        in_look = false;
                    } else if in_look {
                        return l.split("//").next().unwrap();
                    }
                    l
                })
                .collect();
            (
                p.file_name().unwrap().to_string_lossy().into_owned(),
                cut.join("\n"),
            )
        })
        .collect()
}

#[test]
fn look_text_never_changes_a_season() {
    for dir in rulesets() {
        let plan = bot::plan_for(&dir);
        let play = |rs: openinn::Ruleset| {
            let mut g = Game::new(rs, "look");
            let log = bot::season_with(&mut g, &plan);
            serde_json::to_string(&(log, g.snapshot())).unwrap()
        };
        let whole = load_dir(&dir).unwrap();
        let cut = load(&cut_looks(&dir)).unwrap();
        assert_ne!(
            whole.look,
            cut.look,
            "{}: no look value has //",
            dir.display()
        );
        assert!(
            play(whole) == play(cut),
            "{}: the season changed",
            dir.display()
        );
    }
}

#[test]
fn a_reference_may_give_its_scheme() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/workshop");
    let text = std::fs::read_to_string(dir.join("stall.inn")).unwrap();
    let url = |text: String| {
        load(&[("stall.inn".into(), text)]).unwrap().catalog()["craft"]["ingredients"][0]["refs"][0]
            ["url"]
            .clone()
    };
    let whole = text.replace(
        "ref Wikidata www.wikidata.org",
        "ref Wikidata https://www.wikidata.org",
    );
    assert_ne!(whole, text);
    assert_eq!(url(text), "https://www.wikidata.org/wiki/Q1111359");
    assert_eq!(url(whole), "https://www.wikidata.org/wiki/Q1111359");
}
