//! The workshop's blocks: what an inn that makes things (an apothecary's shop, a kitchen, an
//! alchemist's den) declares on top of rooms, units and guests.
//!
//! ```text
//! calendar bologna     # seasons and years: the day the engine counts becomes a date
//! axis heat            # a quality ingredients have, from one pole to the other (cold ... hot)
//! virtue purge         # a named property ingredients carry and ailments want
//! ingredient rosa      # something kept in stock: qualities, virtues, toxicity, shelf life, price
//! technique distil     # a way of preparing: the equipment it needs, the time it takes, its effects
//! recipe teriaca       # a named formula: parts of ingredients and a technique, with its source
//! ailment catarro      # what a guest comes in with: a distemper on the axes, the virtues it wants
//! market venezia       # where ingredients are bought: stock, prices, false goods
//! site colli           # where ingredients are gathered, by season
//! staff garzone        # helpers to hire: work time, wages, errands
//! inspection collegio  # visits that fine false, spoiled and unlocked goods
//! workshop bottega     # the work-time resource and the rules of dispensing
//! ```
//!
//! A ruleset without these blocks plays exactly as before: nothing here runs.

use glassbox::{number, Block, Error, Line, Scope};

use crate::script::{Ruleset, Test};

#[derive(Clone, Debug, Default)]
pub struct CalendarDef {
    pub id: String,
    /// The year of day 1.
    pub year: i32,
    /// Days in each season.
    pub days: u32,
    /// (id, name)
    pub seasons: Vec<(String, String)>,
}

#[derive(Clone, Debug)]
pub struct AxisDef {
    pub id: String,
    pub name: String,
    /// Names of the negative and the positive pole (`poles Cold Hot`).
    pub poles: (String, String),
    /// Degrees each way (a value runs from -range to range).
    pub range: f64,
}

#[derive(Clone, Debug)]
pub struct VirtueDef {
    pub id: String,
    pub name: String,
}

/// A reference for a card: a label and an address without its scheme (`www.wikidata.org/wiki/Q42`),
/// since `//` and `#` start comments in a ruleset; clients put `https://` in front.
#[derive(Clone, Debug)]
pub struct RefDef {
    pub label: String,
    pub url: String,
}

#[derive(Clone, Debug)]
pub struct IngredientDef {
    pub id: String,
    pub name: String,
    pub kind: String,
    /// One value per axis.
    pub quality: Vec<f64>,
    /// One value per virtue.
    pub virtues: Vec<f64>,
    /// Harm per dose, before the guest's tolerance.
    pub toxic: f64,
    /// Must be kept locked (a unit with `locks`).
    pub poison: bool,
    /// Days before it spoils (0: never).
    pub keeps: u32,
    /// What a unit of it is worth (a market's default price; costs a preparation).
    pub price: f64,
    pub refs: Vec<RefDef>,
    pub text: String,
    /// A global kept equal to the sound stock of it (`global Chicken`): GlassBox rules and
    /// services use it, and what they take comes out of the lots, oldest first.
    pub global: Option<usize>,
    /// Kept cold (`cold 3`): each morning a lot not held by cold storage (units with `chills`)
    /// ages this many days more.
    pub cold: Option<u32>,
}

#[derive(Clone, Debug)]
pub struct TechniqueDef {
    pub id: String,
    pub name: String,
    /// Unit kinds that can do it, each with how well (`at alembic 1` / `at still 1.3`); empty: no
    /// equipment needed.
    pub at: Vec<(usize, f64)>,
    /// Work time it takes (from the workshop's time resource).
    pub time: f64,
    /// Added to the mixture's qualities: (axis, amount).
    pub shift: Vec<(usize, f64)>,
    pub strength: f64,
    pub toxic: f64,
    /// Days the product keeps (0: never spoils).
    pub keeps: u32,
    /// Doses per part.
    pub yields: f64,
    /// At least this share of the parts must be one of these ingredients (a vehicle: honey, sugar).
    pub needs: Option<(Vec<usize>, f64)>,
    /// The fewest parts it takes.
    pub min: f64,
    pub form: String,
    pub when: Vec<Test>,
    pub text: String,
}

#[derive(Clone, Debug)]
pub struct RecipeDef {
    pub id: String,
    pub name: String,
    pub technique: usize,
    /// (ingredient, parts)
    pub parts: Vec<(usize, f64)>,
    /// How far each part's share may stray, as a fraction of it, and still be this recipe.
    pub tolerance: f64,
    /// Its strength, times this (a formula made by the book).
    pub bonus: f64,
    /// Price per dose (0: worked out from its ingredients).
    pub price: f64,
    /// Made only before this inspection (a public preparation), and how many days it takes.
    pub public: Option<(usize, u32)>,
    /// Ailments it is written for (a physician may prescribe it).
    pub cures: Vec<usize>,
    pub when: Vec<Test>,
    pub source: String,
    pub refs: Vec<RefDef>,
    pub text: String,
    /// Not from a historical source: the ruleset's own.
    pub invented: bool,
}

#[derive(Clone, Debug)]
pub struct AilmentDef {
    pub id: String,
    pub name: String,
    /// The distemper, one value per axis: a remedy should be its contrary.
    pub quality: Vec<f64>,
    /// A request rather than a distemper (`quality any`): only the virtues count.
    pub any: bool,
    /// (virtue, how much)
    pub wants: Vec<(usize, f64)>,
    /// How often, against a guest's other ailments; per season if `season` lines are given.
    pub weight: f64,
    pub seasons: Vec<(usize, f64)>,
    pub when: Vec<Test>,
    pub text: String,
}

#[derive(Clone, Debug)]
pub struct SellDef {
    pub ingredient: usize,
    /// Units in stock after each restock.
    pub stock: f64,
    pub price: f64,
    /// Seasons it is offered in (empty: all).
    pub seasons: Vec<usize>,
}

#[derive(Clone, Debug)]
pub struct MarketDef {
    pub id: String,
    pub name: String,
    pub sells: Vec<SellDef>,
    /// Restocks every this many days (0: at the start of each season).
    pub restock: u32,
    /// Chance that a batch on offer is false (adulterated).
    pub false_share: f64,
    /// Prices vary by up to this fraction at each restock.
    pub vary: f64,
    pub when: Vec<Test>,
    pub text: String,
}

#[derive(Clone, Debug)]
pub struct FindDef {
    pub ingredient: usize,
    pub min: f64,
    pub max: f64,
    pub seasons: Vec<usize>,
}

