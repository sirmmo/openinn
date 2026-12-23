# The engine

OpenInn is a Rust crate (`crates/openinn`) with no idea what an inn sells. It reads a ruleset,
runs the game one command at a time and describes the result as plain data, so the same engine
drives the browser game, the tests and the bot that plays whole seasons.

## From Rust

```rust
let rs = openinn::load_dir(Path::new("games/dungeon-inn"))?;   // or load(&[(name, text), ...])
let mut game = openinn::Game::new(rs, "mimic-4242");          // a season; the seed is any string
// or Game::with_mode(rs, seed, Mode::Endless): no last night, the ruleset's endless grid
let events = game.apply(Command::Dig { x: 6, y: 1, room: "taproom".into() })?;
let view = game.snapshot();                                    // everything a client draws
```

`Game::replay_mode(rs, seed, mode, &commands)` rebuilds a game from a save. A command that is not allowed
(digging at night, building without the money) returns `Err` with a sentence and changes nothing.

## Commands

Commands are JSON objects tagged by `do`:

| Command | When | What |
| --- | --- | --- |
| `{"do": "dig", "x": 6, "y": 1, "z": 0, "room": "taproom"}` | building phase | Digs a cell next to the inn (or where stairs lead) as a room kind |
| `{"do": "build", "x": 6, "y": 1, "z": 0, "unit": "bar"}` | building phase | Puts a unit on a dug cell |
| `{"do": "remove", "x": 6, "y": 1, "z": 0}` | building phase | Takes the unit away; half its cost comes back |
| `{"do": "wall", "x": 5, "y": 1, "z": 0, "side": "e", "door": false}` | building phase | Puts a wall (or a door) between two dug cells |
| `{"do": "unwall", "x": 5, "y": 1, "z": 0, "side": "e"}` | building phase | Takes it down; half its cost comes back |
| `{"do": "turn", "x": 6, "y": 1, "z": 0}` | building phase | Turns the unit a quarter round, clockwise (free; only its looks) |
| `{"do": "paint", "x": 6, "y": 1, "z": 0, "finish": "boards"}` | building phase | Lays one of the room's finishes on the cell (`""`: the plain floor back) |
| `{"do": "rename", "name": "The Rusty Lantern"}` | any time | The inn's own name (`""`: the ruleset's) |
| `{"do": "plan", "cells": [...], "walls": [...], "stairs": [...]}` | first command only | Builds a whole building at no cost (an import) |
| `{"do": "idle", "cmd": {"cmd": "buy", "id": "Peddler"}}` | any time | A command for the incremental layer: OpenIdle's `buy`, `act`, `prestige` |
| `{"do": "wait", "ms": 1000}` | any time | Time passing outside the night: the incremental layer runs on; waits in a row are saved as one |
| `{"do": "away", "ms": 3600000}` | any time | Time the player was away: a wait, but the money it brings is capped by the ruleset's `away` (an `away` event says what was earned and kept) |
| `{"do": "next"}` | phase without a length | Ends the phase (opens the doors) |
| `{"do": "tick", "n": 1}` | timed phase | Runs the phase on for `n` ticks |
| `{"do": "eject", "guest": 12}` | open phase | Shows a guest the door, without a review |
| `{"do": "expect", "guest": "ottavio", "at": 40, "with": 0}` | any time | Expects a guest of a kind in the next open phase (or this one): they come in at its tick `at`, whatever their kind's weight and `if` lines (someone who said they would come). `with` (optional) is the number of an earlier expected guest of that phase (0 the first): this one comes for that one and chooses a seat beside theirs. Those not come when the doors close are expected no more |
| `{"do": "treat", "guest": 12, "service": "atsukan"}` | open phase | Treats a guest to a service on the house: the next time they want what it gives they are offered it first (where they can be served it), it costs them nothing, and it pleases them a little more |

The workshop's commands (rulesets with [workshop blocks](RULES.md#the-workshop)):

