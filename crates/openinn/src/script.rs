//! A ruleset: GlassBox blocks (`unitRule`, `mapRule`...) compiled by the `glassbox` crate, plus
//! OpenInn's own blocks, all in the same `kind name ... end` form:
//!
//! ```text
//! inn dungeon          # the house: grid, entrance, money, how a season ends
//! phase night          # the day's phases, in order: what they allow, what they set
//! layer Noise          # a GlassBox map with decay, diffusion and bounds
//! room taproom         # a kind of room you dig, cell by cell
//! unit bar             # a piece of furniture or a station: where it may stand, what it costs
//! need Thirst          # something guests feel
//! service ale          # what a unit gives a guest for a need, and what it takes
//! guest adventurer     # a kind of guest: purse, needs, likes and dislikes, when they come
//! combo snug           # furniture that works better together: a table by a hearth
//! look dungeon         # how a client draws the inn: models, colours, words (the engine ignores it)
//! idle ledger          # the inn's incremental layer: an OpenIdle game, and how it meets the inn
//! ```
//!
//! An inn that makes things adds the workshop's blocks (`calendar`, `axis`, `virtue`, `ingredient`,
//! `technique`, `recipe`, `ailment`, `market`, `site`, `staff`, `inspection`, `workshop`): see
//! [`crate::craft`].
//!
//! The incremental layer is an [OpenIdle](https://github.com/sirmmo/openidle) game in the same
//! folder (`idle.toml`, which is OpenIdle's `game.toml`, `params.toml` and `*.idle` scripts); the
//! `idle` block says how it and the inn meet (see [`IdleBridge`]).
//!
//! Every name is declared before it is used, and every error names its file and line.

use glassbox::{compile, number, split_blocks, tokenize, Block, Cmp, Error, Line, Rules, Scope};

/// OpenInn's block kinds, compiled here; everything else goes to GlassBox.
pub const HOST_KINDS: [&str; 25] = [
    "inn",
    "phase",
    "layer",
    "room",
    "unit",
    "need",
    "service",
    "guest",
    "combo",
    "look",
    "idle",
    "calendar",
    "axis",
    "virtue",
    "ingredient",
    "technique",
    "recipe",
    "ailment",
    "market",
    "site",
    "staff",
    "inspection",
    "workshop",
    "occasion",
    "score",
];

/// What, in the inn, feeds a resource of the incremental layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FeedEvent {
    /// A guest came in.
    Arrived,
    /// A guest was served (the amount is per service).
    Served,
    /// Money a service brought in (the amount multiplies the price).
    Earned,
    /// A guest left happy, or angry.
    Happy,
    Angry,
    /// A night ended.
    Night,
    /// A guest was served this service.
    Service(usize),
    /// A guest was served at a unit where this combo holds.
    Combo(usize),
}

/// Something the incremental layer locks until an expression holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lockable {
    Unit(usize),
    Room(usize),
    Combo(usize),
}

/// How the inn and its incremental layer (an OpenIdle game, played by one player) meet:
///
/// ```text
/// idle ledger
///     player inn                  # the OpenIdle player that is the inn (default: inn)
///     tick 0.25                   # seconds of the idle game per tick of the night
///     share Gold                  # one resource for both: the inn's global and the idle game's
///     feed Served served          # the idle resource Served gets 1 for every guest served
///     feed Takings earned 1       # ... the price of every service
///     feed Renown happy           # ... 1 for every guest who leaves happy (`angry`, `arrived`, `night`)
///     feed Lore service read      # ... 1 for every guest served this service
///     feed Renown combo snug 0.5  # ... 0.5 for every guest served where this combo holds
///     boost snug 1 + Bellows      # the combo's effects, times this
///     price ale 1 + 0.5 * Stout   # the ale's price, times this (an OpenIdle expression)
///     price * 1 + 0.1 * Legend    # every price, times this
///     arrive 1 + Bell             # the chance of a guest, times this
///     patience 1 + 0.5 * Benches  # how long guests wait, times this
///     unlock bed Featherbeds      # the unit (or room) can be built only while this holds
///     unlock snug Bellows         # the combo works only while this holds
///     set Fame Renown             # the inn's global Fame is this, after every step
///     restart sell                # taking this prestige sells the inn: the building starts over
///     away 1000 + 4000 * Coffer   # the most money time away can bring (no line: no cap)
/// end
/// ```
#[derive(Clone, Debug, Default)]
pub struct IdleBridge {
    pub id: String,
    pub player: String,
    pub tick: f64,
    /// (inn global, idle resource)
    pub share: Vec<(usize, String)>,
    /// (idle resource, what feeds it, how much)
    pub feeds: Vec<(String, FeedEvent, f64)>,
    /// (service, or every service, expression)
    pub prices: Vec<(Option<usize>, String)>,
    pub arrive: Vec<String>,
    pub patience: Vec<String>,
    pub unlocks: Vec<(Lockable, String)>,
    /// (combo, expression): how strongly a combo works.
    pub boosts: Vec<(usize, String)>,
    /// (inn global, expression)
    pub sets: Vec<(usize, String)>,
    /// Prestiges that start the building over.
    pub restart: Vec<String>,
    /// The most of the inn's money that time away (`away`) can bring: an expression.
    pub away: Option<String>,
}

/// An incremental layer's OpenIdle game.
#[derive(Clone)]
pub struct IdleGame(pub std::sync::Arc<openidle::Game>);

impl std::fmt::Debug for IdleGame {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "IdleGame({})", self.0.name)
    }
}

#[derive(Clone, Debug, Default)]
pub struct InnDef {
    pub id: String,
    pub name: String,
    pub width: usize,
    pub height: usize,
    pub entrance: (usize, usize),
    /// The room kind the entrance cell starts as.
    pub entrance_room: usize,
    /// Global resource that guests pay in and building costs.
    pub money: usize,
    /// Global resource raised by happy guests and lowered by angry ones.
    pub reputation: usize,
    /// Reputation change for a guest leaving with mood 1 (and minus this for mood 0).
    pub review: f64,
    /// Global resources at the start.
    pub start: Vec<(usize, f64)>,
    /// The season ends after this many nights (phases marked `night`).
    pub nights: u32,
    /// At most this many guests at once.
    pub max_guests: usize,
    /// Levels you can dig in a season (joined by stairs), and whether they go down (a dungeon)
    /// or up (a tower, a station's decks).
    pub levels: usize,
    pub down: bool,
    /// The endless mode's grid: width, height, levels and most guests at once.
    pub endless: (usize, usize, usize, usize),
    /// Costs of an inner wall and of a door on the edge between two dug cells.
    pub wall_cost: f64,
    pub door_cost: f64,
    /// How guests feel about prices the player set (the `menu` command): mood changes by
    /// `pricing × (written − set) / written` per service; 0 for rulesets without menus.
    pub pricing: f64,
    /// Where this layer is high, prices are forgiven: the pricing effect is divided by
    /// `1 + per × layer` at the unit (appeal lets you charge more).
    pub pricing_ease: Option<(usize, f64)>,
    /// Paid every morning from the second day: a fixed sum, and so much per dug cell (rent).
    pub upkeep: (f64, f64),
    /// Moving a unit to another cell costs this (the `move` command).
    pub move_cost: f64,
    /// How a guest chooses a seat at the units that `hold` seats (`seating <walk> <mood>`): a seat's
    /// score drops by `walk` per step away and rises by `mood` times the mood a tick its cell
    /// gives the guest (their likes less their dislikes there).
    pub seating: (f64, f64),
    /// What a guest turned away costs the reputation (`turned-away <reputation>`): one who leaves
    /// without ever being served because every seat that would give them what they came for is
    /// taken. Without the line they leave with a review like anyone else.
    pub turned_away: Option<f64>,
    /// The part of a unit's cost that comes back when it is removed (sold).
    pub refund: f64,
}

#[derive(Clone, Debug, Default)]
pub struct PhaseDef {
    pub id: String,
    pub name: String,
    /// Ticks; 0 means the phase waits for the player (`next`).
    pub length: u32,
    /// Digging and building are allowed.
    pub build: bool,
    /// Guests are simulated (arrive, move, are served).
    pub open: bool,
    /// Counts towards the season's `nights`.
    pub night: bool,
    /// Global resources set when the phase starts.
    pub set: Vec<(usize, f64)>,
    /// Chance per tick that a guest arrives, plus `per` times a global resource.
    pub arrive: f64,
    pub arrive_per: Option<(usize, f64)>,
    /// The chance of a guest also rises by `k` times a layer's value at the entrance (the street
    /// front: a lantern at the door draws passers-by): (layer, k).
    pub draw: Vec<(usize, f64)>,
}