#[derive(Clone, Debug)]
pub struct SiteDef {
    pub id: String,
    pub name: String,
    pub days: u32,
    pub cost: f64,
    pub finds: Vec<FindDef>,
    /// A helper (a global counting them) can go instead, bringing back this share.
    pub helper: Option<(usize, f64)>,
    pub when: Vec<Test>,
    pub text: String,
}

#[derive(Clone, Debug)]
pub struct StaffDef {
    pub id: String,
    pub name: String,
    /// The global resource that counts them.
    pub global: usize,
    pub cost: f64,
    pub wage: f64,
    pub max: u32,
    /// Work time each one adds every morning.
    pub time: f64,
    pub when: Vec<Test>,
    pub text: String,
    /// Individual hands (`crew`), each with a skill, tiredness and a shift.
    pub crew: Option<CrewDef>,
}

/// Staff as people (`crew` in a staff block): each hand has a name, a skill from 1 to 5,
/// tiredness from 0 to 100 and is on the night's shift or off.
#[derive(Clone, Debug)]
pub struct CrewDef {
    /// A new hand's skill, between these.
    pub skill: (u32, u32),
    /// Training one a level costs this, times the level reached.
    pub train: f64,
    /// While the doors are open, each global is set every tick to the sum over the hands on
    /// shift of skill × per × (1 − tiredness / 200): their work this tick.
    pub work: Vec<(usize, f64)>,
    /// Tiredness gained per tick on an open shift, and lost every morning (twice and a half as
    /// much after a night off).
    pub tire: f64,
    pub rest: f64,
    pub names: Vec<String>,
    /// Hands there from the start, free (the owner).
    pub start: u32,
}

/// A fine an inspection gives per cell where a layer is above a value (dirt in the kitchen,
/// heat round the fridge).
#[derive(Clone, Debug)]
pub struct MapFine {
    pub map: usize,
    pub above: f64,
    pub fine: f64,
    /// Only on cells of these rooms, and/or with these units (empty: any).
    pub rooms: Vec<usize>,
    pub units: Vec<usize>,
}

/// Something that happens on some days (a match, a concert, a festival): it sets globals for
/// the day and changes how many guests come.
#[derive(Clone, Debug)]
pub struct OccasionDef {
    pub id: String,
    pub name: String,
    pub text: String,
    pub days: Vec<u32>,
    /// Every this many days, from day `from` (0: not regularly).
    pub every: u32,
    pub from: u32,
    /// Chance each morning.
    pub chance: f64,
    pub when: Vec<Test>,
    /// Globals set for the day (back to 0 the next morning).
    pub set: Vec<(usize, f64)>,
    /// The chance of a guest, times this, for the day.
    pub arrive: f64,
}

#[derive(Clone, Debug)]
pub struct InspectionDef {
    pub id: String,
    pub name: String,
    /// Days between visits on average (0: only inquiries and ceremonies).
    pub every: f64,
    /// No visit before this day.
    pub first: u32,
    pub fine_false: f64,
    pub fine_spoiled: f64,
    pub fine_unlocked: f64,
    /// Chance of finding a false lot.
    pub detect: f64,
    /// Reputation for a clean visit, and lost per fault.
    pub praise: f64,
    pub shame: f64,
    pub text: String,
    /// Days it calls for certain.
    pub days: Vec<u32>,
    pub fine_maps: Vec<MapFine>,
    /// Per cold lot out of cold storage.
    pub fine_warm: f64,
    /// Per seat from which the way out is blocked (units that `block`).
    pub fine_exit: f64,
}

#[derive(Clone, Debug)]
pub struct WorkshopDef {
    pub id: String,
    /// The global resource work time is kept in, refilled every morning to `hours`.
    pub time: usize,
    pub hours: f64,
    /// Work time an assay takes.
    pub assay: f64,
    /// Price of a dose: what its ingredients cost, times this (when its recipe gives none).
    pub markup: f64,
    /// Reputation lost per point of harm, and for a death; the inspection that holds the inquiry.
    pub harm: f64,
    pub death: f64,
    /// Harm at which a guest dies.
    pub lethal: f64,
    pub inquiry: Option<usize>,
    /// Efficacy from which a guest counts as cured.
    pub cured: f64,
    /// How strong a simple dispensed as it is.
    pub simple: f64,
    /// A global set to the calendar's year every morning (for `if global Year atLeast 1572`).
    pub year: Option<usize>,
    /// The most potency counts for in efficacy: strength beyond it does no more good.
    pub potency: f64,
}

/// A recipe's `for` lines, kept until the ailments are read: (recipe, file, [(ailment, line)]).
pub(crate) type PendingCures = (usize, String, Vec<(String, usize)>);

/// Everything above, for one ruleset.
#[derive(Clone, Debug, Default)]
pub struct Craft {
    pub calendar: Option<CalendarDef>,
    pub axes: Vec<AxisDef>,
    pub virtues: Vec<VirtueDef>,
    pub ingredients: Vec<IngredientDef>,
    pub techniques: Vec<TechniqueDef>,
    pub recipes: Vec<RecipeDef>,
    pub ailments: Vec<AilmentDef>,
    pub markets: Vec<MarketDef>,
    pub sites: Vec<SiteDef>,
    pub staff: Vec<StaffDef>,
    pub inspections: Vec<InspectionDef>,
    pub workshop: Option<WorkshopDef>,
    pub occasions: Vec<OccasionDef>,
}

impl Craft {
    /// Whether the ruleset makes things at all.
    pub fn active(&self) -> bool {
        self.workshop.is_some()
            || !self.ingredients.is_empty()
            || self.calendar.is_some()
            || !self.occasions.is_empty()
    }
    pub fn ingredient(&self, id: &str) -> Option<usize> {
        self.ingredients.iter().position(|x| x.id == id)
    }
    pub fn technique(&self, id: &str) -> Option<usize> {
        self.techniques.iter().position(|x| x.id == id)
    }
    pub fn recipe(&self, id: &str) -> Option<usize> {
        self.recipes.iter().position(|x| x.id == id)
    }
    pub fn ailment(&self, id: &str) -> Option<usize> {
        self.ailments.iter().position(|x| x.id == id)
    }
    pub fn market(&self, id: &str) -> Option<usize> {
        self.markets.iter().position(|x| x.id == id)
    }
    pub fn site(&self, id: &str) -> Option<usize> {
        self.sites.iter().position(|x| x.id == id)
    }
    pub fn staff_kind(&self, id: &str) -> Option<usize> {
        self.staff.iter().position(|x| x.id == id)
    }
    pub fn inspection(&self, id: &str) -> Option<usize> {
        self.inspections.iter().position(|x| x.id == id)
    }
    pub fn season(&self, id: &str) -> Option<usize> {
        self.calendar
            .as_ref()?
            .seasons
            .iter()
            .position(|(s, _)| s == id)
    }
    fn axis(&self, id: &str) -> Option<usize> {
        self.axes.iter().position(|x| x.id == id)
    }
    fn virtue(&self, id: &str) -> Option<usize> {
        self.virtues.iter().position(|x| x.id == id)
    }
}