| Command | When | What |
| --- | --- | --- |
| `{"do": "buy", "market": "venezia", "item": "cannella", "qty": 2}` | any time | Buys from a market's offer (the cheapest that has enough): a new lot |
| `{"do": "supply", "market": "venezia", "item": "pepe", "qty": 20, "price": 3, "false": false}` | any time | Puts goods on a market's offer from outside (another game's trade); they stay until bought |
| `{"do": "gather", "site": "colli", "helper": false}` | building phase | Goes gathering (the doors stay shut for the site's days), or sends a helper |
| `{"do": "prepare", "method": "distillare", "parts": [["rosa", 4], ["vino", 2]], "recipe": "acqua_rosa"}` | any time | Prepares from stock (sound and old lots first), spending work time; `recipe` (optional) insists the parts make it |
| `{"do": "dispense", "guest": 12, "lot": 7, "price": 3}` | open phase | Gives a guest with an ailment a dose from a lot (a remedy, or a simple as it is), at its price or at `price` |
| `{"do": "assay", "lot": 7}` | any time | Tests a lot for false goods (work time) |
| `{"do": "discard", "lot": 7}` | any time | Throws a lot away |
| `{"do": "hire", "staff": "garzone"}`, `{"do": "dismiss", "staff": "garzone", "member": 3}` | any time | Takes on or lets go of staff (a crew member by number) |

A business's commands (see [Rulesets](RULES.md#running-a-business-menus-crew-stock-placement)):

| Command | When | What |
| --- | --- | --- |
| `{"do": "menu", "service": "yakitori", "on": false, "price": 7}` | any time | On or off the menu, and its price |
| `{"do": "move", "x": 2, "y": 1, "z": 0, "tx": 4, "ty": 1, "tz": 0}` | building phase | Moves a unit to another dug cell (the inn's `move` cost) |
| `{"do": "train", "member": 3}` | building phase | Trains a crew member a level |
| `{"do": "shift", "member": 3, "on": false}` | building phase | Puts a crew member on tonight's shift or gives them the night off |

`tick {n}` stops at the end of its phase (it never runs on into a phase that waits for the player).

## Events

`apply` answers with what happened, tagged by `type`:

* `phase` `{phase, day}`: a phase started.
* `arrive` `{guest, kind}`: a guest came in (`expected: true` if an `expect` brought them).
* `serve` `{guest, service, x, y, z, price}`: a guest was served at a unit and paid (the
  price there: the service's, times the incremental layer's and the unit's combos'); `free: true`
  and a price of 0 for a `treat`.
* `leave` `{guest, kind, mood, why}`: a guest left; `why` is a phrase for the log ("time to
  go", "closing time", "no rest to be had", "shown the door").
* `over` `{money, reputation, served}`: the season is over.
* `idle` `{event}`: something happened in the incremental layer (an OpenIdle event: `kind` is
  `unlock`, `milestone`, `upgrade` or `prestige`, with `id` and `label`).
* `restart` `{run}`: the inn was sold; the building starts over.

And the workshop's:

* `season` `{season, year}`: a season of the calendar began.
* `spoiled` `{lot, item}`: a lot went past its keeping. `harvest` `{items}`: garden beds yielded.
* `bought` `{market, item, qty, cost, lot}`, `gathered` `{site, helper, items}`, `assayed`
  `{lot, item, false}`, `staff` `{staff, count, why}` (`hired`, `dismissed`, `unpaid`).
* `prepared` `{lot, name, recipe, doses, quality, toxic, potency}`.
* `ceremony` `{inspection, recipe, ok, faults, fine, reputation}`: a public preparation, passed or
  condemned.
* `dispense` `{guest, lot, name, efficacy, price, harm, died, cured, prescribed}`; the guest then
  leaves (`why`: `cured`, `not helped`, `harmed`, `died`).
* `inspection` `{inspection, why, faults: [{lot, item, fault, fine, at?}], fine, reputation}` (`why`:
  `visit`, `harm`, `death`; `fault`: `false`, `spoiled`, `unlocked`, `warm`, `exit`, or a layer's
  name for a cell above the limit, with `at: [x, y, z]`).

And a business's: `refuse` `{guest, service}` (once per guest), `upkeep` `{amount}` (the
morning's rent), `occasion` `{occasion}`; `staff` events of a crew carry `member` and `name` (`why`
also `trained`). A `leave` event also has `x, y, z`, `spent` and `cause` (the layer that cost the
guest the most mood).

## Snapshot

`snapshot()` is everything a client needs to draw the inn:

* `name` (the player's or the ruleset's), `day`, `phase`, `phase_tick`, `phase_length` (0:
  waits for the player), `build`, `over`;
* `globals`: `[name, value]` pairs (money, reputation, stores, flags);
* `layers`: the layer names; every cell carries their values in this order;
* `cells`: `{x, y, z, room, finish, maps}` for every dug cell (`finish`: the floor laid, or null);
* `walls`: `{x, y, z, side, door}`, each on the `e` or `s` side of its cell;
* `units`: `{x, y, z, unit, model, seated, rot, combos}` (`rot`: quarter turns clockwise;
  `combos`: those that hold for it now);
* `units`' `seated` is the guests being served there, or, at a unit that `hold`s seats, the seats held;
* `guests`: `{id, kind, x, y, z, mood, purse, needs, busy, seat}` (`busy` names the service being
  given, at the unit standing in the guest's cell: a unit takes one cell, one to a cell; `seat`,
  only for a guest holding one at a unit that `hold`s seats, is that unit's `[x, y, z]`);
* `mode` (`season` or `endless`) and `grid`: `[width, height, levels]`;
* `idle`: the incremental layer as OpenIdle's view for the inn's player (resources, generators,
  upgrades, actions, milestones, prestiges), with its `offline_max`; `prices`: each service's
  price now (before combos); `locked`: units, rooms and combos not unlocked yet; `run`: how many times the inn was sold;
* `stats`: `{arrived, served, happy, angry, earned}` for the season.
* `turned` (rulesets with `turned-away`, when not 0): guests turned away at a full house this
  season; their `leave` events carry `turned: true`.
* `shop` (rulesets with workshop blocks only): `year`, `season`, `season_name`, `season_day`,
  `season_days`, `time` (work time left today), `lots` (each `{id, kind, item, name, qty, age,
  keeps, spoiled, from, day, false_known, poison, recipe, technique, quality, virtues, toxic,
  potency, price, approved, parts}`: `false_known` is null until the lot is assayed), `markets`
  (`{id, open, offers: [{ingredient, qty, price, supplied}]}`), `sites` (`{id, open, finds,
  helper}`), `poisons` and `locks` (poison lots, and how many the cupboards lock), `staff`,
  `errands`, `stats` (`prepared, doses, dispensed, cured, harmed, died, fines, inspections, clean,
  ceremonies, gathered, bought, spent, turned_away, by_the_book`) and `value` (the stock at its
  prices). Guests with an ailment also have `ailment`, `asks` (a prescribed recipe), `waiting` and
  `patience`.

A business adds `menu` (`{service, on, price, base}`) to the snapshot, and `crew` (`{id, staff,
name, skill, tired, on, fixed, train}`), `occasions` (today's) and `chill` (`[holds, cold stock]`)
to `shop`; a cold lot has `chilled`.

While a phase is open, a ruleset with crew adds `staff`: the crew on shift and what each is doing,
for the view (`{id, name, staff, skill, tired, task, unit, at, guest, work, since}`). `task` is
`work` (a unit rule took the member's work global at the unit `unit` standing on `at`: they are at
the grill), `serve` (a service took it for `guest`, served at `unit`), `clear` (a guest who was
served left `unit`) or `idle` (`unit` and `at`: the unit they last worked at tonight, if any);
`work` names the global (`Kitchen`, `Floor`) and `since` is the phase tick the task began. A `work`
lasts the rule's rate and a tick, a `serve` and a `clear` three ticks. Each piece of work goes to a
free hand of a kind that works that global: one already at that unit, else the most specialised
(the fewest work globals), the most of it, the lowest number; at most one at a unit; services
before stations, and the station nobody has seen to longest first. Which unit took what comes from
a dry run of GlassBox's unit rules on a copy of the state just before the step (the same rules in
the same order on the same numbers, so it takes what the step takes); none of it feeds back into
the game, and rulesets without crew never run it. It is in the snapshot, so in the fingerprint.

The catalog's `craft` lists the workshop's blocks (calendar, axes, virtues, ingredients with
their `refs`, techniques, recipes with their sources, ailments, markets, sites, staff,
inspections, the workshop, and the units that grow or lock).

The ruleset's own `catalog()` lists the inn, phases, layers, rooms (with their finishes), units (with the
services they offer), needs, services, guests and combos, with their names, texts, costs and
model hints, and the
`look` block's lines, so a client can build its menus and draw the inn without knowing the
ruleset.

## In the browser

`crates/openinn-web` compiles the engine to WebAssembly with three exported functions and no
generated glue. The page sends a JSON request and reads a JSON answer:

```js
const bytes = new TextEncoder().encode(JSON.stringify(request));
const ptr = wasm.inn_alloc(bytes.length);
new Uint8Array(wasm.memory.buffer, ptr, bytes.length).set(bytes);
const out = wasm.inn_call(ptr, bytes.length);      // frees the request
const answer = JSON.parse(new TextDecoder().decode(
    new Uint8Array(wasm.memory.buffer, out, wasm.inn_out_len())));
```

| Request | Answer |
| --- | --- |
| `{"op": "start", "files": [[name, text], ...], "seed": "...", "mode": "season", "commands": [...]}` | `{catalog, view, events}` (`mode` and `commands` are optional: `commands` is a save to replay) |
| `{"op": "apply", "command": {...}}` | `{view, events}`, or `{error}` and nothing changes |
| `{"op": "view"}` | `{view}` |
| `{"op": "save"}` | `{seed, mode, commands}` |
| `{"op": "seating"}` | `{seating}`: who holds which seat at the units that `hold` seats, `[{guest, kind, x, y, z, unit, slot, expected}]` (`slot`: which of the unit's seats, 0 up, the lowest free one when they took it). `apply` with `"seating": true` adds it to its answer. Not in the view, so not in the fingerprint |
| `{"op": "fingerprint"}` | `{fingerprint}`: a hash of the whole game (its view, the dice and what the view hides), to check that two replays agree |
| `{"op": "preview", "method": "...", "parts": [[ingredient, n], ...]}` | `{preview: {name, recipe, quality, virtues, toxic, potency, doses, price, time, problem}}`: what a preparation would make, and why it cannot be made now (`problem`) |
| `{"op": "assess", "guest": 12, "lot": 7}` | `{efficacy, harm}`: how well a lot would answer a guest's ailment, and the harm it would do (for bots and tests; a game need not show it) |
| `{"op": "forecast", "command": {...}}` | `{forecast}`: the shop as it would be with the command applied (or as it is, without one), its layers settled: cells, combos, seats, `visitors`, `capacity`, `served`, `spend`, `income`, `comfort`, `scores`. Nothing changes |
| `{"op": "export"}` | `{dwellings}`: the building in the Dwellings JSON format |
| `{"op": "import", "dwellings": {...}, "mode": "endless"}` | `{plan, warnings}`: start a game with `commands: [plan]` |

`web/js/engine.js` wraps these in a small class (`Engine.load`, `start`, `apply`, `save`). The
game page loads a ruleset from `games/<id>/` (listed in its `files.json`), picked with
`?game=<id>`, and in the console `openinn.send({ do: 'dig', x: 6, y: 1, room: 'hall' })` sends a
command.

## Dwellings

`openinn::dwellings::export(&game)` writes the building in the JSON format of watabou's
[Dwellings](https://watabou.github.io/dwellings/) (read from the app's own exporter):

```text
{ "floors": [ { "level": 0,
                "rooms":   [ { "name": "Kitchen", "cells": [ {"i": 2, "j": 5} ] } ],
                "doors":   [ { "edge": { "cell": {"i": 2, "j": 5}, "dir": "n" }, "type": "REGULAR" } ],
                "windows": [],
                "stairs":  [ { "cell": {"i": 3, "j": 6}, "dir": "n", "up": true } ] } ],
  "exit": { "cell": {"i": 0, "j": 6}, "dir": "n" } }
```

`i` is the row (y), `j` the column (x); an edge is the side `dir` of `cell`. Each connected area
of one room kind, not divided by walls, is a room; doors are `REGULAR`, and where two rooms meet
with no wall between them one edge is written as a `DOORWAY`. Levels are `z` in an inn that
grows up and `-z` in one that goes down. `dwellings::import(&ruleset, mode, &doc)` reads one
back as a `plan` command (see [Rulesets](RULES.md#dwellings) for how). The Dwellings app has no
import of its own, so this goes one way there: from Dwellings into OpenInn, and from OpenInn to
any tool that reads the format.

## Expected guests, treats and seats, for a layer on top

A game can carry another layer on top of the inn, as a story layer does (OpenIzakaya's OpenInn
host: regulars with arcs, overheard talk between neighbours). Three things are for it, and a game
that uses none of them plays and fingerprints exactly as before:

* **Who sits where** (`Game::seating`, the `seating` op): at units that `hold` seats, each guest
  holding one has a seat number at that unit (`slot`), the lowest free when they took it, kept for
  the visit. With the look's `seats-<unit>` anchors (seat `slot` is anchor `slot`) a layer can work
  out who sits beside whom; the view sits guests on those chairs when the page passes the list to
  `view.setSeatSlots(list)`.
* **Expected guests** (`expect`): someone the layer wants tonight comes at a tick; two expected `with`
  each other come for each other: the first chooses a unit with a seat to spare and keeps it for the
  second, who sits there (or, if it is gone, at a unit in a cell beside it) before anywhere else. They pay, eat and review like anyone else.
* **Treats** (`treat`): a dish or a drink on the house, through the inn's own service, stock and
  kitchen: the economy stays the inn's.

They are commands, so they are in the save; guests still expected and treats not yet given are in the
fingerprint.

## Determinism and saves

No hash-ordered iteration, no transcendental functions, and a seeded xorshift for arrivals,
purses and stays. The same ruleset, seed, mode and commands give the same inn on every machine,
so a save is `{seed, mode, commands}`: the game keeps it in `localStorage`, and a link with `?seed=` starts
someone else on the same night of guests.

## Building and testing

```sh
cargo test                                            # rules, determinism, a whole season
cargo run --example season -- games/dungeon-inn 1 2   # a bot plays seasons and reports each night
sh tools/site.sh && python3 -m http.server -d _site   # this site and the game, on port 8000
```

Every push to `main` runs clippy, the tests and a bot season of every ruleset, then publishes
the site.