#[derive(Clone, Debug)]
pub struct RoomDef {
    pub id: String,
    pub name: String,
    pub cost: f64,
    pub colour: String,
    pub floor: String,
    /// Watabou Dwellings room names that import as this room (`living-room`; `*` for any).
    pub dwellings: Vec<String>,
    pub text: String,
    /// Floors the player can lay instead of the plain one (a cosmetic choice).
    pub finishes: Vec<FinishDef>,
    /// Out of doors (a terrace, a yard, a portico): no walls of its own; joined to rooms indoors
    /// only through doors (`outdoor`).
    pub outdoor: bool,
    /// Out of doors but under a roof: an arcade, a porch (`outdoor covered`).
    pub covered: bool,
}

/// A floor a room can be finished with: `finish carpet floor_wood_large_dark 3 Dark boards`.
#[derive(Clone, Debug)]
pub struct FinishDef {
    pub id: String,
    pub name: String,
    pub model: String,
    /// Per cell.
    pub cost: f64,
}

/// Furniture that works better together. A unit of one of the `at` kinds has the combo while
/// every `near` holds (enough units of those kinds within the radius, on its level), it stands in
/// one of the `in` room kinds (if any are given) and every test holds at its cell.
///
/// ```text
/// combo snug
///     name Snug corner
///     text A table by the hearth: stew sells for a fifth more, and guests warm to the place.
///     at table                  # the units that get it
///     near hearth 2             # a hearth within 2 cells (`near candles,banner 1 2`: two of either)
///     in taproom                # standing in a taproom
///     if map Noise less 6       # tests at the unit's cell, now
///     price 1.2                 # its services cost this much more
///     relief 1.25               # take this much more of the need away
///     time 0.75                 # take this part of the time
///     mood 0.05                 # guests it serves are this much happier (on top of 0.1)
///     map Comfort out 0.3 radius 1   # every tick it holds
/// end
/// ```
#[derive(Clone, Debug)]
pub struct ComboDef {
    pub id: String,
    pub name: String,
    pub text: String,
    pub units: Vec<usize>,
    /// (unit kinds, radius, how many)
    pub near: Vec<(Vec<usize>, u32, u32)>,
    pub rooms: Vec<usize>,
    pub tests: Vec<Test>,
    pub price: f64,
    pub relief: f64,
    pub time: f64,
    pub mood: f64,
    pub emits: Vec<(usize, f64, u32)>,
}

#[derive(Clone, Debug)]
pub struct UnitKind {
    pub id: String,
    /// Index in GlassBox's `rules.units`.
    pub def: usize,
    pub name: String,
    pub cost: f64,
    /// Room kinds it may stand in (empty: any).
    pub rooms: Vec<usize>,
    pub seats: u32,
    /// Local stock the unit starts with.
    pub start: Vec<(usize, f64)>,
    pub model: String,
    /// Stairs: join their cell to the same cell one level further (down or up).
    pub stairs: bool,
    pub text: String,
    /// A garden bed: (ingredient, amount every morning, seasons; empty: all year).
    pub grows: Vec<(usize, f64, Vec<usize>)>,
    /// Poison lots it keeps locked.
    pub locks: u32,
    /// It can be built only while these hold.
    pub when: Vec<Test>,
    /// Guests cannot walk through its cell (a kitchen station, a shelf): they go round.
    pub blocks: bool,
    /// Cold storage: so much of cold ingredients (`cold` in an ingredient) it keeps chilled.
    pub chills: f64,
    /// Seats held for the visit (`hold`): a guest served here keeps one of its seats for the rest
    /// of the visit, and is served there for every need it gives.
    pub hold: bool,
}

#[derive(Clone, Debug)]
pub struct NeedDef {
    pub id: String,
    pub name: String,
    /// A guest goes looking once a need reaches this.
    pub urgent: f64,
    pub max: f64,
}

/// What a service takes: a resource held by the inn (`global`) or by the unit (`local`).
#[derive(Clone, Debug)]
pub struct Take {
    pub resource: usize,
    pub amount: f64,
}

#[derive(Clone, Debug)]
pub struct ServiceDef {
    pub id: String,
    pub name: String,
    pub units: Vec<usize>,
    pub need: usize,
    /// How much of the need it takes away.
    pub relief: f64,
    pub takes: Vec<Take>,
    pub price: f64,
    /// Ticks it lasts; the guest stays at the unit meanwhile.
    pub time: u32,
    /// Map emissions at the unit's cell when it starts: (map, amount, radius).
    pub emits: Vec<(usize, f64, u32)>,
    /// On the player's menu (the `menu` command): the global that is 1 while it is, and whether
    /// it starts on.
    pub menu: Option<(usize, bool)>,
    /// Offered only while these hold (at the unit's cell): a seasonal special.
    pub when: Vec<Test>,
    /// Not given to a guest for whom one of these holds (`unless need Tipsy atLeast 45`).
    pub unless: Vec<Test>,
    /// Other needs it changes: (need, amount added; negative takes away).
    pub also: Vec<(usize, f64)>,
}

/// A test on a map at the guest's cell or on a global resource.
#[derive(Clone, Debug)]
pub enum Test {
    Map(usize, Cmp, f64),
    Global(usize, Cmp, f64),
    /// The calendar's season is one of these (`if season winter spring`).
    Season(Vec<usize>),
    /// A guest's need (`need Tipsy atLeast 45`): holds only where a guest is asked about.
    Need(usize, Cmp, f64),
}

#[derive(Clone, Debug)]
pub struct GuestDef {
    pub id: String,
    pub name: String,
    pub weight: f64,
    pub purse: (f64, f64),
    pub stay: (u32, u32),
    pub patience: u32,
    /// (need, growth per tick, starting value)
    pub needs: Vec<(usize, f64, f64)>,
    /// Each tick at a cell where one of these holds, mood drops by `amount` (`like` lines are
    /// here too, with the amount negative: mood rises).
    pub dislikes: Vec<(Test, f64)>,
    /// All must hold for this guest to arrive.
    pub when: Vec<Test>,
    /// Map emissions at the guest's cell every tick.
    pub emits: Vec<(usize, f64, u32)>,
    pub model: String,
    /// What they may come in with: (ailment, weight). A guest with ailments waits to be given a
    /// remedy (`dispense`) instead of walking to services.
    pub ailments: Vec<(usize, f64)>,
    /// Chance they bring a physician's prescription for a recipe written for their ailment.
    pub prescription: f64,
    /// Harm per dose they bear unhurt.
    pub tolerance: f64,
    /// Comes at most once in a game.
    pub once: bool,
    /// Per need line: it applies only if this holds when the guest comes in.
    pub needs_if: Vec<Option<Test>>,
    /// The weight rises by `k` times a global: (global, k).
    pub weight_per: Option<(usize, f64)>,
    /// Services they prefer when a unit offers several for a need, and how much happier one makes them.
    pub fond: Vec<usize>,
    pub fond_mood: f64,
    /// Coming back: leaving with a mood of at least `min` adds `gain` to the global; leaving with
    /// at most `max` takes `loss` from it: (global, min, gain, max, loss).
    pub regular: Option<(usize, f64, f64, f64, f64)>,
    /// Per emission: it happens only while this holds (`map Noise out 1 if need Tipsy atLeast 45`).
    pub emits_if: Vec<Option<Test>>,
    /// A need eased every tick where a test holds: (need, amount, test).
    pub eases: Vec<(usize, f64, Test)>,
    /// Seats they like (`sits counter_seat,window_seat 2`): points a seat at these units scores
    /// when they choose one (negative: they avoid them).
    pub sits: Vec<(Vec<usize>, f64)>,
}

/// How a ruleset scores the shop (`score value`): a sum of terms, worked out in a forecast.
#[derive(Clone, Debug)]
pub struct ScoreDef {
    pub id: String,
    pub name: String,
    pub terms: Vec<ScoreTerm>,
}

#[derive(Clone, Debug)]
pub enum ScoreTerm {
    /// Per seat of every unit.
    Seats(f64),
    /// A layer's mean over the dug cells.
    LayerMean(usize, f64),
    /// A layer's value at the entrance.
    Entrance(usize, f64),
    /// Per unit where a combo holds.
    Combo(usize, f64),
    /// Per unit of these kinds.
    Units(Vec<usize>, f64),
    /// A global.
    Global(usize, f64),
    /// Expected guests a night, and expected takings a night.
    Visitors(f64),
    Income(f64),
}