// ---------- parsing (called from script::load, in dependency order) ----------

fn err(f: &str, l: &Line, m: impl Into<String>) -> Error {
    Error::new(f, l.no, m)
}

fn text(l: &Line) -> String {
    l.words[1..].join(" ")
}

fn add_text(to: &mut String, l: &Line) {
    if !to.is_empty() {
        to.push(' ');
    }
    to.push_str(&text(l));
}

fn word<'a>(f: &str, l: &'a Line, i: usize) -> Result<&'a str, Error> {
    l.words
        .get(i)
        .map(String::as_str)
        .ok_or_else(|| err(f, l, format!("{} is incomplete", l.words.join(" "))))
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

fn reference(f: &str, l: &Line) -> Result<RefDef, Error> {
    let label = word(f, l, 1)?.replace('_', " ");
    let url = word(f, l, 2)?.to_string();
    Ok(RefDef { label, url })
}

fn ingredient_ref(rs: &Ruleset, f: &str, l: &Line, id: &str) -> Result<usize, Error> {
    rs.craft
        .ingredient(id)
        .ok_or_else(|| err(f, l, format!("there is no ingredient {id:?}")))
}

fn axis_ref(rs: &Ruleset, f: &str, l: &Line, id: &str) -> Result<usize, Error> {
    rs.craft
        .axis(id)
        .ok_or_else(|| err(f, l, format!("there is no axis {id:?}")))
}

fn virtue_ref(rs: &Ruleset, f: &str, l: &Line, id: &str) -> Result<usize, Error> {
    rs.craft
        .virtue(id)
        .ok_or_else(|| err(f, l, format!("there is no virtue {id:?}")))
}

/// Season ids from word `i` on.
pub(crate) fn seasons(rs: &Ruleset, f: &str, l: &Line, i: usize) -> Result<Vec<usize>, Error> {
    let mut out = Vec::new();
    for id in &l.words[i..] {
        out.push(
            rs.craft
                .season(id)
                .ok_or_else(|| err(f, l, format!("there is no season {id:?} in the calendar")))?,
        );
    }
    Ok(out)
}

fn global(rs: &mut Ruleset, f: &str, l: &Line, id: &str) -> Result<usize, Error> {
    rs.rules
        .declare_resource(id, Scope::Global)
        .map_err(|m| err(f, l, m))
}

pub(crate) fn calendar(rs: &mut Ruleset, f: &str, b: &Block) -> Result<(), Error> {
    if rs.craft.calendar.is_some() {
        return Err(Error::new(f, b.no, "there is more than one calendar"));
    }
    let mut c = CalendarDef {
        id: b.name.clone(),
        year: 1,
        days: 7,
        seasons: Vec::new(),
    };
    for l in &b.lines {
        match l.words[0].as_str() {
            "year" => c.year = number(f, l, 1)? as i32,
            "days" => c.days = number(f, l, 1)?.max(1.0) as u32,
            // season spring Spring
            "season" => {
                let id = word(f, l, 1)?.to_string();
                let name = if l.words.len() > 2 {
                    l.words[2..].join(" ")
                } else {
                    id.clone()
                };
                c.seasons.push((id, name));
            }
            _ => return Err(unknown(f, b, l)),
        }
    }
    if c.seasons.is_empty() {
        c.seasons.push(("year".into(), "Year".into()));
    }
    rs.craft.calendar = Some(c);
    Ok(())
}

pub(crate) fn axis(rs: &mut Ruleset, f: &str, b: &Block) -> Result<(), Error> {
    if rs.craft.axis(&b.name).is_some() {
        return Err(dup(f, b));
    }
    let mut a = AxisDef {
        id: b.name.clone(),
        name: b.name.clone(),
        poles: ("-".into(), "+".into()),
        range: 4.0,
    };
    for l in &b.lines {
        match l.words[0].as_str() {
            "name" => a.name = text(l),
            "poles" => a.poles = (word(f, l, 1)?.to_string(), word(f, l, 2)?.to_string()),
            "range" => a.range = number(f, l, 1)?.max(0.1),
            _ => return Err(unknown(f, b, l)),
        }
    }
    rs.craft.axes.push(a);
    Ok(())
}

pub(crate) fn virtue(rs: &mut Ruleset, f: &str, b: &Block) -> Result<(), Error> {
    if rs.craft.virtue(&b.name).is_some() {
        return Err(dup(f, b));
    }
    let mut v = VirtueDef {
        id: b.name.clone(),
        name: b.name.clone(),
    };
    for l in &b.lines {
        match l.words[0].as_str() {
            "name" => v.name = text(l),
            _ => return Err(unknown(f, b, l)),
        }
    }
    rs.craft.virtues.push(v);
    Ok(())
}

pub(crate) fn ingredient(rs: &mut Ruleset, f: &str, b: &Block) -> Result<(), Error> {
    if rs.craft.ingredient(&b.name).is_some() {
        return Err(dup(f, b));
    }
    let mut d = IngredientDef {
        id: b.name.clone(),
        name: b.name.clone(),
        kind: String::new(),
        quality: vec![0.0; rs.craft.axes.len()],
        virtues: vec![0.0; rs.craft.virtues.len()],
        toxic: 0.0,
        poison: false,
        keeps: 0,
        price: 1.0,
        refs: Vec::new(),
        text: String::new(),
        global: None,
        cold: None,
    };
    for l in &b.lines {
        match l.words[0].as_str() {
            "name" => d.name = text(l),
            "kind" => d.kind = text(l),
            // quality heat 3
            "quality" => {
                let a = axis_ref(rs, f, l, word(f, l, 1)?)?;
                d.quality[a] = number(f, l, 2)?;
            }
            // virtue purge 2
            "virtue" => {
                let v = virtue_ref(rs, f, l, word(f, l, 1)?)?;
                d.virtues[v] = number(f, l, 2)?;
            }
            "toxic" => d.toxic = number(f, l, 1)?.max(0.0),
            "poison" => d.poison = true,
            "keeps" => d.keeps = number(f, l, 1)?.max(0.0) as u32,
            "price" => d.price = number(f, l, 1)?.max(0.0),
            "global" => d.global = Some(global(rs, f, l, word(f, l, 1)?)?),
            "cold" => {
                d.cold = Some(if l.words.len() > 1 {
                    number(f, l, 1)?.max(0.0) as u32
                } else {
                    2
                })
            }
            "ref" => d.refs.push(reference(f, l)?),
            "text" => add_text(&mut d.text, l),
            _ => return Err(unknown(f, b, l)),
        }
    }
    rs.craft.ingredients.push(d);
    Ok(())
}

