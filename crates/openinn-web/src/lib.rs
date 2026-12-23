//! OpenInn in the browser. The page sends JSON requests and gets JSON answers through three
//! functions, with no generated glue (`web/js/engine.js` wraps them):
//!
//! ```js
//! const bytes = new TextEncoder().encode(JSON.stringify(request));
//! const ptr = wasm.inn_alloc(bytes.length);
//! new Uint8Array(wasm.memory.buffer, ptr, bytes.length).set(bytes);
//! const out = wasm.inn_call(ptr, bytes.length);      // frees the request
//! const answer = JSON.parse(new TextDecoder().decode(
//!     new Uint8Array(wasm.memory.buffer, out, wasm.inn_out_len())));
//! ```
//!
//! Requests (`op`):
//!
//! * `start` `{files: [[name, text], ...], seed, mode?, commands?}`: compiles the ruleset and
//!   starts a game (`season` or `endless`; replaying `commands`, a save). Answers
//!   `{catalog, view, events}`.
//! * `apply` `{command}` (`{"do": "dig", "x": 1, "y": 2, "room": "taproom"}`, see
//!   `openinn::Command`): answers `{view, events}`, or `{error}` and nothing changes.
//! * `view`; `save` (answers `{seed, mode, commands}`); `fingerprint` (answers `{fingerprint}`, a
//!   hash of the whole game, to compare two replays).
//! * `preview` `{method, parts: [[ingredient, n], ...]}`: what a preparation would make, and why it
//!   cannot be made now if it cannot (the workshop's blocks; answers `{preview}`).
//! * `assess` `{guest, lot}`: how well a lot would answer a guest's ailment, and the harm it would
//!   do them (answers `{efficacy, harm}`).
//! * `forecast` `{command?}`: the shop as it would be with the command applied (a placement:
//!   `build`, `move`, `remove`...), its layers settled, with its score, expected guests and
//!   takings (answers `{forecast}`); nothing changes.
//! * `export`: the building as a watabou Dwellings JSON document (answers `{dwellings}`).
//! * `import` `{dwellings, mode?}`: a Dwellings document as a plan for a new game of the started
//!   ruleset (answers `{plan, warnings}`: start a game with `commands: [plan]`).

use std::cell::RefCell;

use openinn::{dwellings, load, Command, Game, Mode, Ruleset};
use serde_json::{json, Value};

thread_local! {
    static GAME: RefCell<Option<Game>> = const { RefCell::new(None) };
    static RULES: RefCell<Option<Ruleset>> = const { RefCell::new(None) };
    static OUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// Room for a request of `len` bytes.
#[no_mangle]
pub extern "C" fn inn_alloc(len: usize) -> *mut u8 {
    let mut v = Vec::<u8>::with_capacity(len.max(1));
    let p = v.as_mut_ptr();
    std::mem::forget(v);
    p
}

/// Answers the request at `ptr` (and frees it); the answer is at the returned pointer, for
/// [`inn_out_len`] bytes, until the next call.
///
/// # Safety
/// `ptr` must come from [`inn_alloc`] with `len` bytes written.
#[no_mangle]
pub unsafe extern "C" fn inn_call(ptr: *mut u8, len: usize) -> *const u8 {
    let bytes = Vec::from_raw_parts(ptr, len, len.max(1));
    let answer = match std::str::from_utf8(&bytes)
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(t).ok())
    {
        Some(req) => handle(&req).unwrap_or_else(|e| json!({ "error": e })),
        None => json!({ "error": "the request is not JSON" }),
    };
    OUT.with(|o| {
        let mut o = o.borrow_mut();
        *o = answer.to_string().into_bytes();
        o.as_ptr()
    })
}

#[no_mangle]
pub extern "C" fn inn_out_len() -> usize {
    OUT.with(|o| o.borrow().len())
}