/// A compiled ruleset.
#[derive(Clone, Debug, Default)]
pub struct Ruleset {
    pub rules: Rules,
    pub inn: InnDef,
    pub phases: Vec<PhaseDef>,
    pub rooms: Vec<RoomDef>,
    pub units: Vec<UnitKind>,
    pub needs: Vec<NeedDef>,
    pub services: Vec<ServiceDef>,
    pub guests: Vec<GuestDef>,
    pub combos: Vec<ComboDef>,
    /// Colours for the layers, by layer name (`colour` in a layer block): hints for clients.
    pub layer_colours: Vec<(String, String)>,
    /// The `look` block's lines, `(key, rest of the line)`: hints for clients, unread here.
    pub look: Vec<(String, String)>,
    /// The incremental layer, if the ruleset has one.
    pub idle: Option<IdleBridge>,
    pub idle_game: Option<IdleGame>,
    pub warnings: Vec<String>,
    /// The workshop: ingredients, techniques, recipes, ailments, markets... (see [`crate::craft`]).
    pub craft: crate::craft::Craft,
    /// Recipes' `for` lines until the ailments are read: (recipe, file, [(ailment, line)]).
    pub(crate) craft_pending: Vec<crate::craft::PendingCures>,
    /// Globals kept equal to a layer's mean, highest value or sum: (layer, global, how).
    pub layer_totals: Vec<(usize, usize, Total)>,
    pub scores: Vec<ScoreDef>,
}

/// How a layer is summed into a global (`total ShopAppeal mean` in a layer).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Total {
    Mean,
    Max,
    Sum,
}

impl Ruleset {
    pub fn room(&self, id: &str) -> Option<usize> {
        self.rooms.iter().position(|r| r.id == id)
    }
    pub fn unit(&self, id: &str) -> Option<usize> {
        self.units.iter().position(|u| u.id == id)
    }
    pub fn need(&self, id: &str) -> Option<usize> {
        self.needs.iter().position(|n| n.id == id)
    }
    pub fn guest(&self, id: &str) -> Option<usize> {
        self.guests.iter().position(|g| g.id == id)
    }
    pub fn combo(&self, id: &str) -> Option<usize> {
        self.combos.iter().position(|c| c.id == id)
    }
    pub fn service(&self, id: &str) -> Option<usize> {
        self.services.iter().position(|s| s.id == id)
    }
}

/// Whether a file belongs to the inn (`*.inn`, `*.gbx`) or to its incremental layer
/// (`idle.toml`, `params.toml`, `*.idle`).
pub fn is_inn_file(name: &str) -> bool {
    name.ends_with(".inn") || name.ends_with(".gbx")
}

pub fn is_idle_file(name: &str) -> bool {
    name == "idle.toml" || name == "params.toml" || name.ends_with(".idle")
}

/// Compiles a ruleset from `(file name, text)` pairs, in order. OpenInn's declarations are read
/// first, from every file, so GlassBox rules can name units declared in any file. The incremental
/// layer's files go to OpenIdle.
pub fn load(all: &[(String, String)]) -> Result<Ruleset, Error> {
    let files: Vec<(String, String)> = all
        .iter()
        .filter(|(n, _)| is_inn_file(n))
        .cloned()
        .collect();
    let files = &files[..];
    let mut kinds: Vec<&str> = glassbox::KINDS.to_vec();
    kinds.extend_from_slice(&HOST_KINDS);
    let mut blocks: Vec<(String, Block)> = Vec::new();
    for (name, text) in files {
        let source: Vec<&str> = text.lines().collect();
        for mut b in split_blocks(name, tokenize(text), &kinds)? {
            if HOST_KINDS.contains(&b.kind.as_str()) {
                keep_free_text(&mut b, &source);
                blocks.push((name.clone(), b));
            }
        }
    }
    let mut rs = Ruleset::default();
    // Declarations that others refer to, kind by kind.
    for kind in [
        "calendar",
        "axis",
        "virtue",
        "ingredient",
        "layer",
        "room",
        "need",
        "unit",
    ] {
        for (f, b) in blocks.iter().filter(|(_, b)| b.kind == kind) {
            match kind {
                "calendar" => crate::craft::calendar(&mut rs, f, b)?,
                "axis" => crate::craft::axis(&mut rs, f, b)?,
                "virtue" => crate::craft::virtue(&mut rs, f, b)?,
                "ingredient" => crate::craft::ingredient(&mut rs, f, b)?,
                "layer" => layer(&mut rs, f, b)?,
                "room" => room(&mut rs, f, b)?,
                "need" => need(&mut rs, f, b)?,
                _ => unit(&mut rs, f, b)?,
            }
        }
    }
    // GlassBox rules (they may name the units now).
    for (name, text) in files {
        let (w, _) = compile(&mut rs.rules, name, text, &HOST_KINDS)?;
        rs.warnings.extend(w);
    }
    for kind in [
        "inn",
        "phase",
        "service",
        "technique",
        "inspection",
        "recipe",
        "ailment",
        "guest",
        "combo",
        "score",
        "market",
        "site",
        "staff",
        "occasion",
        "workshop",
        "look",
        "idle",
    ] {
        if kind == "guest" {
            crate::craft::resolve_cures(&mut rs)?;
        }
        for (f, b) in blocks.iter().filter(|(_, b)| b.kind == kind) {
            match kind {
                "inn" => inn(&mut rs, f, b)?,
                "phase" => phase(&mut rs, f, b)?,
                "service" => service(&mut rs, f, b)?,
                "technique" => crate::craft::technique(&mut rs, f, b)?,
                "inspection" => crate::craft::inspection(&mut rs, f, b)?,
                "recipe" => crate::craft::recipe(&mut rs, f, b)?,
                "ailment" => crate::craft::ailment(&mut rs, f, b)?,
                "combo" => combo(&mut rs, f, b)?,
                "score" => crate::craft::score(&mut rs, f, b)?,
                "occasion" => crate::craft::occasion(&mut rs, f, b)?,
                "market" => crate::craft::market(&mut rs, f, b)?,
                "site" => crate::craft::site(&mut rs, f, b)?,
                "staff" => crate::craft::staff(&mut rs, f, b)?,
                "workshop" => crate::craft::workshop(&mut rs, f, b)?,
                "look" => look(&mut rs, f, b)?,
                "idle" => idle(&mut rs, f, b)?,
                _ => guest(&mut rs, f, b)?,
            }
        }
    }
    check(&rs)?;
    crate::craft::check(&rs)?;
    idle_game(&mut rs, all)?;
    Ok(rs)
}

/// Loads every `*.gbx` and `*.inn` file of a folder, in name order.
pub fn load_dir(dir: &std::path::Path) -> Result<Ruleset, Error> {
    let mut names: Vec<_> = std::fs::read_dir(dir)
        .map_err(|e| Error::new(&dir.display().to_string(), 0, e.to_string()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| is_inn_file(n) || is_idle_file(n))
        })
        .collect();
    names.sort();
    let mut files = Vec::new();
    for p in names {
        let text = std::fs::read_to_string(&p)
            .map_err(|e| Error::new(&p.display().to_string(), 0, e.to_string()))?;
        files.push((p.file_name().unwrap().to_string_lossy().into_owned(), text));
    }
    load(&files)
}

// ---------- helpers ----------

/// Whether a line of an OpenInn block holds free text after its key (or after its first few
/// words): words for people, addresses, credits. Such a line keeps `//`, which GlassBox's
/// tokeniser takes for a comment, so `https://...` survives; `#` still starts a comment. Lines
/// that hold ids, numbers or expressions keep GlassBox's rule.
fn is_free_text(kind: &str, key: &str) -> bool {
    kind == "look"
        || matches!(
            (kind, key),
            (_, "name" | "text")
                | ("unit" | "guest", "model")
                | ("room", "finish")
                | ("calendar", "season")
                | ("ingredient", "kind")
                | ("technique", "form")
                | ("recipe", "source")
                | ("ingredient" | "recipe", "ref")
        )
}