pub(crate) fn technique(rs: &mut Ruleset, f: &str, b: &Block) -> Result<(), Error> {
    if rs.craft.technique(&b.name).is_some() {
        return Err(dup(f, b));
    }
    let mut t = TechniqueDef {
        id: b.name.clone(),
        name: b.name.clone(),
        at: Vec::new(),
        time: 1.0,
        shift: Vec::new(),
        strength: 1.0,
        toxic: 1.0,
        keeps: 0,
        yields: 1.0,
        needs: None,
        min: 1.0,
        form: b.name.clone(),
        when: Vec::new(),
        text: String::new(),
    };
    for l in &b.lines {
        match l.words[0].as_str() {
            "name" => t.name = text(l),
            // at mortar 1 / at alembic,still: every kind at 1
            "at" => {
                let k = if l.words.len() > 2 {
                    number(f, l, 2)?
                } else {
                    1.0
                };
                for id in word(f, l, 1)?.split(',').filter(|s| !s.is_empty()) {
                    let u = rs
                        .unit(id)
                        .ok_or_else(|| err(f, l, format!("there is no unit {id:?}")))?;
                    t.at.push((u, k));
                }
            }
            "time" => t.time = number(f, l, 1)?.max(0.0),
            // shift heat 1
            "shift" => {
                let a = axis_ref(rs, f, l, word(f, l, 1)?)?;
                t.shift.push((a, number(f, l, 2)?));
            }
            "strength" => t.strength = number(f, l, 1)?.max(0.0),
            "toxic" => t.toxic = number(f, l, 1)?.max(0.0),
            "keeps" => t.keeps = number(f, l, 1)?.max(0.0) as u32,
            "yield" => t.yields = number(f, l, 1)?.max(0.01),
            // needs miele,zucchero 0.25
            "needs" => {
                let mut list = Vec::new();
                for id in word(f, l, 1)?.split(',').filter(|s| !s.is_empty()) {
                    list.push(ingredient_ref(rs, f, l, id)?);
                }
                t.needs = Some((list, number(f, l, 2)?.clamp(0.0, 1.0)));
            }
            "min" => t.min = number(f, l, 1)?.max(0.0),
            "form" => t.form = text(l),
            "if" => {
                let x = crate::script::parse_test(rs, f, l, 1)?;
                t.when.push(x);
            }
            "text" => add_text(&mut t.text, l),
            _ => return Err(unknown(f, b, l)),
        }
    }
    rs.craft.techniques.push(t);
    Ok(())
}

pub(crate) fn recipe(rs: &mut Ruleset, f: &str, b: &Block) -> Result<(), Error> {
    if rs.craft.recipe(&b.name).is_some() {
        return Err(dup(f, b));
    }
    let mut r = RecipeDef {
        id: b.name.clone(),
        name: b.name.clone(),
        technique: usize::MAX,
        parts: Vec::new(),
        tolerance: 0.25,
        bonus: 1.0,
        price: 0.0,
        public: None,
        cures: Vec::new(),
        when: Vec::new(),
        source: String::new(),
        refs: Vec::new(),
        text: String::new(),
        invented: false,
    };
    let mut cures: Vec<(String, usize)> = Vec::new();
    for l in &b.lines {
        match l.words[0].as_str() {
            "name" => r.name = text(l),
            // method mix (a `technique mix` line would start a technique block)
            "method" => {
                let id = word(f, l, 1)?;
                r.technique = rs
                    .craft
                    .technique(id)
                    .ok_or_else(|| err(f, l, format!("there is no technique {id:?}")))?;
            }
            // part vipera 4
            "part" => {
                let x = ingredient_ref(rs, f, l, word(f, l, 1)?)?;
                let n = number(f, l, 2)?;
                if n <= 0.0 {
                    return Err(err(f, l, "parts are more than 0"));
                }
                if r.parts.iter().any(|(y, _)| *y == x) {
                    return Err(err(f, l, "that ingredient is given twice"));
                }
                r.parts.push((x, n));
            }
            "tolerance" => r.tolerance = number(f, l, 1)?.clamp(0.0, 1.0),
            "bonus" => r.bonus = number(f, l, 1)?.max(0.0),
            "price" => r.price = number(f, l, 1)?.max(0.0),
            // public collegio 3
            "public" => {
                let id = word(f, l, 1)?;
                let x = rs
                    .craft
                    .inspection(id)
                    .ok_or_else(|| err(f, l, format!("there is no inspection {id:?}")))?;
                let days = if l.words.len() > 2 {
                    number(f, l, 2)?.max(0.0) as u32
                } else {
                    0
                };
                r.public = Some((x, days));
            }
            // for catarro tosse (ailments are read after recipes)
            "for" => {
                for id in &l.words[1..] {
                    cures.push((id.clone(), l.no));
                }
            }
            "if" => {
                let x = crate::script::parse_test(rs, f, l, 1)?;
                r.when.push(x);
            }
            "source" => add_text(&mut r.source, l),
            "ref" => r.refs.push(reference(f, l)?),
            "text" => add_text(&mut r.text, l),
            "invented" => r.invented = true,
            _ => return Err(unknown(f, b, l)),
        }
    }
    if r.technique == usize::MAX || r.parts.is_empty() {
        return Err(Error::new(
            f,
            b.no,
            format!(
                "recipe {} needs `method <technique>` and `part` lines",
                b.name
            ),
        ));
    }
    rs.craft.recipes.push(r);
    rs.craft_pending
        .push((rs.craft.recipes.len() - 1, f.to_string(), cures));
    Ok(())
}

