# OpenInn

An inn-keeping engine whose rules are GlassBox scripts. By day you dig rooms and furnish them;
by night the doors open and guests come in with needs, a purse and limited patience. They walk
to whatever serves their most pressing need, pay, make noise and mess, and leave a review that
decides who comes next.

The engine knows nothing about ale or dungeons. A **ruleset** (a folder of `*.inn` and `*.gbx`
files) declares the inn, its phases, rooms, furniture, needs, services and guests; the economy
between them is plain [GlassBox](https://crates.io/crates/glassbox), the same rule language as
[Lilienstern](https://github.com/sirmmo/lilienstern) and OpenFactor's packs.

The first ruleset is **The Gilded Mimic** (`games/dungeon-inn`): an inn on the third level of
the dungeon, for adventurers, dwarf miners, wizards and goblin peddlers on their way down.
The second is **The Slow Orbit** (`games/slow-orbit`): a bar and bunkhouse on a refuelling ring
at the edge of a mining belt, where the air goes stale (a CO2 layer that scrubbers clear) and
courier robots need a charging post. The third is **The Wheatsheaf** (`games/village-inn`): a
village inn on the green at a crossroads of the realm, for the taverns of
[OpenDorf](https://sirmmo.github.io/opendorf/), where farmhands, peddlers, merchants, soldiers,
quarrymen, bards, pilgrims, scholars and royal messengers stop; its stables earn well but make a
muck layer the other guests dislike, and its yard has a well, a kitchen garden and, later, a
maypole. Each ruleset also says how it looks (a `look` block: models, colours, words) and can bring
its own help text and stylesheet.

All three play as a seven-night **season** or in **endless** mode, where the inn keeps opening night
after night on a larger grid. Inns have **levels** joined by stairs, and **inner walls and doors**
that guests walk round and that stop noise, heat or stale air from spreading. Buildings import
from and export to the JSON format of watabou's [Dwellings](https://watabou.github.io/dwellings/).

Each inn also has an **incremental layer**, an [OpenIdle](https://github.com/sirmmo/openidle) game
that the inn plays as its one player: The Gilded Mimic's ledger (peddlers, bards, a loot fence,
upgrades such as dwarven stout or feather mattresses, a stair bell, and selling the inn for
legend), The Slow Orbit's contracts and The Wheatsheaf's market stall (stable lads, fiddlers,
field hands, a cook's helper, upgrades such as a malting floor or feather beds, and passing the inn
on for legacy). It shares the inn's purse, is fed by its guests, acts on
prices, arrivals, patience and what can be built, and runs on through the day and while you are
away. Its files sit next to the ruleset's: `idle.toml`, `params.toml`, `*.idle`.

**Play:** [The Gilded Mimic](https://ingmmo.com/openinn/play/) ·
[The Slow Orbit](https://ingmmo.com/openinn/play/?game=slow-orbit) ·
[The Wheatsheaf](https://ingmmo.com/openinn/play/?game=village-inn) ·
**Documentation:** https://ingmmo.com/openinn/

## Export to Foundry

**Export to Foundry…** in the menu (☰) gives a level of the inn as a Foundry VTT scene: a scene
file or a short scene code, for the
[FantasyMaps Map Canvas](https://github.com/openfantasymap/ofm-map-canvas) module (2.2 or later;
Create Scene › *From one of our games*).

**What the scene has:** its rooms, walls, inner walls and doors, lights at the fires and lamps,
and the furniture.

**With theripper93's 3D Canvas:** the floors and furniture come as the ruleset's 3D models, and
the levels at their heights.

**Which models are exported:** only those with an open licence that the ruleset's look states
(`licence-…` lines; see [Rulesets](docs/RULES.md#export-to-foundry)).

**The code:** `web/js/foundry.js`, and `web/js/ofm-scene.js` (the file shared with OpenDelve and
the other games). It is tested in `tests/foundry.test.mjs` on inns the engine built
(`tools/foundry-fixture.mjs`).

## Install it

Each ruleset installs as its own app, with its own name and icon: open its play page and choose
**Install the app** in the menu (☰), or the install button in the address bar (Chrome, Edge,
Android). On an iPhone or iPad, open it in Safari and tap **Share › Add to Home Screen**. The app
opens full screen and plays offline: on the first visit the page stores the engine, the three
rulesets and their models (about 12 MB), so seasons, endless inns and saves all work without a
connection (only the Google fonts fall back to the system's). The page links the ruleset's manifest
(`web/manifest-<id>.webmanifest`, icons in `web/icons/<id>/`) by `?game=`, in `web/js/app.js`; the
service worker is `web/sw.js`, and the Wavedash and itch.io builds leave it out.

## Achievements

The Wheatsheaf has seventeen achievements (two of them secret) and five stats (evenings opened,
guests served, guests sent away happy, silver taken from guests, best reputation), kept by
[openachievements](https://ingmmo.com/openachievements/): saved in the browser
(`openachievements:the-wheatsheaf` in `localStorage`), reported to Wavedash on Wavedash, and, if
the player opts in from the list, pinned as badges on [Badge Collector](https://badgecollector.org)
(client `the-wheatsheaf`). The list opens from the menu (☰ › Achievements) or with <kbd>L</kbd>.
The other two rulesets have none yet.

Achievements belong to a ruleset: its look's `achievements` line names an openachievements
manifest (`games/village-inn/achievements.json`, with its icons in `achievements/`) and the
triggers that say when each happens in terms of the engine's events and snapshot
(`triggers.json`), so another ruleset gets achievements with those two files and no code.
[Rulesets](docs/RULES.md#achievements) describes the triggers; `web/js/achievements.js` reads them,
and the library is vendored in `web/vendor/openachievements/` (its `tools/build-web.sh`, then
`dist/`). To add one: add it to the manifest (a stat and a threshold, or a trigger), check it with
`cargo test` and `openachievements check games/village-inn/achievements.json`, import the list in
the Wavedash Developer Portal (`openachievements wavedash games/village-inn/achievements.json`
writes the import JSON), and give it its badge on Badge Collector (`openachievements
badgecollector games/village-inn/achievements.json --client the-wheatsheaf --name "The
Wheatsheaf" --origin … -o <badgecollector checkout>`, then a pull request there).

## How a ruleset works

* Every dug **cell is a GlassBox place**; neighbouring cells are joined. Layers (maps) such as
  Noise, Heat and Dirt spread between cells and fade, so a rowdy taproom keeps the dormitory
  next door awake.
* Furniture and stations are **GlassBox units** on cells, running ordinary `unitRule`s: the
  keg rack taps barrels, the hearth cooks stew and warms the rooms around it, the larder buys
  provisions, the washtub's scullion scrubs the floors.
* **Phases** set global resources when they start (`set Night 1`), so rules that should run
  only at night simply test `global Night atLeast 1`.
* **Guests** are what GlassBox has no words for: persistent people with needs that grow every
  tick, dislikes (tests on the layers where they stand), a purse, patience and a mood. A guest
  with an urgent need walks (breadth first) to the nearest unit offering a **service** for it
  with a free seat and the stock it takes, pays, and is served for a while. Guests who wait too
  long leave angry; everyone leaves a review that moves the inn's reputation, which brings more
  guests and unlocks pickier ones (`if global Reputation atLeast 25`).

The language is described in [docs/RULES.md](docs/RULES.md), and the engine (commands, events,
snapshots, the WebAssembly messages) in [docs/ENGINE.md](docs/ENGINE.md).

## Determinism and saves

No hash-ordered iteration, no transcendental functions, a seeded xorshift for arrivals, purses
and stays. The same ruleset, seed and commands give the same inn on every machine, so a save is
`{ seed, commands }` and `Game::replay` rebuilds it.

## Development

```sh
cargo test                                            # rules, determinism, a whole season
node --test tests/*.test.mjs                          # the view's varied guests and crew (Node 18+)
cargo run --example season -- games/dungeon-inn 1 2   # a bot plays seasons and reports each night
sh tools/site.sh && python3 -m http.server -d _site   # the docs on port 8000, the game in play/
```

The browser game is the engine compiled to WebAssembly (`crates/openinn-web`, JSON messages, no
generated glue) and a plain-JS page (`web/`, three.js, no build step). It loads a ruleset's files
from `games/<id>/` (`?game=<id>`, default `dungeon-inn`) and saves the game in localStorage as its
seed and commands. In the console, `openinn.send({ do: 'dig', x: 6, y: 1, room: 'hall' })`
sends a command.

| Path | What |
| --- | --- |
| `crates/openinn/src/script.rs` | OpenInn's blocks, compiled next to GlassBox's |
| `crates/openinn/src/sim.rs` | The game: cells and levels, walls, units, guests, phases, commands, snapshots |
| `crates/openinn/src/dwellings.rs` | Export to and import from watabou's Dwellings JSON |
| `crates/openinn/src/craft.rs`, `src/workshop.rs` | The workshop's blocks, and the workshop at work: stock, markets, gathering, preparing, dispensing, staff, inspections |
| `crates/openinn/tests/` | Tests and the bot innkeeper they share with the example; `dwellings/` holds two houses exported from the Dwellings app |
| `games/dungeon-inn/` | The Gilded Mimic: `inn.inn` (declarations, look, the `idle` bridge), `economy.gbx` (GlassBox rules), `idle.toml` + `params.toml` + `ledger.idle` (the ledger, in OpenIdle), `help.html`, `bot.plan` (the test bot's build order) |
| `games/slow-orbit/` | The Slow Orbit, the same way, plus `style.css` |
| `games/village-inn/` | The Wheatsheaf, the same way: `market.idle` is its market stall |
| `crates/openinn-web/` | The engine as WebAssembly: `start`, `apply`, `view`, `save` messages |
| `web/` | The page: `js/engine.js` (wasm), `js/view.js` (three.js), `js/main.js` (interface) |
| `crates/openinn/src/crewwork.rs`, `web/js/crew.js`, `web/js/walk.js`, `tests/crew.test.mjs` | The crew at work: who of the crew on shift is at which station or serving whom (the snapshot's `staff`), how the view places them and walks them round the furniture ([Rulesets](docs/RULES.md#the-crew-in-the-view)) |
| `web/js/cast.js`, `web/models/guests/dress.json`, `tests/cast.test.mjs` | Varied guests: who each guest looks like, from the seed and their id ([Rulesets](docs/RULES.md#varied-guests)); the Mini Characters' dress map; their test (`node --test tests/*.test.mjs`) |
| `site/`, `docs/` | The documentation site: the overview page, and the pages rendered from `docs/*.md` |
| `web/js/app.js`, `web/sw.js` | Installing as an app: one manifest per ruleset (`web/manifest-<id>.webmanifest`, `web/icons/<id>/`), and offline play |
| `tools/site.sh` | Builds `_site/` for GitHub Pages: the documentation at the root, the game in `play/` |
| `web/js/achievements.js`, `web/vendor/openachievements/` | A ruleset's achievements (its `achievements.json` and `triggers.json`), through openachievements |
| `wavedash/village-inn/store/` | The Wheatsheaf's store art: covers and screenshots (not part of any build) |

## The workshop

An inn can also **make things**. The workshop's blocks (`calendar`, `axis`, `virtue`,
`ingredient`, `technique`, `recipe`, `ailment`, `market`, `site`, `staff`, `inspection`,
`workshop`) add seasons and years, a stock of ingredients in lots that age, spoil and may be
false, markets (whose supply another game can feed with the `supply` command), gathering trips by
season, garden beds, techniques that need equipment, recipes matched by their parts and
proportions (each with its source), guests who come in with an ailment and are given a remedy
judged by its qualities against their distemper, toxicity and its consequences, staff, and
inspectors who fine false, spoiled and unlocked goods and oversee public preparations. A ruleset
without them plays exactly as before. They are described in
[Rulesets](docs/RULES.md#the-workshop); `crates/openinn/tests/workshop/` is a small example, and
[Spezieria](https://ingmmo.com/spezieria/) (a Bolognese apothecary of 1570,
[sirmmo/spezieria](https://github.com/sirmmo/spezieria)) the full one.

## Running a business

A ruleset can also **run a business** ([Rulesets](docs/RULES.md#running-a-business-menus-crew-stock-placement)).
It can have a menu whose dishes the player turns on and off and prices; staff as people, with
names, skills, tiredness, shifts and training, whose work is a global the kitchen's rules spend;
ingredients bridged to globals, so GlassBox rules cook from the lots; and cold storage. Rent,
occasions (match nights, concerts) and regulars who come back can be added too. Inspections of the
place look at dirt in the kitchen, a fridge next to the heat, and seats whose way out is blocked.

**Placement matters.** Units can block the way, `move` relocates one, a layer at the entrance
draws passers-by, and `score` blocks value the shop. A **forecast** (`Game::forecast`, the
`forecast` message) settles a copy of the shop with a placement applied and scores it, so a client
can show what a move would do before it is made. A ruleset without these lines plays exactly as
before. `crates/openinn/tests/tycoon/` is a small example, and
[Nagori](https://ingmmo.com/nagori/) (an izakaya in Bologna) is the full one.

Still to come: more rulesets.

## Credits

- 3D models: [KayKit Dungeon Pack](https://kaylousberg.com) by Kay Lousberg;
  [Space Station Kit and Mini Characters](https://kenney.nl) by Kenney; the Ultimate Modular
  Ruins Pack by [Quaternius](https://quaternius.com) (`web/models/ruins/`, converted to glTF);
  for The Wheatsheaf (`web/models/village/`), pieces of Kenney's Fantasy Town, Nature, Graveyard,
  Survival and Prototype kits and KayKit's Medieval Hexagon Pack, made into self-contained GLB
  files; all CC0 (licences in `web/models/*/`).
- [three.js](https://threejs.org) r160, MIT (`web/vendor/three-LICENSE.txt`).
- [openachievements](https://github.com/sirmmo/openachievements), MIT or Apache-2.0
  (`web/vendor/openachievements/LICENSE-MIT.txt`).
- Rules in [GlassBox](https://crates.io/crates/glassbox); the incremental layer runs on
  [OpenIdle](https://github.com/sirmmo/openidle).
- Fonts: Cinzel and Fredoka from Google Fonts (OFL).

## Licence

Code: GPL-3.0-or-later, see `LICENSE`. Models: CC0.

## Publishing on Wavedash

Each ruleset is its own game on [Wavedash](https://wavedash.com)
([docs](https://docs.wavedash.com)), configured in `wavedash/<game>/wavedash.toml`: `dungeon-inn`
(The Gilded Mimic), `slow-orbit` (The Slow Orbit) and `village-inn` (The Wheatsheaf).

1. **Create the game** in the Wavedash Developer Portal, or with the CLI (`curl -fsSL
   https://wavedash.com/cli/install.sh | sh`, `wavedash auth login`, then `wavedash project create
   --title "The Slow Orbit" --team-id <TEAM_ID>`).
2. **Set its id**: `game_id` in its `wavedash.toml`, or, to keep it out of the repository,
   `WAVEDASH_GAME_ID_<GAME>` in the environment and as a repository variable (Settings › Secrets and
   variables › Actions › Variables): `WAVEDASH_GAME_ID_DUNGEON_INN`, `WAVEDASH_GAME_ID_SLOW_ORBIT`.
3. **Upload a build**: `sh tools/wavedash.sh [game]` builds the site with `tools/site.sh`, copies
   the game into `wavedash/<game>/build/` with only that ruleset, which it opens without `?game=`
   (the documentation stays on the website), and, with the CLI on `PATH` and `WAVEDASH_TOKEN` set,
   runs `wavedash build push`. Without the CLI (or with `WAVEDASH_DRY_RUN=1`) it only says what it
   would push. On GitHub: Actions › Wavedash › Run workflow, with the secret `WAVEDASH_TOKEN`.
4. **Publish it**: `wavedash publish <BUILD_ID>` (the id `build push` printed), or in the Developer
   Portal.

The Wheatsheaf also has achievements and stats on Wavedash: import them once in the Developer
Portal (Achievements › Add achievement › Import JSON, from `openachievements wavedash
games/village-inn/achievements.json`) and upload their icons (`openachievements wavedash-icons
games/village-inn/achievements.json -c wavedash/village-inn/wavedash.toml`). Its cover art,
screenshots and the notes on its preview video are in `wavedash/village-inn/store/`.

On Wavedash the game stays behind Wavedash's loading screen until it calls `Wavedash.init()`:
`web/js/main.js` does it through `web/js/wavedash.js` once the inn is drawn (the loading bar also
feeds Wavedash's), or when the ruleset cannot start, to show why. Elsewhere (GitHub Pages, a local
server) there is no `Wavedash` object and the calls do nothing.

## Publishing on itch.io

The same builds go to [itch.io](https://itch.io) with
[butler](https://itch.io/docs/butler/), each to its own page as an HTML5 build: `dungeon-inn` at https://sirmmo.itch.io/the-gilded-mimic, `slow-orbit` at https://sirmmo.itch.io/the-slow-orbit, `village-inn` at https://sirmmo.itch.io/the-wheatsheaf.
`sh tools/itch.sh [game]` builds them as for Wavedash and runs `butler push <build>
sirmmo/<page>:html5`; without butler, or with `ITCH_DRY_RUN=1`, it only says what it would push.
In CI, Actions > Itch > Run workflow does the same, with the repository secret `BUTLER_API_KEY`
(an API key from https://itch.io/user/settings/api-keys). Each page must exist on itch.io before
its first push (Dashboard > Create new project, kind HTML); after the first upload, tick "This
file will be played in the browser" on it once.