/// Reads a block's free-text lines again from their source line, cutting only at `#`.
fn keep_free_text(b: &mut Block, source: &[&str]) {
    for l in &mut b.lines {
        if !is_free_text(&b.kind, &l.words[0]) {
            continue;
        }
        let Some(raw) = source.get(l.no - 1) else {
            continue;
        };
        let raw = raw.split('#').next().unwrap_or("");
        let words: Vec<String> = raw.split_whitespace().map(str::to_string).collect();
        if words.first() == l.words.first() {
            l.words = words;
        }
    }
}

fn err(f: &str, l: &Line, m: impl Into<String>) -> Error {
    Error::new(f, l.no, m)
}

/// The words after the key, joined: free text such as names.
fn text(l: &Line) -> String {
    l.words[1..].join(" ")
}

/// `text` lines: several are joined.
fn add_text(to: &mut String, l: &Line) {
    if !to.is_empty() {
        to.push(' ');
    }
    to.push_str(&text(l));
}

fn unit_ref(rs: &Ruleset, f: &str, l: &Line, id: &str) -> Result<usize, Error> {
    rs.unit(id)
        .ok_or_else(|| err(f, l, format!("there is no unit {id:?}")))
}

fn word<'a>(f: &str, l: &'a Line, i: usize) -> Result<&'a str, Error> {
    l.words
        .get(i)
        .map(String::as_str)
        .ok_or_else(|| err(f, l, format!("{} is incomplete", l.words.join(" "))))
}

fn global(rs: &mut Rules, f: &str, l: &Line, id: &str) -> Result<usize, Error> {
    rs.declare_resource(id, Scope::Global)
        .map_err(|m| err(f, l, m))
}

/// `map X <cmp> v`, `global X <cmp> v` or `season s...`, from word `i`.
pub(crate) fn parse_test(rs: &mut Ruleset, f: &str, l: &Line, i: usize) -> Result<Test, Error> {
    test(rs, f, l, i)
}

fn test(rs: &mut Ruleset, f: &str, l: &Line, i: usize) -> Result<Test, Error> {
    let what = word(f, l, i)?;
    if what == "season" {
        word(f, l, i + 1)?;
        return Ok(Test::Season(crate::craft::seasons(rs, f, l, i + 1)?));
    }
    let id = word(f, l, i + 1)?;
    let op = word(f, l, i + 2)?;
    if what == "need" {
        let n = rs
            .need(id)
            .ok_or_else(|| err(f, l, format!("there is no need {id:?}")))?;
        let cmp = Cmp::parse(op).ok_or_else(|| err(f, l, format!("unknown comparison {op:?}")))?;
        return Ok(Test::Need(n, cmp, number(f, l, i + 3)?));
    }
    let cmp = Cmp::parse(op).ok_or_else(|| {
        err(
            f,
            l,
            format!("expected atLeast, atMost, greater, less or is, found {op:?}"),
        )
    })?;
    let v = number(f, l, i + 3)?;
    match what {
        "map" => {
            let m = rs
                .rules
                .map(id)
                .ok_or_else(|| err(f, l, format!("there is no layer {id:?}")))?;
            Ok(Test::Map(m, cmp, v))
        }
        "global" => Ok(Test::Global(global(&mut rs.rules, f, l, id)?, cmp, v)),
        _ => Err(err(
            f,
            l,
            format!("expected map, global, season or need, found {what:?}"),
        )),
    }
}

/// An emission and the test it may have.
type EmissionIf = ((usize, f64, u32), Option<Test>);

/// `map X out amount [radius r] [if <test>]` (the test, for guests only).
fn emission_if(rs: &mut Ruleset, f: &str, l: &Line) -> Result<EmissionIf, Error> {
    let e = emission(rs, f, l)?;
    let t = match l.words.iter().position(|w| w == "if") {
        Some(i) => Some(test(rs, f, l, i + 1)?),
        None => None,
    };
    Ok((e, t))
}

/// `map X out amount [radius r]`.
fn emission(rs: &Ruleset, f: &str, l: &Line) -> Result<(usize, f64, u32), Error> {
    let id = word(f, l, 1)?;
    if word(f, l, 2)? != "out" {
        return Err(err(f, l, "only `map <layer> out <amount>` is allowed here"));
    }
    let m = rs
        .rules
        .map(id)
        .ok_or_else(|| err(f, l, format!("there is no layer {id:?}")))?;
    let radius = match l.words.iter().position(|w| w == "radius") {
        Some(i) => number(f, l, i + 1)?.max(0.0) as u32,
        None => 0,
    };
    Ok((m, number(f, l, 3)?, radius))
}

fn unknown(f: &str, b: &Block, l: &Line) -> Error {
    err(
        f,
        l,
        format!(
            "{} {}: unknown line {:?}",
            b.kind,
            b.name,
            l.words.join(" ")
        ),
    )
}

fn dup(f: &str, b: &Block) -> Error {
    Error::new(f, b.no, format!("{} {} is declared twice", b.kind, b.name))
}

// ---------- blocks ----------

fn layer(rs: &mut Ruleset, f: &str, b: &Block) -> Result<(), Error> {
    if rs.rules.map(&b.name).is_some() {
        return Err(dup(f, b));
    }
    let m = rs.rules.declare_map(&b.name);
    for l in &b.lines {
        // total ShopAppeal mean: a global kept equal to the layer's mean (or max, or sum)
        if l.words[0] == "total" {
            let g = global(&mut rs.rules, f, l, word(f, l, 1)?)?;
            let how = match l.words.get(2).map(String::as_str) {
                None | Some("mean") => Total::Mean,
                Some("max") => Total::Max,
                Some("sum") => Total::Sum,
                Some(w) => return Err(err(f, l, format!("total is mean, max or sum, not {w:?}"))),
            };
            rs.layer_totals.push((m, g, how));
            continue;
        }
        if matches!(l.words[0].as_str(), "colour" | "color") {
            let c = format!("#{}", word(f, l, 1)?.trim_start_matches('#'));
            rs.layer_colours.push((b.name.clone(), c));
            continue;
        }
        let v = number(f, l, 1)?;
        let def = &mut rs.rules.maps[m];
        match l.words[0].as_str() {
            "decay" => def.decay = v.clamp(0.0, 1.0),
            "diffuse" => def.diffuse = v.clamp(0.0, 1.0),
            "min" => def.min = v,
            "max" => def.max = v,
            _ => return Err(unknown(f, b, l)),
        }
    }
    Ok(())
}

fn room(rs: &mut Ruleset, f: &str, b: &Block) -> Result<(), Error> {
    if rs.room(&b.name).is_some() {
        return Err(dup(f, b));
    }
    let mut r = RoomDef {
        id: b.name.clone(),
        name: b.name.clone(),
        cost: 0.0,
        colour: "#888888".into(),
        floor: String::new(),
        dwellings: Vec::new(),
        text: String::new(),
        finishes: Vec::new(),
        outdoor: false,
        covered: false,
    };
    for l in &b.lines {
        match l.words[0].as_str() {
            "name" => r.name = text(l),
            "cost" => r.cost = number(f, l, 1)?,
            // Hex without `#` (which starts a comment): `colour b5734a`.
            "colour" | "color" => r.colour = format!("#{}", word(f, l, 1)?.trim_start_matches('#')),
            "floor" => r.floor = word(f, l, 1)?.to_string(),
            "dwellings" => r
                .dwellings
                .extend(l.words[1..].iter().map(|w| dwellings_name(w))),
            "text" => add_text(&mut r.text, l),
            // outdoor [covered]
            "outdoor" => {
                r.outdoor = true;
                match l.words.get(1).map(String::as_str) {
                    None => {}
                    Some("covered") => r.covered = true,
                    Some(w) => {
                        return Err(err(
                            f,
                            l,
                            format!("outdoor takes `covered` or nothing, not {w:?}"),
                        ))
                    }
                }
            }
            // finish carpet floor_wood_large_dark 3 Dark boards
            "finish" => {
                let id = word(f, l, 1)?.to_string();
                if r.finishes.iter().any(|x| x.id == id) {
                    return Err(err(f, l, format!("finish {id} is given twice")));
                }
                let name = l.words[4.min(l.words.len())..].join(" ");
                r.finishes.push(FinishDef {
                    name: if name.is_empty() { id.clone() } else { name },
                    id,
                    model: word(f, l, 2)?.to_string(),
                    cost: number(f, l, 3)?,
                });
            }
            _ => return Err(unknown(f, b, l)),
        }
    }
    rs.rooms.push(r);
    Ok(())
}

/// A Dwellings room name as rulesets write it: lower case, `-` for spaces.
pub fn dwellings_name(name: &str) -> String {
    name.trim().to_lowercase().replace([' ', '_'], "-")
}