pub(crate) fn ailment(rs: &mut Ruleset, f: &str, b: &Block) -> Result<(), Error> {
    if rs.craft.ailment(&b.name).is_some() {
        return Err(dup(f, b));
    }
    let mut a = AilmentDef {
        id: b.name.clone(),
        name: b.name.clone(),
        quality: vec![0.0; rs.craft.axes.len()],
        any: false,
        wants: Vec::new(),
        weight: 1.0,
        seasons: Vec::new(),
        when: Vec::new(),
        text: String::new(),
    };
    for l in &b.lines {
        match l.words[0].as_str() {
            "name" => a.name = text(l),
            "quality" if l.words.get(1).map(String::as_str) == Some("any") => a.any = true,
            "quality" => {
                let x = axis_ref(rs, f, l, word(f, l, 1)?)?;
                a.quality[x] = number(f, l, 2)?;
            }
            "wants" => {
                let v = virtue_ref(rs, f, l, word(f, l, 1)?)?;
                a.wants.push((v, number(f, l, 2)?.max(0.0)));
            }
            "weight" => a.weight = number(f, l, 1)?.max(0.0),
            // season inverno 3: how often in that season (instead of weight)
            "season" => {
                let s = rs
                    .craft
                    .season(word(f, l, 1)?)
                    .ok_or_else(|| err(f, l, format!("there is no season {:?}", l.words[1])))?;
                a.seasons.push((s, number(f, l, 2)?.max(0.0)));
            }
            "if" => {
                let x = crate::script::parse_test(rs, f, l, 1)?;
                a.when.push(x);
            }
            "text" => add_text(&mut a.text, l),
            _ => return Err(unknown(f, b, l)),
        }
    }
    rs.craft.ailments.push(a);
    Ok(())
}

/// The recipes' `for` lines, once the ailments are known.
pub(crate) fn resolve_cures(rs: &mut Ruleset) -> Result<(), Error> {
    for (r, f, cures) in std::mem::take(&mut rs.craft_pending) {
        for (id, no) in cures {
            let a = rs
                .craft
                .ailment(&id)
                .ok_or_else(|| Error::new(&f, no, format!("there is no ailment {id:?}")))?;
            rs.craft.recipes[r].cures.push(a);
        }
    }
    Ok(())
}

pub(crate) fn market(rs: &mut Ruleset, f: &str, b: &Block) -> Result<(), Error> {
    if rs.craft.market(&b.name).is_some() {
        return Err(dup(f, b));
    }
    let mut m = MarketDef {
        id: b.name.clone(),
        name: b.name.clone(),
        sells: Vec::new(),
        restock: 0,
        false_share: 0.0,
        vary: 0.0,
        when: Vec::new(),
        text: String::new(),
    };
    for l in &b.lines {
        match l.words[0].as_str() {
            "name" => m.name = text(l),
            // sells cannella 6 [price] [season ...]
            "sells" => {
                let x = ingredient_ref(rs, f, l, word(f, l, 1)?)?;
                let stock = number(f, l, 2)?.max(0.0);
                let mut i = 3;
                let price = match l.words.get(3).and_then(|w| w.parse::<f64>().ok()) {
                    Some(p) => {
                        i = 4;
                        p
                    }
                    None => rs.craft.ingredients[x].price,
                };
                let seasons = if l.words.get(i).map(String::as_str) == Some("season") {
                    seasons(rs, f, l, i + 1)?
                } else if l.words.len() > i {
                    return Err(err(f, l, "sells <ingredient> <stock> [price] [season ...]"));
                } else {
                    Vec::new()
                };
                m.sells.push(SellDef {
                    ingredient: x,
                    stock,
                    price,
                    seasons,
                });
            }
            "restock" => m.restock = number(f, l, 1)?.max(0.0) as u32,
            "false" => m.false_share = number(f, l, 1)?.clamp(0.0, 1.0),
            "vary" => m.vary = number(f, l, 1)?.clamp(0.0, 0.95),
            "if" => {
                let x = crate::script::parse_test(rs, f, l, 1)?;
                m.when.push(x);
            }
            "text" => add_text(&mut m.text, l),
            _ => return Err(unknown(f, b, l)),
        }
    }
    rs.craft.markets.push(m);
    Ok(())
}

pub(crate) fn site(rs: &mut Ruleset, f: &str, b: &Block) -> Result<(), Error> {
    if rs.craft.site(&b.name).is_some() {
        return Err(dup(f, b));
    }
    let mut s = SiteDef {
        id: b.name.clone(),
        name: b.name.clone(),
        days: 1,
        cost: 0.0,
        finds: Vec::new(),
        helper: None,
        when: Vec::new(),
        text: String::new(),
    };
    for l in &b.lines {
        match l.words[0].as_str() {
            "name" => s.name = text(l),
            "days" => s.days = number(f, l, 1)?.max(1.0) as u32,
            "cost" => s.cost = number(f, l, 1)?.max(0.0),
            // find salvia 2 5 [season ...]
            "find" => {
                let x = ingredient_ref(rs, f, l, word(f, l, 1)?)?;
                let (min, max) = (number(f, l, 2)?.max(0.0), number(f, l, 3)?.max(0.0));
                if max < min {
                    return Err(err(f, l, "find <ingredient> <min> <max> [season ...]"));
                }
                let seasons = match l.words.get(4).map(String::as_str) {
                    None => Vec::new(),
                    Some("season") => seasons(rs, f, l, 5)?,
                    Some(_) => seasons(rs, f, l, 4)?,
                };
                s.finds.push(FindDef {
                    ingredient: x,
                    min,
                    max,
                    seasons,
                });
            }
            // helper Garzoni 0.5
            "helper" => {
                let g = global(rs, f, l, word(f, l, 1)?)?;
                s.helper = Some((g, number(f, l, 2)?.clamp(0.0, 1.0)));
            }
            "if" => {
                let x = crate::script::parse_test(rs, f, l, 1)?;
                s.when.push(x);
            }
            "text" => add_text(&mut s.text, l),
            _ => return Err(unknown(f, b, l)),
        }
    }
    rs.craft.sites.push(s);
    Ok(())
}