/// Answers one request (also usable natively, for tests).
pub fn handle(req: &Value) -> Result<Value, String> {
    let op = req["op"].as_str().ok_or("`op` is missing")?;
    match op {
        "start" => {
            let files: Vec<(String, String)> =
                serde_json::from_value(req["files"].clone()).map_err(|e| format!("files: {e}"))?;
            let seed = req["seed"].as_str().unwrap_or("1");
            let mode: Mode = match req.get("mode").filter(|m| !m.is_null()) {
                Some(m) => serde_json::from_value(m.clone()).map_err(|e| format!("mode: {e}"))?,
                None => Mode::Season,
            };
            let rs = load(&files).map_err(|e| e.to_string())?;
            let catalog = rs.catalog();
            RULES.with(|r| *r.borrow_mut() = Some(rs.clone()));
            let mut game = Game::with_mode(rs, seed, mode);
            let mut events = Vec::new();
            if let Some(cmds) = req.get("commands").filter(|c| !c.is_null()) {
                let cmds: Vec<Command> =
                    serde_json::from_value(cmds.clone()).map_err(|e| format!("commands: {e}"))?;
                for c in cmds {
                    events.extend(
                        game.apply(c)
                            .map_err(|e| format!("the save does not replay: {e}"))?,
                    );
                }
            }
            let view = serde_json::to_value(game.snapshot()).map_err(|e| e.to_string())?;
            GAME.with(|g| *g.borrow_mut() = Some(game));
            Ok(json!({ "catalog": catalog, "view": view, "events": events }))
        }
        _ => GAME.with(|g| {
            let mut g = g.borrow_mut();
            let game = g.as_mut().ok_or("start a game first")?;
            match op {
                "apply" => {
                    let c: Command = serde_json::from_value(req["command"].clone())
                        .map_err(|e| format!("command: {e}"))?;
                    let events = game.apply(c)?;
                    // `"seating": true` adds who holds which seat (as the `seating` op).
                    if req["seating"].as_bool() == Some(true) {
                        return Ok(json!({ "view": game.snapshot(), "events": events, "seating": game.seating() }));
                    }
                    Ok(json!({ "view": game.snapshot(), "events": events }))
                }
                "view" => Ok(json!({ "view": game.snapshot() })),
                // Who holds which seat at the units that `hold` seats, and which of the unit's
                // seats (not in the view: see Game::seating).
                "seating" => Ok(json!({ "seating": game.seating() })),
                // The shop as it would be with a command applied (or as it is), its layers
                // settled: a placement's effect before it is made. Nothing changes.
                "forecast" => {
                    let c: Option<Command> = match req.get("command").filter(|c| !c.is_null()) {
                        Some(c) => Some(
                            serde_json::from_value(c.clone())
                                .map_err(|e| format!("command: {e}"))?,
                        ),
                        None => None,
                    };
                    Ok(json!({ "forecast": game.forecast(c)? }))
                }
                "fingerprint" => Ok(json!({ "fingerprint": game.fingerprint() })),
                // What a preparation would make, without making it (the workshop's blocks).
                "preview" => {
                    let parts: Vec<(String, f64)> = serde_json::from_value(req["parts"].clone())
                        .map_err(|e| format!("parts: {e}"))?;
                    let method = req["method"].as_str().ok_or("`method` is missing")?;
                    Ok(json!({ "preview": game.preview(method, &parts)? }))
                }
                // How well a lot would answer a guest's ailment, and the harm it would do.
                "assess" => {
                    let guest = req["guest"].as_u64().ok_or("`guest` is missing")? as u32;
                    let lot = req["lot"].as_u64().ok_or("`lot` is missing")? as u32;
                    let (efficacy, harm) = game.assess(guest, lot)?;
                    Ok(json!({ "efficacy": efficacy, "harm": harm }))
                }
                "save" => {
                    Ok(json!({ "seed": game.seed, "mode": game.mode, "commands": game.commands }))
                }
                "export" => Ok(json!({ "dwellings": dwellings::export(game) })),
                "import" => {
                    let mode: Mode = match req.get("mode").filter(|m| !m.is_null()) {
                        Some(m) => {
                            serde_json::from_value(m.clone()).map_err(|e| format!("mode: {e}"))?
                        }
                        None => game.mode,
                    };
                    let rs = RULES
                        .with(|r| r.borrow().clone())
                        .ok_or("start a game first")?;
                    let im = dwellings::import(&rs, mode, &req["dwellings"])?;
                    Ok(json!({ "plan": im.plan, "warnings": im.warnings }))
                }
                _ => Err(format!("unknown op {op:?}")),
            }
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files() -> Value {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../games/dungeon-inn");
        let mut out = Vec::new();
        for name in [
            "economy.gbx",
            "inn.inn",
            "idle.toml",
            "params.toml",
            "ledger.idle",
        ] {
            out.push(json!([
                name,
                std::fs::read_to_string(dir.join(name)).unwrap()
            ]));
        }
        Value::Array(out)
    }

    #[test]
    fn messages_play_and_save_a_game() {
        let a = handle(&json!({ "op": "start", "files": files(), "seed": "web" })).unwrap();
        assert_eq!(a["catalog"]["inn"]["name"], "The Gilded Mimic");
        assert_eq!(a["view"]["phase"], "day");
        let dig =
            json!({ "op": "apply", "command": { "do": "dig", "x": 6, "y": 1, "room": "taproom" } });
        assert!(
            handle(&dig).unwrap()["view"]["cells"]
                .as_array()
                .unwrap()
                .len()
                == 2
        );
        assert!(handle(&dig).unwrap_err().contains("already dug"));
        handle(&json!({ "op": "apply", "command": { "do": "next" } })).unwrap();
        let t = handle(&json!({ "op": "apply", "command": { "do": "tick", "n": 30 } })).unwrap();
        assert_eq!(t["view"]["phase_tick"], 30);
        let save = handle(&json!({ "op": "save" })).unwrap();
        let b = handle(&json!({ "op": "start", "files": files(), "seed": save["seed"], "commands": save["commands"] })).unwrap();
        assert_eq!(b["view"], t["view"]);
    }

    #[test]
    fn the_workshop_previews_and_fingerprints() {
        let dir =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../openinn/tests/workshop");
        let files = json!([[
            "stall.inn",
            std::fs::read_to_string(dir.join("stall.inn")).unwrap()
        ]]);
        let a = handle(&json!({ "op": "start", "files": files, "seed": "w" })).unwrap();
        assert_eq!(a["view"]["shop"]["season"], "summer");
        handle(&json!({ "op": "apply", "command": { "do": "buy", "market": "fair", "item": "sage", "qty": 2 } })).unwrap();
        let p = handle(&json!({ "op": "preview", "method": "preserve", "parts": [["sage", 2]] }))
            .unwrap();
        assert!(p["preview"]["problem"].as_str().unwrap().contains("Honey"));
        let f1 = handle(&json!({ "op": "fingerprint" })).unwrap()["fingerprint"].clone();
        let save = handle(&json!({ "op": "save" })).unwrap();
        handle(&json!({ "op": "start", "files": files, "seed": save["seed"], "commands": save["commands"] })).unwrap();
        assert_eq!(
            handle(&json!({ "op": "fingerprint" })).unwrap()["fingerprint"],
            f1
        );
    }
}