fn need(rs: &mut Ruleset, f: &str, b: &Block) -> Result<(), Error> {
    if rs.need(&b.name).is_some() {
        return Err(dup(f, b));
    }
    let mut n = NeedDef {
        id: b.name.clone(),
        name: b.name.clone(),
        urgent: 50.0,
        max: 100.0,
    };
    for l in &b.lines {
        match l.words[0].as_str() {
            "name" => n.name = text(l),
            "urgent" => n.urgent = number(f, l, 1)?,
            "max" => n.max = number(f, l, 1)?,
            _ => return Err(unknown(f, b, l)),
        }
    }
    rs.needs.push(n);
    Ok(())
}

fn unit(rs: &mut Ruleset, f: &str, b: &Block) -> Result<(), Error> {
    if rs.unit(&b.name).is_some() {
        return Err(dup(f, b));
    }
    let mut name = b.name.clone();
    let (mut cost, mut seats, mut rooms, mut start, mut model) =
        (0.0, 1, Vec::new(), Vec::new(), String::new());
    let mut starts: Vec<(String, f64, &Line)> = Vec::new();
    let mut stairs = false;
    let mut about = String::new();
    let (mut grows, mut locks, mut when) = (Vec::new(), 0, Vec::new());
    let (mut blocks, mut chills, mut hold) = (false, 0.0, false);
    for l in &b.lines {
        match l.words[0].as_str() {
            "stairs" => stairs = true,
            // grows salvia 2 [season ...]
            "grows" => {
                let id = word(f, l, 1)?;
                let x = rs
                    .craft
                    .ingredient(id)
                    .ok_or_else(|| err(f, l, format!("there is no ingredient {id:?}")))?;
                let n = number(f, l, 2)?.max(0.0);
                let seasons = match l.words.get(3).map(String::as_str) {
                    None => Vec::new(),
                    Some("season") => crate::craft::seasons(rs, f, l, 4)?,
                    Some(_) => crate::craft::seasons(rs, f, l, 3)?,
                };
                grows.push((x, n, seasons));
            }
            "locks" => locks = number(f, l, 1)?.max(0.0) as u32,
            "blocks" => blocks = true,
            "hold" => hold = true,
            "chills" => chills = number(f, l, 1)?.max(0.0),
            "if" => {
                let t = test(rs, f, l, 1)?;
                when.push(t);
            }
            "text" => add_text(&mut about, l),
            "name" => name = text(l),
            "cost" => cost = number(f, l, 1)?,
            "seats" => seats = number(f, l, 1)?.max(0.0) as u32,
            "in" => {
                for id in &l.words[1..] {
                    rooms.push(
                        rs.room(id)
                            .ok_or_else(|| err(f, l, format!("there is no room {id:?}")))?,
                    );
                }
            }
            "start" => starts.push((word(f, l, 1)?.to_string(), number(f, l, 2)?, l)),
            "model" => model = text(l),
            _ => return Err(unknown(f, b, l)),
        }
    }
    let def = rs.rules.declare_unit(&b.name, &name);
    for (id, v, l) in starts {
        start.push((
            rs.rules
                .declare_resource(&id, Scope::Local)
                .map_err(|m| err(f, l, m))?,
            v,
        ));
    }
    rs.units.push(UnitKind {
        id: b.name.clone(),
        def,
        name,
        cost,
        rooms,
        seats,
        start,
        model,
        stairs,
        text: about,
        grows,
        locks,
        when,
        blocks,
        chills,
        hold,
    });
    Ok(())
}

fn inn(rs: &mut Ruleset, f: &str, b: &Block) -> Result<(), Error> {
    if !rs.inn.id.is_empty() {
        return Err(Error::new(
            f,
            b.no,
            format!("there is already an inn: {}", rs.inn.id),
        ));
    }
    let mut d = InnDef {
        id: b.name.clone(),
        name: b.name.clone(),
        review: 2.0,
        nights: 7,
        max_guests: 12,
        levels: 1,
        wall_cost: 4.0,
        door_cost: 8.0,
        refund: 0.5,
        seating: (0.05, 100.0),
        ..Default::default()
    };
    let mut endless = None;
    let (mut money, mut rep, mut entrance_room) = (None, None, None);
    for l in &b.lines {
        match l.words[0].as_str() {
            "name" => d.name = text(l),
            "grid" => {
                d.width = number(f, l, 1)? as usize;
                d.height = number(f, l, 2)? as usize;
            }
            "entrance" => {
                d.entrance = (number(f, l, 1)? as usize, number(f, l, 2)? as usize);
                let id = word(f, l, 3)?;
                entrance_room = Some(
                    rs.room(id)
                        .ok_or_else(|| err(f, l, format!("there is no room {id:?}")))?,
                );
            }
            "money" => money = Some(global(&mut rs.rules, f, l, word(f, l, 1)?)?),
            "reputation" => {
                rep = Some(global(&mut rs.rules, f, l, word(f, l, 1)?)?);
                if l.words.len() > 2 {
                    d.review = number(f, l, 2)?;
                }
            }
            "start" => {
                let r = global(&mut rs.rules, f, l, word(f, l, 1)?)?;
                d.start.push((r, number(f, l, 2)?));
            }
            "nights" => d.nights = number(f, l, 1)?.max(1.0) as u32,
            "guests" => d.max_guests = number(f, l, 1)?.max(1.0) as usize,
            "levels" => {
                d.levels = number(f, l, 1)?.max(1.0) as usize;
                d.down = match l.words.get(2).map(String::as_str) {
                    None | Some("up") => false,
                    Some("down") => true,
                    Some(w) => {
                        return Err(err(f, l, format!("levels go `up` or `down`, not {w:?}")))
                    }
                };
            }
            "endless" => {
                endless = Some((
                    number(f, l, 1)?.max(1.0) as usize,
                    number(f, l, 2)?.max(1.0) as usize,
                    number(f, l, 3)?.max(1.0) as usize,
                    number(f, l, 4)?.max(1.0) as usize,
                ))
            }
            "wall" => d.wall_cost = number(f, l, 1)?,
            "door" => d.door_cost = number(f, l, 1)?,
            // pricing 0.3 [ease Appeal 0.1]
            "pricing" => {
                d.pricing = number(f, l, 1)?.max(0.0);
                if l.words.get(2).map(String::as_str) == Some("ease") {
                    let id = word(f, l, 3)?;
                    let m = rs
                        .rules
                        .map(id)
                        .ok_or_else(|| err(f, l, format!("there is no layer {id:?}")))?;
                    d.pricing_ease = Some((m, number(f, l, 4)?.max(0.0)));
                }
            }
            // upkeep 40 [per-cell 2]
            "upkeep" => {
                d.upkeep.0 = number(f, l, 1)?.max(0.0);
                if l.words.len() > 2 {
                    d.upkeep.1 = number(f, l, 2)?.max(0.0);
                }
            }
            "move" => d.move_cost = number(f, l, 1)?.max(0.0),
            // seating 0.05 100: points lost per step, points per unit of mood a tick
            "seating" => d.seating = (number(f, l, 1)?.max(0.0), number(f, l, 2)?.max(0.0)),
            // turned-away 0.02: reputation lost per guest turned away at a full house
            "turned-away" => d.turned_away = Some(number(f, l, 1)?.max(0.0)),
            "refund" => d.refund = number(f, l, 1)?.clamp(0.0, 1.0),
            _ => return Err(unknown(f, b, l)),
        }
    }
    let at = |m: &str| Error::new(f, b.no, format!("inn {}: {m}", b.name));
    d.money = money.ok_or_else(|| at("needs `money <global resource>`"))?;
    d.reputation = rep.ok_or_else(|| at("needs `reputation <global resource>`"))?;
    d.entrance_room = entrance_room.ok_or_else(|| at("needs `entrance <x> <y> <room>`"))?;
    if d.width == 0 || d.height == 0 {
        return Err(at("needs `grid <width> <height>`"));
    }
    if d.entrance.0 >= d.width || d.entrance.1 >= d.height {
        return Err(at("the entrance is outside the grid"));
    }
    d.endless = endless.unwrap_or((d.width, d.height, d.levels.max(3), d.max_guests));
    if d.entrance.0 >= d.endless.0 || d.entrance.1 >= d.endless.1 {
        return Err(at("the entrance is outside the endless grid"));
    }
    rs.inn = d;
    Ok(())
}