pub(crate) fn staff(rs: &mut Ruleset, f: &str, b: &Block) -> Result<(), Error> {
    if rs.craft.staff_kind(&b.name).is_some() {
        return Err(dup(f, b));
    }
    let mut s = StaffDef {
        id: b.name.clone(),
        name: b.name.clone(),
        global: usize::MAX,
        cost: 0.0,
        wage: 0.0,
        max: 1,
        time: 0.0,
        when: Vec::new(),
        text: String::new(),
        crew: None,
    };
    fn crew(s: &mut StaffDef) -> &mut CrewDef {
        s.crew.get_or_insert(CrewDef {
            skill: (1, 3),
            train: 20.0,
            work: Vec::new(),
            tire: 0.3,
            rest: 30.0,
            names: Vec::new(),
            start: 0,
        })
    }
    for l in &b.lines {
        match l.words[0].as_str() {
            "name" => s.name = text(l),
            "crew" => {
                crew(&mut s);
            }
            "skill" => {
                let (lo, hi) = (number(f, l, 1)?, number(f, l, 2)?);
                crew(&mut s).skill = (lo.clamp(1.0, 5.0) as u32, hi.clamp(lo, 5.0) as u32);
            }
            "train" => crew(&mut s).train = number(f, l, 1)?.max(0.0),
            "work" => {
                let g = global(rs, f, l, word(f, l, 1)?)?;
                let k = number(f, l, 2)?;
                crew(&mut s).work.push((g, k));
            }
            "tire" => crew(&mut s).tire = number(f, l, 1)?.max(0.0),
            "rest" => crew(&mut s).rest = number(f, l, 1)?.max(0.0),
            "names" => crew(&mut s)
                .names
                .extend(l.words[1..].iter().map(|w| w.replace('_', " "))),
            "start" => crew(&mut s).start = number(f, l, 1)?.max(0.0) as u32,
            "global" => s.global = global(rs, f, l, word(f, l, 1)?)?,
            "cost" => s.cost = number(f, l, 1)?.max(0.0),
            "wage" => s.wage = number(f, l, 1)?.max(0.0),
            "max" => s.max = number(f, l, 1)?.max(0.0) as u32,
            "time" => s.time = number(f, l, 1)?,
            "if" => {
                let x = crate::script::parse_test(rs, f, l, 1)?;
                s.when.push(x);
            }
            "text" => add_text(&mut s.text, l),
            _ => return Err(unknown(f, b, l)),
        }
    }
    if s.global == usize::MAX {
        return Err(Error::new(
            f,
            b.no,
            format!("staff {} needs `global <resource>` to count them", b.name),
        ));
    }
    rs.craft.staff.push(s);
    Ok(())
}

pub(crate) fn inspection(rs: &mut Ruleset, f: &str, b: &Block) -> Result<(), Error> {
    if rs.craft.inspection(&b.name).is_some() {
        return Err(dup(f, b));
    }
    let mut x = InspectionDef {
        id: b.name.clone(),
        name: b.name.clone(),
        every: 0.0,
        first: 1,
        fine_false: 0.0,
        fine_spoiled: 0.0,
        fine_unlocked: 0.0,
        detect: 1.0,
        praise: 0.0,
        shame: 0.0,
        text: String::new(),
        days: Vec::new(),
        fine_maps: Vec::new(),
        fine_warm: 0.0,
        fine_exit: 0.0,
    };
    for l in &b.lines {
        match l.words[0].as_str() {
            "name" => x.name = text(l),
            "every" => x.every = number(f, l, 1)?.max(0.0),
            "first" => x.first = number(f, l, 1)?.max(1.0) as u32,
            "day" => {
                for i in 1..l.words.len() {
                    x.days.push(number(f, l, i)?.max(1.0) as u32);
                }
            }
            // fine map Dirt 4 6 [in kitchen ...] [at fridge ...]
            "fine" if l.words.get(1).map(String::as_str) == Some("map") => {
                let id = word(f, l, 2)?;
                let map = rs
                    .rules
                    .map(id)
                    .ok_or_else(|| err(f, l, format!("there is no layer {id:?}")))?;
                let mut mf = MapFine {
                    map,
                    above: number(f, l, 3)?,
                    fine: number(f, l, 4)?.max(0.0),
                    rooms: Vec::new(),
                    units: Vec::new(),
                };
                let mut mode = "";
                for w in &l.words[5..] {
                    match w.as_str() {
                        "in" | "at" => mode = if w == "in" { "in" } else { "at" },
                        id if mode == "in" => mf.rooms.push(
                            rs.room(id)
                                .ok_or_else(|| err(f, l, format!("there is no room {id:?}")))?,
                        ),
                        id if mode == "at" => mf.units.push(
                            rs.unit(id)
                                .ok_or_else(|| err(f, l, format!("there is no unit {id:?}")))?,
                        ),
                        w => return Err(err(f, l, format!("expected in or at, found {w:?}"))),
                    }
                }
                x.fine_maps.push(mf);
            }
            "fine" if l.words.get(1).map(String::as_str) == Some("warm") => {
                x.fine_warm = number(f, l, 2)?.max(0.0)
            }
            "fine" if l.words.get(1).map(String::as_str) == Some("exit") => {
                x.fine_exit = number(f, l, 2)?.max(0.0)
            }
            // fine false 20 / fine spoiled 5 / fine unlocked 15
            "fine" => {
                let v = number(f, l, 2)?.max(0.0);
                match word(f, l, 1)? {
                    "false" => x.fine_false = v,
                    "spoiled" => x.fine_spoiled = v,
                    "unlocked" => x.fine_unlocked = v,
                    w => {
                        return Err(err(
                            f,
                            l,
                            format!("fines are for false, spoiled or unlocked, not {w:?}"),
                        ))
                    }
                }
            }
            "detect" => x.detect = number(f, l, 1)?.clamp(0.0, 1.0),
            "praise" => x.praise = number(f, l, 1)?,
            "shame" => x.shame = number(f, l, 1)?,
            "text" => add_text(&mut x.text, l),
            _ => return Err(unknown(f, b, l)),
        }
    }
    rs.craft.inspections.push(x);
    Ok(())
}

pub(crate) fn workshop(rs: &mut Ruleset, f: &str, b: &Block) -> Result<(), Error> {
    if rs.craft.workshop.is_some() {
        return Err(Error::new(f, b.no, "there is more than one workshop"));
    }
    let mut w = WorkshopDef {
        id: b.name.clone(),
        time: usize::MAX,
        hours: 8.0,
        assay: 1.0,
        markup: 2.0,
        harm: 3.0,
        death: 15.0,
        lethal: 2.0,
        inquiry: None,
        cured: 0.6,
        simple: 0.8,
        year: None,
        potency: 1.25,
    };
    for l in &b.lines {
        match l.words[0].as_str() {
            // time Ore 8
            "time" => {
                w.time = global(rs, f, l, word(f, l, 1)?)?;
                w.hours = number(f, l, 2)?.max(0.0);
            }
            "assay" => w.assay = number(f, l, 1)?.max(0.0),
            "markup" => w.markup = number(f, l, 1)?.max(0.0),
            "harm" => w.harm = number(f, l, 1)?.max(0.0),
            "death" => w.death = number(f, l, 1)?.max(0.0),
            "lethal" => w.lethal = number(f, l, 1)?.max(0.01),
            "cured" => w.cured = number(f, l, 1)?.clamp(0.0, 1.0),
            "simple" => w.simple = number(f, l, 1)?.max(0.0),
            "year" => w.year = Some(global(rs, f, l, word(f, l, 1)?)?),
            "potency" => w.potency = number(f, l, 1)?.max(0.0),
            "inquiry" => {
                let id = word(f, l, 1)?;
                w.inquiry = Some(
                    rs.craft
                        .inspection(id)
                        .ok_or_else(|| err(f, l, format!("there is no inspection {id:?}")))?,
                );
            }
            _ => return Err(unknown(f, b, l)),
        }
    }
    if w.time == usize::MAX {
        let g = rs
            .rules
            .declare_resource("WorkTime", Scope::Global)
            .map_err(|m| Error::new(f, b.no, m))?;
        w.time = g;
    }
    rs.craft.workshop = Some(w);
    Ok(())
}