fn phase(rs: &mut Ruleset, f: &str, b: &Block) -> Result<(), Error> {
    if rs.phases.iter().any(|p| p.id == b.name) {
        return Err(dup(f, b));
    }
    let mut p = PhaseDef {
        id: b.name.clone(),
        name: b.name.clone(),
        ..Default::default()
    };
    for l in &b.lines {
        match l.words[0].as_str() {
            "name" => p.name = text(l),
            "length" => p.length = number(f, l, 1)?.max(0.0) as u32,
            "build" => p.build = true,
            "open" => p.open = true,
            "night" => p.night = true,
            "set" => {
                let r = global(&mut rs.rules, f, l, word(f, l, 1)?)?;
                p.set.push((r, number(f, l, 2)?));
            }
            // arrive 0.05 [per Reputation 0.001]
            "arrive" => {
                p.arrive = number(f, l, 1)?;
                if l.words.get(2).map(String::as_str) == Some("per") {
                    let r = global(&mut rs.rules, f, l, word(f, l, 3)?)?;
                    p.arrive_per = Some((r, number(f, l, 4)?));
                }
            }
            // draw Curb 0.01: more guests as the layer rises at the entrance
            "draw" => {
                let id = word(f, l, 1)?;
                let m = rs
                    .rules
                    .map(id)
                    .ok_or_else(|| err(f, l, format!("there is no layer {id:?}")))?;
                p.draw.push((m, number(f, l, 2)?));
            }
            _ => return Err(unknown(f, b, l)),
        }
    }
    rs.phases.push(p);
    Ok(())
}

fn service(rs: &mut Ruleset, f: &str, b: &Block) -> Result<(), Error> {
    let mut s = ServiceDef {
        id: b.name.clone(),
        name: b.name.clone(),
        units: Vec::new(),
        need: usize::MAX,
        relief: 0.0,
        takes: Vec::new(),
        price: 0.0,
        time: 1,
        emits: Vec::new(),
        menu: None,
        when: Vec::new(),
        unless: Vec::new(),
        also: Vec::new(),
    };
    for l in &b.lines {
        match l.words[0].as_str() {
            "name" => s.name = text(l),
            // menu OnYakitori [off]
            "menu" => {
                let g = global(&mut rs.rules, f, l, word(f, l, 1)?)?;
                s.menu = Some((g, l.words.get(2).map(String::as_str) != Some("off")));
            }
            "if" => {
                let t = test(rs, f, l, 1)?;
                s.when.push(t);
            }
            "unless" => {
                let t = test(rs, f, l, 1)?;
                s.unless.push(t);
            }
            // also Tipsy 20 / also Cold -30
            "also" => {
                let id = word(f, l, 1)?;
                let n = rs
                    .need(id)
                    .ok_or_else(|| err(f, l, format!("there is no need {id:?}")))?;
                s.also.push((n, number(f, l, 2)?));
            }
            "at" => {
                for id in &l.words[1..] {
                    s.units.push(
                        rs.unit(id)
                            .ok_or_else(|| err(f, l, format!("there is no unit {id:?}")))?,
                    );
                }
            }
            "need" => {
                let id = word(f, l, 1)?;
                s.need = rs
                    .need(id)
                    .ok_or_else(|| err(f, l, format!("there is no need {id:?}")))?;
                s.relief = number(f, l, 2)?;
            }
            "global" | "local" => {
                let scope = if l.words[0] == "global" {
                    Scope::Global
                } else {
                    Scope::Local
                };
                let id = word(f, l, 1)?;
                if word(f, l, 2)? != "in" {
                    return Err(err(
                        f,
                        l,
                        "a service only takes: `global <resource> in <amount>`",
                    ));
                }
                let resource = rs
                    .rules
                    .declare_resource(id, scope)
                    .map_err(|m| err(f, l, m))?;
                s.takes.push(Take {
                    resource,
                    amount: number(f, l, 3)?,
                });
            }
            "price" => s.price = number(f, l, 1)?,
            "time" => s.time = number(f, l, 1)?.max(1.0) as u32,
            "map" => s.emits.push(emission(rs, f, l)?),
            _ => return Err(unknown(f, b, l)),
        }
    }
    if s.units.is_empty() || s.need == usize::MAX {
        return Err(Error::new(
            f,
            b.no,
            format!(
                "service {} needs `at <unit>` and `need <need> <amount>`",
                b.name
            ),
        ));
    }
    rs.services.push(s);
    Ok(())
}

fn guest(rs: &mut Ruleset, f: &str, b: &Block) -> Result<(), Error> {
    if rs.guest(&b.name).is_some() {
        return Err(dup(f, b));
    }
    let mut g = GuestDef {
        id: b.name.clone(),
        name: b.name.clone(),
        weight: 1.0,
        purse: (10.0, 10.0),
        stay: (60, 60),
        patience: 30,
        needs: Vec::new(),
        dislikes: Vec::new(),
        when: Vec::new(),
        emits: Vec::new(),
        model: String::new(),
        ailments: Vec::new(),
        prescription: 0.0,
        tolerance: 1.0,
        once: false,
        needs_if: Vec::new(),
        weight_per: None,
        fond: Vec::new(),
        fond_mood: 0.0,
        regular: None,
        emits_if: Vec::new(),
        eases: Vec::new(),
        sits: Vec::new(),
    };
    for l in &b.lines {
        match l.words[0].as_str() {
            "name" => g.name = text(l),
            // ailment catarro 3 (with its weight: `ailment catarro` alone would start a block)
            "ailment" => {
                let id = word(f, l, 1)?;
                let a = rs
                    .craft
                    .ailment(id)
                    .ok_or_else(|| err(f, l, format!("there is no ailment {id:?}")))?;
                g.ailments.push((a, number(f, l, 2)?.max(0.0)));
            }
            "prescription" => g.prescription = number(f, l, 1)?.clamp(0.0, 1.0),
            "tolerance" => g.tolerance = number(f, l, 1)?.max(0.0),
            "once" => g.once = true,
            // weight 1 [per Regulars 0.5]
            "weight" => {
                g.weight = number(f, l, 1)?.max(0.0);
                if l.words.get(2).map(String::as_str) == Some("per") {
                    let r = global(&mut rs.rules, f, l, word(f, l, 3)?)?;
                    g.weight_per = Some((r, number(f, l, 4)?));
                }
            }
            // fond yakitori,karaage 0.05
            "fond" => {
                for id in word(f, l, 1)?.split(',').filter(|s| !s.is_empty()) {
                    g.fond.push(
                        rs.service(id)
                            .ok_or_else(|| err(f, l, format!("there is no service {id:?}")))?,
                    );
                }
                if l.words.len() > 2 {
                    g.fond_mood = number(f, l, 2)?;
                }
            }
            // sits table2,table4 1.5
            "sits" => {
                let mut units = Vec::new();
                for id in word(f, l, 1)?.split(',').filter(|s| !s.is_empty()) {
                    units.push(
                        rs.unit(id)
                            .ok_or_else(|| err(f, l, format!("there is no unit {id:?}")))?,
                    );
                }
                g.sits.push((units, number(f, l, 2)?));
            }
            // regular Regulars 0.75 1 [0.35 1]
            "regular" => {
                let r = global(&mut rs.rules, f, l, word(f, l, 1)?)?;
                let (min, gain) = (number(f, l, 2)?, number(f, l, 3)?);
                let (max, loss) = if l.words.len() > 5 {
                    (number(f, l, 4)?, number(f, l, 5)?)
                } else {
                    (-1.0, 0.0)
                };
                g.regular = Some((r, min, gain, max, loss));
            }
            // ease Cold 0.4 map Heat atLeast 2
            "ease" => {
                let id = word(f, l, 1)?;
                let n = rs
                    .need(id)
                    .ok_or_else(|| err(f, l, format!("there is no need {id:?}")))?;
                let amount = number(f, l, 2)?;
                let t = test(rs, f, l, 3)?;
                g.eases.push((n, amount, t));
            }
            "purse" => g.purse = (number(f, l, 1)?, number(f, l, 2)?),
            "stay" => g.stay = (number(f, l, 1)? as u32, number(f, l, 2)? as u32),
            "patience" => g.patience = number(f, l, 1)?.max(1.0) as u32,
            "need" => {
                let id = word(f, l, 1)?;
                let n = rs
                    .need(id)
                    .ok_or_else(|| err(f, l, format!("there is no need {id:?}")))?;
                // need Cold 0.3 40 [if season inverno]
                let at_if = l.words.iter().position(|w| w == "if");
                let words = at_if.unwrap_or(l.words.len());
                let start = if words > 3 { number(f, l, 3)? } else { 0.0 };
                g.needs.push((n, number(f, l, 2)?, start));
                let t = match at_if {
                    Some(i) => Some(test(rs, f, l, i + 1)?),
                    None => None,
                };
                g.needs_if.push(t);
            }
            // dislike map Noise greater 6 0.02
            "dislike" => {
                let t = test(rs, f, l, 1)?;
                g.dislikes.push((t, number(f, l, 5)?));
            }
            // like map Comfort greater 2 0.004
            "like" => {
                let t = test(rs, f, l, 1)?;
                g.dislikes.push((t, -number(f, l, 5)?));
            }
            "if" => {
                let t = test(rs, f, l, 1)?;
                g.when.push(t);
            }
            "map" => {
                let (e, t) = emission_if(rs, f, l)?;
                g.emits.push(e);
                g.emits_if.push(t);
            }
            "model" => g.model = text(l),
            _ => return Err(unknown(f, b, l)),
        }
    }
    if g.purse.1 < g.purse.0 || g.stay.1 < g.stay.0 {
        return Err(Error::new(
            f,
            b.no,
            format!("guest {}: purse and stay are `low high`", b.name),
        ));
    }
    rs.guests.push(g);
    Ok(())
}