/// Checks that hold across blocks.
pub(crate) fn check(rs: &Ruleset) -> Result<(), Error> {
    let c = &rs.craft;
    let whole = |m: String| Error::new("ruleset", 0, m);
    let uses_time = !c.techniques.is_empty() || !c.recipes.is_empty();
    if uses_time && c.workshop.is_none() {
        return Err(whole(
            "techniques need a `workshop` block (the work time they take)".into(),
        ));
    }
    for (g, def) in rs.guests.iter().enumerate() {
        if !def.ailments.is_empty() && c.workshop.is_none() {
            return Err(whole(format!(
                "guest {} has ailments but there is no workshop to treat them",
                rs.guests[g].id
            )));
        }
    }
    Ok(())
}

/// The workshop's part of the ruleset's catalog (`catalog().craft`).
pub fn catalog(rs: &Ruleset) -> serde_json::Value {
    use serde_json::json;
    let c = &rs.craft;
    let ing = |i: usize| c.ingredients[i].id.clone();
    let res = |r: usize| rs.rules.resources[r].id.clone();
    let seasons = |v: &[usize]| -> Vec<String> {
        let cal = c.calendar.as_ref();
        v.iter()
            .filter_map(|&s| cal.map(|k| k.seasons[s].0.clone()))
            .collect()
    };
    let refs = |r: &[RefDef]| -> Vec<serde_json::Value> {
        r.iter()
            .map(|x| {
                let url = if x.url.contains("://") {
                    x.url.clone()
                } else {
                    format!("https://{}", x.url)
                };
                json!({ "label": x.label, "url": url })
            })
            .collect()
    };
    let named = |v: &[f64],
                 names: &dyn Fn(usize) -> String|
     -> serde_json::Map<String, serde_json::Value> {
        v.iter()
            .enumerate()
            .filter(|(_, x)| **x != 0.0)
            .map(|(i, x)| (names(i), json!(x)))
            .collect()
    };
    let axis = |i: usize| c.axes[i].id.clone();
    let virtue = |i: usize| c.virtues[i].id.clone();
    json!({
        "calendar": c.calendar.as_ref().map(|k| json!({
            "id": k.id, "year": k.year, "days": k.days,
            "seasons": k.seasons.iter().map(|(id, name)| json!({ "id": id, "name": name })).collect::<Vec<_>>(),
        })),
        "axes": c.axes.iter().map(|a| json!({ "id": a.id, "name": a.name, "poles": [a.poles.0, a.poles.1], "range": a.range })).collect::<Vec<_>>(),
        "virtues": c.virtues.iter().map(|v| json!({ "id": v.id, "name": v.name })).collect::<Vec<_>>(),
        "ingredients": c.ingredients.iter().map(|x| json!({
            "id": x.id, "name": x.name, "kind": x.kind,
            "quality": named(&x.quality, &axis), "virtues": named(&x.virtues, &virtue),
            "toxic": x.toxic, "poison": x.poison, "keeps": x.keeps, "price": x.price,
            "refs": refs(&x.refs), "text": x.text,
            "global": x.global.map(res), "cold": x.cold,
        })).collect::<Vec<_>>(),
        "techniques": c.techniques.iter().map(|t| json!({
            "id": t.id, "name": t.name, "form": t.form, "time": t.time,
            "at": t.at.iter().map(|&(u, k)| json!({ "unit": rs.units[u].id, "strength": k })).collect::<Vec<_>>(),
            "shift": t.shift.iter().map(|&(a, v)| json!({ "axis": axis(a), "by": v })).collect::<Vec<_>>(),
            "strength": t.strength, "toxic": t.toxic, "keeps": t.keeps, "yield": t.yields, "min": t.min,
            "needs": t.needs.as_ref().map(|(l, share)| json!({ "any": l.iter().map(|&i| ing(i)).collect::<Vec<_>>(), "share": share })),
            "text": t.text,
        })).collect::<Vec<_>>(),
        "recipes": c.recipes.iter().map(|r| json!({
            "id": r.id, "name": r.name, "method": c.techniques[r.technique].id,
            "parts": r.parts.iter().map(|&(i, n)| json!([ing(i), n])).collect::<Vec<_>>(),
            "tolerance": r.tolerance, "bonus": r.bonus, "price": r.price,
            "public": r.public.map(|(x, d)| json!({ "inspection": c.inspections[x].id, "days": d })),
            "for": r.cures.iter().map(|&a| c.ailments[a].id.clone()).collect::<Vec<_>>(),
            "source": r.source, "refs": refs(&r.refs), "text": r.text, "invented": r.invented,
        })).collect::<Vec<_>>(),
        "ailments": c.ailments.iter().map(|a| json!({
            "id": a.id, "name": a.name, "quality": named(&a.quality, &axis), "any": a.any,
            "wants": a.wants.iter().map(|&(v, n)| json!([virtue(v), n])).collect::<Vec<_>>(),
            "text": a.text,
        })).collect::<Vec<_>>(),
        "markets": c.markets.iter().map(|m| json!({
            "id": m.id, "name": m.name, "restock": m.restock, "text": m.text,
            "sells": m.sells.iter().map(|s| json!({ "ingredient": ing(s.ingredient), "stock": s.stock, "price": s.price, "seasons": seasons(&s.seasons) })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "sites": c.sites.iter().map(|s| json!({
            "id": s.id, "name": s.name, "days": s.days, "cost": s.cost, "text": s.text,
            "helper": s.helper.map(|(g, k)| json!({ "global": res(g), "share": k })),
            "finds": s.finds.iter().map(|x| json!({ "ingredient": ing(x.ingredient), "min": x.min, "max": x.max, "seasons": seasons(&x.seasons) })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "staff": c.staff.iter().map(|s| json!({
            "id": s.id, "name": s.name, "global": res(s.global), "cost": s.cost, "wage": s.wage, "max": s.max, "time": s.time, "text": s.text,
            "crew": s.crew.as_ref().map(|k| json!({
                "skill": [k.skill.0, k.skill.1], "train": k.train, "tire": k.tire, "rest": k.rest, "start": k.start,
                "work": k.work.iter().map(|&(g, v)| json!([res(g), v])).collect::<Vec<_>>(),
            })),
        })).collect::<Vec<_>>(),
        "occasions": c.occasions.iter().map(|o| json!({
            "id": o.id, "name": o.name, "text": o.text, "days": o.days, "every": o.every, "from": o.from,
            "chance": o.chance, "arrive": o.arrive,
            "set": o.set.iter().map(|&(g, v)| json!([res(g), v])).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "inspections": c.inspections.iter().map(|x| json!({
            "id": x.id, "name": x.name, "every": x.every, "first": x.first,
            "fines": { "false": x.fine_false, "spoiled": x.fine_spoiled, "unlocked": x.fine_unlocked },
            "praise": x.praise, "shame": x.shame, "text": x.text, "days": x.days,
            "warm": x.fine_warm, "exit": x.fine_exit,
            "maps": x.fine_maps.iter().map(|m| json!({
                "layer": rs.rules.maps[m.map].id, "above": m.above, "fine": m.fine,
                "rooms": m.rooms.iter().map(|&r| rs.rooms[r].id.clone()).collect::<Vec<_>>(),
                "units": m.units.iter().map(|&u| rs.units[u].id.clone()).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "workshop": c.workshop.as_ref().map(|w| json!({
            "id": w.id, "time": res(w.time), "hours": w.hours, "assay": w.assay, "markup": w.markup,
            "lethal": w.lethal, "cured": w.cured,
        })),
        "units": rs.units.iter().filter(|u| !u.grows.is_empty() || u.locks > 0 || u.chills > 0.0).map(|u| json!({
            "id": u.id, "locks": u.locks, "chills": u.chills,
            "grows": u.grows.iter().map(|(i, n, s)| json!({ "ingredient": ing(*i), "amount": n, "seasons": seasons(s) })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
    })
}

/// `occasion derby`: a day that is not like the others.
///
/// ```text
/// occasion derby
///     name Bologna at home
///     text After the match the fans come down the street.
///     day 3                  # on these days (any number of lines)
///     every 7 3              # or every 7 days from day 3
///     chance 0.1             # or by chance, each morning
///     if season inverno      # only while these hold
///     set Fans 1             # globals for the day (0 again the next morning)
///     arrive 1.5             # the chance of a guest, times this, for the day
/// end
/// ```
pub(crate) fn occasion(rs: &mut Ruleset, f: &str, b: &Block) -> Result<(), Error> {
    if rs.craft.occasions.iter().any(|o| o.id == b.name) {
        return Err(dup(f, b));
    }
    let mut o = OccasionDef {
        id: b.name.clone(),
        name: b.name.clone(),
        text: String::new(),
        days: Vec::new(),
        every: 0,
        from: 1,
        chance: 0.0,
        when: Vec::new(),
        set: Vec::new(),
        arrive: 1.0,
    };
    for l in &b.lines {
        match l.words[0].as_str() {
            "name" => o.name = text(l),
            "text" => add_text(&mut o.text, l),
            "day" => {
                for i in 1..l.words.len() {
                    o.days.push(number(f, l, i)?.max(1.0) as u32);
                }
            }
            "every" => {
                o.every = number(f, l, 1)?.max(1.0) as u32;
                if l.words.len() > 2 {
                    o.from = number(f, l, 2)?.max(1.0) as u32;
                }
            }
            "chance" => o.chance = number(f, l, 1)?.clamp(0.0, 1.0),
            "if" => {
                let x = crate::script::parse_test(rs, f, l, 1)?;
                o.when.push(x);
            }
            "set" => {
                let g = global(rs, f, l, word(f, l, 1)?)?;
                o.set.push((g, number(f, l, 2)?));
            }
            "arrive" => o.arrive = number(f, l, 1)?.max(0.0),
            _ => return Err(unknown(f, b, l)),
        }
    }
    rs.craft.occasions.push(o);
    Ok(())
}

/// `score value`: how a forecast scores the shop, as a sum of terms.
///
/// ```text
/// score value
///     name Shop value
///     seats 2                # per seat
///     layer Appeal 20        # the layer's mean over the dug cells, times this
///     entrance Curb 5        # the layer at the entrance, times this
///     combo pass 3           # per unit where the combo holds
///     units lantern,noren 1  # per unit of these kinds
///     global Reputation 1
///     visitors 1             # expected guests a night
///     income 0.1             # expected takings a night
/// end
/// ```
pub(crate) fn score(rs: &mut Ruleset, f: &str, b: &Block) -> Result<(), Error> {
    use crate::script::{ScoreDef, ScoreTerm};
    if rs.scores.iter().any(|x| x.id == b.name) {
        return Err(dup(f, b));
    }
    let mut d = ScoreDef {
        id: b.name.clone(),
        name: b.name.clone(),
        terms: Vec::new(),
    };
    let layer = |rs: &Ruleset, l: &Line| -> Result<usize, Error> {
        let id = word(f, l, 1)?;
        rs.rules
            .map(id)
            .ok_or_else(|| err(f, l, format!("there is no layer {id:?}")))
    };
    for l in &b.lines {
        let t = match l.words[0].as_str() {
            "name" => {
                d.name = text(l);
                continue;
            }
            "seats" => ScoreTerm::Seats(number(f, l, 1)?),
            "visitors" => ScoreTerm::Visitors(number(f, l, 1)?),
            "income" => ScoreTerm::Income(number(f, l, 1)?),
            "layer" => ScoreTerm::LayerMean(layer(rs, l)?, number(f, l, 2)?),
            "entrance" => ScoreTerm::Entrance(layer(rs, l)?, number(f, l, 2)?),
            "combo" => {
                let id = word(f, l, 1)?;
                let c = rs
                    .combo(id)
                    .ok_or_else(|| err(f, l, format!("there is no combo {id:?}")))?;
                ScoreTerm::Combo(c, number(f, l, 2)?)
            }
            "units" => {
                let mut list = Vec::new();
                for id in word(f, l, 1)?.split(',').filter(|s| !s.is_empty()) {
                    list.push(
                        rs.unit(id)
                            .ok_or_else(|| err(f, l, format!("there is no unit {id:?}")))?,
                    );
                }
                ScoreTerm::Units(list, number(f, l, 2)?)
            }
            "global" => ScoreTerm::Global(global(rs, f, l, word(f, l, 1)?)?, number(f, l, 2)?),
            _ => return Err(unknown(f, b, l)),
        };
        d.terms.push(t);
    }
    rs.scores.push(d);
    Ok(())
}