fn combo(rs: &mut Ruleset, f: &str, b: &Block) -> Result<(), Error> {
    if rs.combo(&b.name).is_some() {
        return Err(dup(f, b));
    }
    let mut c = ComboDef {
        id: b.name.clone(),
        name: b.name.clone(),
        text: String::new(),
        units: Vec::new(),
        near: Vec::new(),
        rooms: Vec::new(),
        tests: Vec::new(),
        price: 1.0,
        relief: 1.0,
        time: 1.0,
        mood: 0.0,
        emits: Vec::new(),
    };
    for l in &b.lines {
        match l.words[0].as_str() {
            "name" => c.name = text(l),
            "text" => add_text(&mut c.text, l),
            "at" => {
                for id in &l.words[1..] {
                    c.units.push(unit_ref(rs, f, l, id)?);
                }
            }
            // near hearth 2 / near candles,banner 1 2
            "near" => {
                let mut kinds = Vec::new();
                for id in word(f, l, 1)?.split(',').filter(|s| !s.is_empty()) {
                    kinds.push(unit_ref(rs, f, l, id)?);
                }
                let radius = if l.words.len() > 2 {
                    number(f, l, 2)?.max(0.0) as u32
                } else {
                    1
                };
                let count = if l.words.len() > 3 {
                    number(f, l, 3)?.max(1.0) as u32
                } else {
                    1
                };
                c.near.push((kinds, radius, count));
            }
            // `in`, as in a unit (a `room` line would start a room block).
            "in" => {
                for id in &l.words[1..] {
                    c.rooms.push(
                        rs.room(id)
                            .ok_or_else(|| err(f, l, format!("there is no room {id:?}")))?,
                    );
                }
            }
            "if" => {
                let t = test(rs, f, l, 1)?;
                c.tests.push(t);
            }
            "price" => c.price = number(f, l, 1)?.max(0.0),
            "relief" => c.relief = number(f, l, 1)?.max(0.0),
            "time" => c.time = number(f, l, 1)?.max(0.05),
            "mood" => c.mood = number(f, l, 1)?,
            "map" => c.emits.push(emission(rs, f, l)?),
            _ => return Err(unknown(f, b, l)),
        }
    }
    if c.units.is_empty() {
        return Err(Error::new(
            f,
            b.no,
            format!("combo {} needs `at <unit>`", b.name),
        ));
    }
    rs.combos.push(c);
    Ok(())
}

/// `look`: free `key values...` lines for the client; only duplicates are refused.
fn look(rs: &mut Ruleset, f: &str, b: &Block) -> Result<(), Error> {
    if !rs.look.is_empty() {
        return Err(Error::new(f, b.no, "there is more than one look block"));
    }
    for l in &b.lines {
        let key = l.words[0].clone();
        if rs.look.iter().any(|(k, _)| *k == key) {
            return Err(err(f, l, format!("look {}: {key} is given twice", b.name)));
        }
        rs.look.push((key, text(l)));
    }
    Ok(())
}

/// `idle`: how the inn meets its incremental layer. Names in the idle game are checked once it
/// is read (see [`idle_game`]).
fn idle(rs: &mut Ruleset, f: &str, b: &Block) -> Result<(), Error> {
    if rs.idle.is_some() {
        return Err(Error::new(f, b.no, "there is more than one idle block"));
    }
    let mut d = IdleBridge {
        id: b.name.clone(),
        player: "inn".into(),
        tick: 0.25,
        ..Default::default()
    };
    let rest = |l: &Line, from: usize| l.words[from.min(l.words.len())..].join(" ");
    for l in &b.lines {
        match l.words[0].as_str() {
            "player" => d.player = word(f, l, 1)?.to_string(),
            "tick" => d.tick = number(f, l, 1)?.max(0.0),
            "share" => {
                let g = global(&mut rs.rules, f, l, word(f, l, 1)?)?;
                let res = l.words.get(2).unwrap_or(&l.words[1]).clone();
                d.share.push((g, res));
            }
            "feed" => {
                let res = word(f, l, 1)?.to_string();
                let ev = match word(f, l, 2)? {
                    "arrived" => FeedEvent::Arrived,
                    "served" => FeedEvent::Served,
                    "earned" => FeedEvent::Earned,
                    "happy" => FeedEvent::Happy,
                    "angry" => FeedEvent::Angry,
                    "night" => FeedEvent::Night,
                    "service" => {
                        let id = word(f, l, 3)?;
                        FeedEvent::Service(
                            rs.service(id)
                                .ok_or_else(|| err(f, l, format!("there is no service {id:?}")))?,
                        )
                    }
                    "combo" => {
                        let id = word(f, l, 3)?;
                        FeedEvent::Combo(
                            rs.combo(id)
                                .ok_or_else(|| err(f, l, format!("there is no combo {id:?}")))?,
                        )
                    }
                    w => {
                        return Err(err(
                            f,
                            l,
                            format!(
                            "feed from arrived, served, earned, happy, angry, night, service or combo, not {w:?}"
                        ),
                        ))
                    }
                };
                let at = if matches!(ev, FeedEvent::Service(_) | FeedEvent::Combo(_)) {
                    4
                } else {
                    3
                };
                let amount = if l.words.len() > at {
                    number(f, l, at)?
                } else {
                    1.0
                };
                d.feeds.push((res, ev, amount));
            }
            "price" => {
                let target = word(f, l, 1)?;
                let s = if target == "*" {
                    None
                } else {
                    Some(
                        rs.services
                            .iter()
                            .position(|s| s.id == target)
                            .ok_or_else(|| err(f, l, format!("there is no service {target:?}")))?,
                    )
                };
                d.prices.push((s, rest(l, 2)));
            }
            "arrive" => d.arrive.push(rest(l, 1)),
            "patience" => d.patience.push(rest(l, 1)),
            "unlock" => {
                let id = word(f, l, 1)?;
                let what = rs
                    .unit(id)
                    .map(Lockable::Unit)
                    .or_else(|| rs.room(id).map(Lockable::Room))
                    .or_else(|| rs.combo(id).map(Lockable::Combo))
                    .ok_or_else(|| err(f, l, format!("there is no unit, room or combo {id:?}")))?;
                d.unlocks.push((what, rest(l, 2)));
            }
            "set" => {
                let g = global(&mut rs.rules, f, l, word(f, l, 1)?)?;
                d.sets.push((g, rest(l, 2)));
            }
            "restart" => d.restart.extend(l.words[1..].iter().cloned()),
            "away" => d.away = Some(rest(l, 1)),
            "boost" => {
                let id = word(f, l, 1)?;
                let c = rs
                    .combo(id)
                    .ok_or_else(|| err(f, l, format!("there is no combo {id:?}")))?;
                d.boosts.push((c, rest(l, 2)));
            }
            _ => return Err(unknown(f, b, l)),
        }
    }
    rs.idle = Some(d);
    Ok(())
}

/// Reads the incremental layer's OpenIdle game and checks that the `idle` block's names and
/// expressions make sense in it.
fn idle_game(rs: &mut Ruleset, all: &[(String, String)]) -> Result<(), Error> {
    let Some(bridge) = &rs.idle else {
        return Ok(());
    };
    let mut files = std::collections::BTreeMap::new();
    for (name, text) in all.iter().filter(|(n, _)| is_idle_file(n)) {
        let key = if name == "idle.toml" {
            "game.toml"
        } else {
            name.as_str()
        };
        files.insert(key.to_string(), text.clone());
    }
    if !files.contains_key("game.toml") {
        return Err(Error::new(
            "idle.toml",
            0,
            format!(
                "idle {}: the ruleset has no idle.toml for its incremental layer",
                bridge.id
            ),
        ));
    }
    let game = openidle::Game::from_files(&files, &[]).map_err(|e| {
        let file = if e.file == "game.toml" {
            "idle.toml"
        } else {
            e.file.as_str()
        };
        Error::new(file, e.line, e.msg)
    })?;
    let game = std::sync::Arc::new(game);
    let at = |m: String| Error::new("idle", 0, format!("idle {}: {m}", bridge.id));
    let is_res = |id: &str| matches!(game.thing(id), Some(openidle::expr::Thing::Res(_)));
    for (_, res) in &bridge.share {
        if !is_res(res) {
            return Err(at(format!("share: the idle game has no resource {res:?}")));
        }
    }
    for (res, _, _) in &bridge.feeds {
        if !is_res(res) {
            return Err(at(format!("feed: the idle game has no resource {res:?}")));
        }
    }
    for p in &bridge.restart {
        if !matches!(game.thing(p), Some(openidle::expr::Thing::Pres(_))) {
            return Err(at(format!("restart: the idle game has no prestige {p:?}")));
        }
    }
    let mut probe = openidle::World::new(game.clone(), 1);
    probe.join(&bridge.player, &bridge.player);
    let exprs = bridge
        .prices
        .iter()
        .map(|(_, e)| ("price", e))
        .chain(bridge.arrive.iter().map(|e| ("arrive", e)))
        .chain(bridge.patience.iter().map(|e| ("patience", e)))
        .chain(bridge.unlocks.iter().map(|(_, e)| ("unlock", e)))
        .chain(bridge.boosts.iter().map(|(_, e)| ("boost", e)))
        .chain(bridge.sets.iter().map(|(_, e)| ("set", e)))
        .chain(bridge.away.iter().map(|e| ("away", e)));
    for (key, e) in exprs {
        probe
            .eval(Some(&bridge.player), e)
            .map_err(|m| at(format!("{key} {e}: {m}")))?;
    }
    rs.idle_game = Some(IdleGame(game));
    Ok(())
}

fn check(rs: &Ruleset) -> Result<(), Error> {
    let whole = |m: &str| Error::new("ruleset", 0, m);
    if rs.inn.id.is_empty() {
        return Err(whole("there is no inn block"));
    }
    if rs.phases.is_empty() {
        return Err(whole("there are no phases"));
    }
    if !rs.phases.iter().any(|p| p.night) {
        return Err(whole(
            "no phase is marked `night`: the season would never end",
        ));
    }
    if rs.guests.is_empty() {
        return Err(whole("there are no guests"));
    }
    Ok(())
}

impl Ruleset {
    /// What an interface needs to know about the ruleset: names, costs, colours, models.
    pub fn catalog(&self) -> serde_json::Value {
        use serde_json::json;
        let res = |r: usize| self.rules.resources[r].id.clone();
        let mut v = json!({
            "inn": {
                "id": self.inn.id, "name": self.inn.name,
                "width": self.inn.width, "height": self.inn.height,
                "entrance": [self.inn.entrance.0, self.inn.entrance.1],
                "money": res(self.inn.money), "reputation": res(self.inn.reputation),
                "nights": self.inn.nights, "guests": self.inn.max_guests,
                "levels": self.inn.levels, "down": self.inn.down,
                "endless": [self.inn.endless.0, self.inn.endless.1, self.inn.endless.2, self.inn.endless.3],
                "wall": self.inn.wall_cost, "door": self.inn.door_cost,
                "pricing": self.inn.pricing, "upkeep": [self.inn.upkeep.0, self.inn.upkeep.1],
                "move": self.inn.move_cost, "refund": self.inn.refund,
            },
            "phases": self.phases.iter().map(|p| json!({
                "id": p.id, "name": p.name, "length": p.length, "build": p.build, "open": p.open, "night": p.night,
            })).collect::<Vec<_>>(),
            "layers": self.rules.maps.iter().map(|m| json!({
                "id": m.id, "max": if m.max.is_finite() { m.max } else { 0.0 },
                "colour": self.layer_colours.iter().find(|(id, _)| *id == m.id).map(|(_, c)| c.clone()),
            })).collect::<Vec<_>>(),
            "idle": self.idle.as_ref().zip(self.idle_game.as_ref()).map(|(b, g)| json!({
                "id": b.id, "name": g.0.name, "player": b.player,
                "tick": g.0.tick, "offline_max": g.0.offline_max, "restart": b.restart,
            })),
            "look": self.look.iter().map(|(k, v)| (k.clone(), serde_json::Value::from(v.clone()))).collect::<serde_json::Map<_, _>>(),
            "rooms": self.rooms.iter().map(|r| json!({
                "id": r.id, "name": r.name, "cost": r.cost, "colour": r.colour, "floor": r.floor,
                "dwellings": r.dwellings, "text": r.text, "outdoor": r.outdoor, "covered": r.covered,
                "finishes": r.finishes.iter().map(|x| json!({ "id": x.id, "name": x.name, "model": x.model, "cost": x.cost })).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
            "units": self.units.iter().map(|u| json!({
                "id": u.id, "name": u.name, "cost": u.cost, "seats": u.seats, "model": u.model,
                "stairs": u.stairs, "text": u.text, "blocks": u.blocks, "chills": u.chills, "hold": u.hold,
                "rooms": u.rooms.iter().map(|&r| self.rooms[r].id.clone()).collect::<Vec<_>>(),
                "services": self.services.iter().filter(|s| s.units.contains(&self.unit(&u.id).unwrap()))
                    .map(|s| s.id.clone()).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
            "needs": self.needs.iter().map(|n| json!({ "id": n.id, "name": n.name, "urgent": n.urgent, "max": n.max })).collect::<Vec<_>>(),
            "services": self.services.iter().map(|s| json!({
                "id": s.id, "name": s.name, "need": self.needs[s.need].id, "price": s.price, "time": s.time,
                "relief": s.relief,
                "units": s.units.iter().map(|&u| self.units[u].id.clone()).collect::<Vec<_>>(),
                "menu": s.menu.map(|(g, on)| json!({ "global": res(g), "on": on })),
                "takes": s.takes.iter().map(|t| json!({ "resource": res(t.resource), "amount": t.amount })).collect::<Vec<_>>(),
                "also": s.also.iter().map(|&(n, v)| json!([self.needs[n].id, v])).collect::<Vec<_>>(),
                "seasonal": !s.when.is_empty(), "limited": !s.unless.is_empty(),
            })).collect::<Vec<_>>(),
            "guests": self.guests.iter().map(|g| json!({
                "id": g.id, "name": g.name, "model": g.model,
                "fond": g.fond.iter().map(|&s| self.services[s].id.clone()).collect::<Vec<_>>(),
                "purse": [g.purse.0, g.purse.1],
                "needs": g.needs.iter().map(|&(n, _, _)| self.needs[n].id.clone()).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
            "scores": self.scores.iter().map(|x| json!({ "id": x.id, "name": x.name })).collect::<Vec<_>>(),
            "combos": self.combos.iter().map(|c| json!({
                "id": c.id, "name": c.name, "text": c.text,
                "at": c.units.iter().map(|&u| self.units[u].id.clone()).collect::<Vec<_>>(),
                "near": c.near.iter().map(|(k, r, n)| json!({
                    "units": k.iter().map(|&u| self.units[u].id.clone()).collect::<Vec<_>>(), "radius": r, "count": n,
                })).collect::<Vec<_>>(),
                "rooms": c.rooms.iter().map(|&r| self.rooms[r].id.clone()).collect::<Vec<_>>(),
                "price": c.price, "relief": c.relief, "time": c.time, "mood": c.mood,
            })).collect::<Vec<_>>(),
        });
        if self.craft.active() {
            v["craft"] = crate::craft::catalog(self);
        }
        if let Some(cost) = self.inn.turned_away {
            v["inn"]["turned_away"] = json!(cost);
        }
        v
    }
}
