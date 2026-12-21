//! The workshop at work: the calendar, the stock (lots of ingredients and of prepared remedies,
//! each with its age and, hidden, whether it is false), markets, gathering, preparing, dispensing
//! to guests with ailments, staff and inspections. The blocks are read in `craft.rs`.
//!
//! Nothing here runs for a ruleset without workshop blocks, and nothing here draws from the dice
//! unless such a block asks for it, so older rulesets replay exactly as before.

use serde::Serialize;

use super::{Event, Game, Guest};
use crate::craft::{Craft, IngredientDef};
use crate::script::Test;

/// What a lot holds.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum What {
    Ingredient(usize),
    Product(Box<Product>),
}

/// A prepared remedy.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Product {
    pub name: String,
    pub recipe: Option<usize>,
    pub technique: usize,
    /// One value per axis, per virtue.
    pub quality: Vec<f64>,
    pub virtues: Vec<f64>,
    /// Harm per dose.
    pub toxic: f64,
    pub potency: f64,
    /// Price of a dose.
    pub price: f64,
    /// Made publicly before the inspectors, and passed.
    pub approved: bool,
    /// (ingredient, parts)
    pub parts: Vec<(usize, f64)>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Lot {
    pub id: u32,
    pub what: What,
    pub qty: f64,
    /// Days in stock.
    pub age: u32,
    /// Days it keeps (0: for ever).
    pub keeps: u32,
    /// False goods (adulterated, or made with them): hidden until assayed or found.
    pub adulterated: bool,
    /// Assayed: the player knows whether it is false.
    pub assayed: bool,
    /// Where it came from: a market, a site, a garden bed, the workshop, a supply.
    pub from: String,
    /// The day it came in.
    pub day: u32,
}

impl Lot {
    pub fn spoiled(&self) -> bool {
        self.keeps > 0 && self.age > self.keeps
    }
}

/// Something on sale at a market.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Offer {
    pub ingredient: usize,
    pub qty: f64,
    pub price: f64,
    pub adulterated: bool,
    /// Brought by a `supply` command (another game's trade): kept across restocks.
    pub supplied: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct ShopStats {
    pub prepared: u32,
    pub doses: f64,
    pub dispensed: u32,
    pub cured: u32,
    pub harmed: u32,
    pub died: u32,
    pub fines: f64,
    pub inspections: u32,
    pub clean: u32,
    pub ceremonies: u32,
    pub gathered: f64,
    pub bought: f64,
    pub spent: f64,
    pub turned_away: u32,
    /// Remedies made by the book (a named recipe).
    pub by_the_book: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Shop {
    pub lots: Vec<Lot>,
    pub next_lot: u32,
    /// Per market.
    pub offers: Vec<Vec<Offer>>,
    /// Helpers sent out today.
    pub errands: u32,
    /// The last day whose morning has run.
    pub morning: u32,
    /// Guest kinds that came already (for `once`).
    pub came: Vec<bool>,
    /// The doors are shut: a trip or a ceremony takes the day.
    pub shut: bool,
    pub stats: ShopStats,
}

/// A fault an inspection finds.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Fault {
    pub lot: u32,
    pub item: String,
    /// `false`, `spoiled`, `unlocked`, `warm` (a cold lot out of cold storage), `exit` (a seat
    /// with its way out blocked) or a layer's name (`Dirt`: a cell above the inspection's limit).
    pub fault: String,
    pub fine: f64,
    /// Where (for faults of a place).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<[usize; 3]>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LotView {
    pub id: u32,
    /// `ingredient` or `product`.
    pub kind: String,
    /// The ingredient's id, or the product's name.
    pub item: String,
    pub name: String,
    pub qty: f64,
    pub age: u32,
    pub keeps: u32,
    pub spoiled: bool,
    pub from: String,
    pub day: u32,
    /// Known false (assayed); null when not known.
    pub false_known: Option<bool>,
    pub poison: bool,
    pub recipe: Option<String>,
    pub technique: Option<String>,
    pub quality: Vec<f64>,
    pub virtues: Vec<f64>,
    pub toxic: f64,
    pub potency: f64,
    pub price: f64,
    pub approved: bool,
    pub parts: Vec<(String, f64)>,
    /// A cold ingredient: whether cold storage holds it (null for others).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chilled: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct OfferView {
    pub ingredient: String,
    pub qty: f64,
    pub price: f64,
    pub supplied: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MarketView {
    pub id: String,
    pub open: bool,
    pub offers: Vec<OfferView>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SiteView {
    pub id: String,
    pub open: bool,
    /// What can be found there this season.
    pub finds: Vec<String>,
    /// A helper can go.
    pub helper: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ShopView {
    pub year: i32,
    pub season: String,
    pub season_name: String,
    /// Day of the season, from 1, and the season's length.
    pub season_day: u32,
    pub season_days: u32,
    pub time: f64,
    pub lots: Vec<LotView>,
    pub markets: Vec<MarketView>,
    pub sites: Vec<SiteView>,
    /// Poison lots, and how many the locked cupboards hold.
    pub poisons: u32,
    pub locks: u32,
    pub staff: Vec<(String, f64)>,
    pub errands: u32,
    pub stats: ShopStats,
    pub value: f64,
    /// Crew members (staff with `crew`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub crew: Vec<super::CrewView>,
    /// Today's occasions.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub occasions: Vec<String>,
    /// Cold storage: how much it holds, and how much of the cold stock is in it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chill: Option<(f64, f64)>,
}

/// What `prepare` would make, worked out without making it (the `preview` op).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Preview {
    pub name: String,
    pub recipe: Option<String>,
    pub quality: Vec<f64>,
    pub virtues: Vec<f64>,
    pub toxic: f64,
    pub potency: f64,
    pub doses: f64,
    pub price: f64,
    pub time: f64,
    /// Why it cannot be made now, if it cannot.
    pub problem: Option<String>,
}

fn round2(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}

/// How well a remedy answers an ailment (0..1): its qualities against the contrary of the
/// distemper, and its virtues against those wanted.
pub fn efficacy(c: &Craft, ailment: usize, quality: &[f64], virtues: &[f64], potency: f64) -> f64 {
    let a = &c.ailments[ailment];
    let mut err2 = 0.0;
    for (i, ax) in c.axes.iter().enumerate() {
        let d = (quality[i] + a.quality[i]) / ax.range;
        err2 += d * d;
    }
    let fit = if a.any {
        1.0
    } else {
        (1.0 - err2.sqrt()).max(0.0)
    };
    let vfit = if a.wants.is_empty() {
        1.0
    } else {
        let s: f64 = a
            .wants
            .iter()
            .map(|&(v, need)| {
                if need <= 0.0 {
                    1.0
                } else {
                    (virtues[v] / need).clamp(0.0, 1.0)
                }
            })
            .sum();
        s / a.wants.len() as f64
    };
    let cap = c.workshop.as_ref().map_or(1.25, |w| w.potency);
    round2((fit * (0.4 + 0.6 * vfit) * potency.min(cap)).clamp(0.0, 1.0))
}

impl Game {
    fn craft(&self) -> &Craft {
        &self.rs.craft
    }

    pub(super) fn shop_active(&self) -> bool {
        self.rs.craft.active()
    }

    /// The season (index), the year and the day of the season, for a day.
    pub fn date(&self, day: u32) -> (usize, i32, u32) {
        match &self.rs.craft.calendar {
            None => (0, 1, day),
            Some(k) => {
                let d = day.max(1) - 1;
                let n = k.seasons.len() as u32;
                let s = (d / k.days) % n;
                let y = k.year + (d / (k.days * n)) as i32;
                (s as usize, y, d % k.days + 1)
            }
        }
    }

    pub(super) fn season_now(&self) -> usize {
        self.date(self.day).0
    }

    pub(super) fn test_season(&self, list: &[usize]) -> bool {
        list.contains(&self.season_now())
    }

    pub(super) fn all_hold(&self, tests: &[Test]) -> bool {
        let e = self.entrance();
        tests.iter().all(|t| self.test(t, e))
    }

    fn work_time(&self) -> f64 {
        self.rs
            .craft
            .workshop
            .as_ref()
            .map_or(0.0, |w| self.global(w.time))
    }

    fn spend_time(&mut self, t: f64) -> Result<(), String> {
        let Some(w) = self.rs.craft.workshop.as_ref() else {
            return Ok(());
        };
        let g = w.time;
        if self.gb.accounts[0][g] + 1e-9 < t {
            return Err(format!(
                "not enough {}: {} needed, {} left",
                self.rs.rules.resources[g].id,
                round2(t),
                round2(self.gb.accounts[0][g])
            ));
        }
        self.gb.accounts[0][g] -= t;
        Ok(())
    }

    fn add_money(&mut self, v: f64) {
        let m = self.rs.inn.money;
        self.gb.accounts[0][m] += v;
    }

    fn add_reputation(&mut self, v: f64) {
        let r = self.rs.inn.reputation;
        self.gb.accounts[0][r] += v;
    }

    fn new_lot(&mut self, what: What, qty: f64, keeps: u32, adulterated: bool, from: &str) -> u32 {
        let id = self.shop.next_lot + 1;
        self.shop.next_lot = id;
        self.shop.lots.push(Lot {
            id,
            what,
            qty,
            age: 0,
            keeps,
            adulterated,
            assayed: false,
            from: from.to_string(),
            day: self.day,
        });
        id
    }

    /// Gathered or grown goods join a lot of the same thing from the same place (their ages
    /// averaged), or start one.
    pub(super) fn add_produce(&mut self, x: usize, qty: f64, from: &str) {
        if qty <= 0.0 {
            return;
        }
        if let Some(l) = self.shop.lots.iter_mut().find(|l| {
            l.what == What::Ingredient(x) && l.from == from && !l.adulterated && !l.spoiled()
        }) {
            let age = (f64::from(l.age) * l.qty / (l.qty + qty)).round() as u32;
            l.qty = round2(l.qty + qty);
            l.age = age;
            return;
        }
        let keeps = self.rs.craft.ingredients[x].keeps;
        self.new_lot(What::Ingredient(x), qty, keeps, false, from);
    }

    // ---------- the day ----------

    /// The start of the game, before the first morning.
    pub(super) fn shop_init(&mut self) {
        if !self.shop_active() {
            return;
        }
        self.shop.offers = vec![Vec::new(); self.rs.craft.markets.len()];
        self.shop.came = vec![false; self.rs.guests.len()];
    }

    /// Every morning (the first phase of a day): stock ages and spoils, the season turns, markets
    /// restock, gardens yield, staff are paid and the work time refilled, and inspectors may call.
    pub(super) fn morning(&mut self) {
        if !self.shop_active() || self.shop.morning >= self.day {
            return;
        }
        let first = self.shop.morning == 0;
        self.shop.morning = self.day;
        self.shop.errands = 0;
        if !first {
            let mut spoiled = Vec::new();
            let chilled = self.chilled_lots();
            for (i, l) in self.shop.lots.iter_mut().enumerate() {
                let was = l.spoiled();
                l.age += 1;
                if let What::Ingredient(x) = l.what {
                    if let (Some(extra), false) = (self.rs.craft.ingredients[x].cold, chilled[i]) {
                        l.age += extra;
                    }
                }
                if !was && l.spoiled() {
                    spoiled.push(l.id);
                }
            }
            for id in spoiled {
                let item = self.lot_item(id);
                self.events.push(Event::Spoiled { lot: id, item });
            }
        }
        let (season, year, sday) = self.date(self.day);
        if let Some(k) = &self.rs.craft.calendar {
            if sday == 1 {
                self.events.push(Event::Season {
                    season: k.seasons[season].0.clone(),
                    year,
                });
            }
        }
        for m in 0..self.rs.craft.markets.len() {
            let def = &self.rs.craft.markets[m];
            let due = if def.restock == 0 {
                sday == 1
            } else {
                (self.day - 1) % def.restock == 0
            };
            if due {
                self.restock(m);
            }
        }
        // Gardens.
        let mut grown: Vec<(usize, f64, String)> = Vec::new();
        for u in 0..self.unit_kind.len() {
            if !self.gb.units[u].alive {
                continue;
            }
            let k = &self.rs.units[self.unit_kind[u]];
            for (x, n, seasons) in &k.grows {
                if seasons.is_empty() || seasons.contains(&season) {
                    grown.push((*x, *n, k.id.clone()));
                }
            }
        }
        if !grown.is_empty() {
            let mut items: Vec<(String, f64)> = Vec::new();
            for (x, n, from) in grown {
                self.add_produce(x, n, &from);
                let id = self.rs.craft.ingredients[x].id.clone();
                match items.iter_mut().find(|(i, _)| *i == id) {
                    Some(e) => e.1 += n,
                    None => items.push((id, n)),
                }
            }
            self.events.push(Event::Harvest { items });
        }
        // Staff: wages, then the day's work time.
        let mut hours = 0.0;
        for s in 0..self.rs.craft.staff.len() {
            let def = self.rs.craft.staff[s].clone();
            if def.crew.is_some() {
                continue;
            }
            let mut n = self.global(def.global).max(0.0).round();
            while n > 0.0 && self.money() + 1e-9 < def.wage * n {
                n -= 1.0;
                self.events.push(Event::Staff {
                    staff: def.id.clone(),
                    count: n,
                    why: "unpaid".into(),
                    member: None,
                    name: None,
                });
            }
            self.gb.accounts[0][def.global] = n;
            self.add_money(-def.wage * n);
            hours += def.time * n;
        }
        hours += self.crew_morning();
        self.occasions_morning();
        if let Some(w) = self.rs.craft.workshop.clone() {
            self.gb.accounts[0][w.time] = w.hours + hours;
            if let Some(g) = w.year {
                self.gb.accounts[0][g] = f64::from(year);
            }
        }
        // Inspectors.
        for x in 0..self.rs.craft.inspections.len() {
            let (every, first) = (
                self.rs.craft.inspections[x].every,
                self.rs.craft.inspections[x].first,
            );
            let fixed = self.rs.craft.inspections[x].days.contains(&self.day);
            if fixed || (every > 0.0 && self.day >= first && self.rand() < 1.0 / every) {
                self.inspect(x, "visit", None);
            }
        }
    }

    fn restock(&mut self, m: usize) {
        let def = self.rs.craft.markets[m].clone();
        let season = self.season_now();
        self.shop.offers[m].retain(|o| o.supplied && o.qty > 0.0);
        for s in &def.sells {
            if !s.seasons.is_empty() && !s.seasons.contains(&season) {
                continue;
            }
            let mut price = s.price;
            if def.vary > 0.0 {
                price *= 1.0 + def.vary * (2.0 * self.rand() - 1.0);
            }
            let adulterated = def.false_share > 0.0 && self.rand() < def.false_share;
            self.shop.offers[m].push(Offer {
                ingredient: s.ingredient,
                qty: s.stock,
                price: round2(price.max(0.01)),
                adulterated,
                supplied: false,
            });
        }
    }

    /// Shuts the doors for `days` days: the open phases pass with nobody coming in.
    fn shut_for(&mut self, days: u32) {
        if days == 0 {
            return;
        }
        self.shop.shut = true;
        let mut left = days;
        while !self.over {
            self.next_phase();
            if self.phase == 0 {
                left -= 1;
                if left == 0 {
                    break;
                }
            }
        }
        self.shop.shut = false;
    }

    // ---------- commands ----------

    pub(super) fn cmd_buy(&mut self, market: &str, item: &str, qty: f64) -> Result<(), String> {
        let m = self
            .craft()
            .market(market)
            .ok_or_else(|| format!("there is no market {market:?}"))?;
        let x = self
            .craft()
            .ingredient(item)
            .ok_or_else(|| format!("there is no ingredient {item:?}"))?;
        if !self.all_hold(&self.rs.craft.markets[m].when.clone()) {
            return Err(format!("{} is not open", self.rs.craft.markets[m].name));
        }
        if qty.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) {
            return Err("buy at least one".into());
        }
        let o = self.shop.offers[m]
            .iter()
            .enumerate()
            .filter(|(_, o)| o.ingredient == x && o.qty + 1e-9 >= qty)
            .min_by(|a, b| a.1.price.total_cmp(&b.1.price))
            .map(|(i, _)| i)
            .ok_or_else(|| {
                format!(
                    "{} has not that much {}",
                    self.rs.craft.markets[m].name, self.rs.craft.ingredients[x].name
                )
            })?;
        let offer = self.shop.offers[m][o].clone();
        let cost = round2(offer.price * qty);
        self.pay(cost)?;
        self.shop.offers[m][o].qty = round2(offer.qty - qty);
        self.shop.stats.bought += qty;
        self.shop.stats.spent += cost;
        let keeps = self.rs.craft.ingredients[x].keeps;
        let id = self.rs.craft.markets[m].id.clone();
        let lot = self.new_lot(What::Ingredient(x), qty, keeps, offer.adulterated, &id);
        self.events.push(Event::Bought {
            market: id,
            item: item.to_string(),
            qty,
            cost,
            lot,
        });
        Ok(())
    }

    pub(super) fn cmd_supply(
        &mut self,
        market: &str,
        item: &str,
        qty: f64,
        price: f64,
        adulterated: bool,
    ) -> Result<(), String> {
        let m = self
            .craft()
            .market(market)
            .ok_or_else(|| format!("there is no market {market:?}"))?;
        let x = self
            .craft()
            .ingredient(item)
            .ok_or_else(|| format!("there is no ingredient {item:?}"))?;
        if qty.is_nan() || qty <= 0.0 || price.is_nan() || price < 0.0 {
            return Err("a supply needs a quantity above 0 and a price".into());
        }
        self.shop.offers[m].push(Offer {
            ingredient: x,
            qty,
            price: round2(price),
            adulterated,
            supplied: true,
        });
        Ok(())
    }

    pub(super) fn cmd_gather(&mut self, site: &str, helper: bool) -> Result<(), String> {
        let s = self
            .craft()
            .site(site)
            .ok_or_else(|| format!("there is no site {site:?}"))?;
        let def = self.rs.craft.sites[s].clone();
        if !self.rs.phases[self.phase].build {
            return Err("trips start in the morning".into());
        }
        if !self.all_hold(&def.when) {
            return Err(format!("{} cannot be reached now", def.name));
        }
        let share = if helper {
            let (g, k) = def
                .helper
                .ok_or_else(|| format!("only you can go to {}", def.name))?;
            if f64::from(self.shop.errands) + 1.0 > self.global(g) + 1e-9 {
                return Err(format!("no {} free to send", self.rs.rules.resources[g].id));
            }
            k
        } else {
            1.0
        };
        self.pay(def.cost)?;
        self.shop.stats.spent += def.cost;
        let season = self.season_now();
        let mut items = Vec::new();
        for f in &def.finds {
            if !f.seasons.is_empty() && !f.seasons.contains(&season) {
                continue;
            }
            let n = (self.between(f.min, f.max) * share * f64::from(def.days)).round();
            if n > 0.0 {
                items.push((f.ingredient, n));
            }
        }
        for &(x, n) in &items {
            self.add_produce(x, n, &def.id);
            self.shop.stats.gathered += n;
        }
        self.events.push(Event::Gathered {
            site: def.id.clone(),
            helper,
            items: items
                .iter()
                .map(|&(x, n)| (self.rs.craft.ingredients[x].id.clone(), n))
                .collect(),
        });
        if helper {
            self.shop.errands += 1;
        } else {
            self.shut_for(def.days);
        }
        Ok(())
    }

    pub(super) fn cmd_hire(
        &mut self,
        staff: &str,
        hire: bool,
        member: Option<u32>,
    ) -> Result<(), String> {
        let s = self
            .craft()
            .staff_kind(staff)
            .ok_or_else(|| format!("there is no staff {staff:?}"))?;
        let def = self.rs.craft.staff[s].clone();
        if def.crew.is_some() {
            return self.crew_hire(s, hire, member);
        }
        let n = self.global(def.global).max(0.0).round();
        if hire {
            if !self.all_hold(&def.when) {
                return Err(format!("no {} will come yet", def.name));
            }
            if n + 1.0 > f64::from(def.max) {
                return Err(format!("{} is as many as the shop can keep", def.max));
            }
            self.pay(def.cost)?;
            self.gb.accounts[0][def.global] = n + 1.0;
            if let Some(w) = &self.rs.craft.workshop {
                // The new hand starts at once.
                let g = w.time;
                self.gb.accounts[0][g] += def.time;
            }
        } else {
            if n < 1.0 {
                return Err(format!("there is no {} to let go", def.name));
            }
            self.gb.accounts[0][def.global] = n - 1.0;
        }
        self.events.push(Event::Staff {
            staff: def.id,
            count: self.global(def.global),
            why: if hire { "hired" } else { "dismissed" }.into(),
            member: None,
            name: None,
        });
        Ok(())
    }

    fn lot_index(&self, lot: u32) -> Result<usize, String> {
        self.shop
            .lots
            .iter()
            .position(|l| l.id == lot)
            .ok_or_else(|| format!("there is no lot {lot}"))
    }

    fn lot_item(&self, lot: u32) -> String {
        self.shop
            .lots
            .iter()
            .find(|l| l.id == lot)
            .map(|l| match &l.what {
                What::Ingredient(x) => self.rs.craft.ingredients[*x].id.clone(),
                What::Product(p) => p.name.clone(),
            })
            .unwrap_or_default()
    }

    pub(super) fn cmd_discard(&mut self, lot: u32) -> Result<(), String> {
        let i = self.lot_index(lot)?;
        self.shop.lots.remove(i);
        Ok(())
    }

    pub(super) fn cmd_assay(&mut self, lot: u32) -> Result<(), String> {
        let i = self.lot_index(lot)?;
        if self.shop.lots[i].assayed {
            return Err("that lot is assayed already".into());
        }
        let t = self.rs.craft.workshop.as_ref().map_or(0.0, |w| w.assay);
        self.spend_time(t)?;
        self.shop.lots[i].assayed = true;
        let item = self.lot_item(lot);
        self.events.push(Event::Assayed {
            lot,
            item,
            adulterated: self.shop.lots[i].adulterated,
        });
        Ok(())
    }

    /// The best unit (its strength) of those a technique needs, if any stands.
    fn equipment(&self, t: usize) -> Option<f64> {
        let def = &self.rs.craft.techniques[t];
        if def.at.is_empty() {
            return Some(1.0);
        }
        let mut best: Option<f64> = None;
        for u in 0..self.unit_kind.len() {
            if !self.gb.units[u].alive {
                continue;
            }
            for &(k, s) in &def.at {
                if self.unit_kind[u] == k && best.map_or(true, |b| s > b) {
                    best = Some(s);
                }
            }
        }
        best
    }

    /// The recipe these parts make with this technique, if any (each part's share within the
    /// recipe's tolerance, and nothing missing or extra).
    pub fn match_recipe(&self, technique: usize, parts: &[(usize, f64)]) -> Option<usize> {
        let total: f64 = parts.iter().map(|p| p.1).sum();
        if total <= 0.0 {
            return None;
        }
        self.rs.craft.recipes.iter().position(|r| {
            if r.technique != technique || r.parts.len() != parts.len() {
                return false;
            }
            let rt: f64 = r.parts.iter().map(|p| p.1).sum();
            r.parts.iter().all(|&(x, n)| {
                parts.iter().any(|&(y, m)| {
                    let (want, got) = (n / rt, m / total);
                    y == x && (got - want).abs() <= want * r.tolerance + 1e-9
                })
            })
        })
    }

    /// Works out a preparation: what it would be, or why it cannot be made now.
    pub fn preview(&self, technique: &str, parts: &[(String, f64)]) -> Result<Preview, String> {
        let c = &self.rs.craft;
        let t = c
            .technique(technique)
            .ok_or_else(|| format!("there is no technique {technique:?}"))?;
        let def = &c.techniques[t];
        let mut list: Vec<(usize, f64)> = Vec::new();
        for (id, n) in parts {
            let x = c
                .ingredient(id)
                .ok_or_else(|| format!("there is no ingredient {id:?}"))?;
            if *n <= 0.0 {
                continue;
            }
            match list.iter_mut().find(|(y, _)| *y == x) {
                Some(e) => e.1 += n,
                None => list.push((x, *n)),
            }
        }
        let total: f64 = list.iter().map(|p| p.1).sum();
        if total <= 0.0 {
            return Err("put something in it".into());
        }
        let mut problem = None;
        if total + 1e-9 < def.min {
            problem = Some(format!("{} takes at least {} parts", def.name, def.min));
        }
        if let Some((any, share)) = &def.needs {
            let have: f64 = list
                .iter()
                .filter(|(x, _)| any.contains(x))
                .map(|p| p.1)
                .sum();
            if have / total + 1e-9 < *share {
                let names: Vec<_> = any.iter().map(|&i| c.ingredients[i].name.clone()).collect();
                problem = Some(format!(
                    "{} needs at least {}% of {}",
                    def.name,
                    (share * 100.0).round(),
                    names.join(" or ")
                ));
            }
        }
        let equip = self.equipment(t);
        if equip.is_none() {
            let names: Vec<_> = def
                .at
                .iter()
                .map(|&(u, _)| self.rs.units[u].name.clone())
                .collect();
            problem = Some(format!("{} needs {}", def.name, names.join(" or ")));
        }
        if !self.all_hold(&def.when) {
            problem = Some(format!("{} cannot be done now", def.name));
        }
        for &(x, n) in &list {
            let have: f64 = self
                .shop
                .lots
                .iter()
                .filter(|l| l.what == What::Ingredient(x))
                .map(|l| l.qty)
                .sum();
            if have + 1e-9 < n {
                problem = Some(format!(
                    "not enough {}: {} needed, {} in stock",
                    c.ingredients[x].name, n, have
                ));
            }
        }
        if self.work_time() + 1e-9 < def.time {
            problem = Some("not enough time left today".into());
        }
        let recipe = self.match_recipe(t, &list);
        if let Some(r) = recipe {
            if !self.all_hold(&c.recipes[r].when) {
                problem = Some(format!("{} cannot be made yet", c.recipes[r].name));
            }
        }
        let (quality, virtues, toxic, potency, price) =
            self.mixture(t, &list, recipe, equip.unwrap_or(1.0), 0.0, 0.0);
        let doses = (total * def.yields).floor().max(1.0);
        Ok(Preview {
            name: recipe.map_or_else(|| def.form.clone(), |r| c.recipes[r].name.clone()),
            recipe: recipe.map(|r| c.recipes[r].id.clone()),
            quality,
            virtues,
            toxic,
            potency,
            doses,
            price,
            time: def.time,
            problem,
        })
    }

    /// Qualities, virtues, toxicity per dose, potency and price per dose of a mixture.
    #[allow(clippy::type_complexity)]
    fn mixture(
        &self,
        t: usize,
        parts: &[(usize, f64)],
        recipe: Option<usize>,
        equip: f64,
        false_share: f64,
        spoiled_share: f64,
    ) -> (Vec<f64>, Vec<f64>, f64, f64, f64) {
        let c = &self.rs.craft;
        let def = &c.techniques[t];
        let total: f64 = parts.iter().map(|p| p.1).sum();
        let mut q = vec![0.0; c.axes.len()];
        let mut v = vec![0.0; c.virtues.len()];
        let (mut tox, mut cost) = (0.0, 0.0);
        // The vehicle (the technique's `needs`: honey, sugar, wax) carries the remedy: it dilutes
        // its toxicity, but its qualities and virtues are those of the active parts.
        let vehicle = |x: usize| def.needs.as_ref().is_some_and(|(l, _)| l.contains(&x));
        let mut active: f64 = parts.iter().filter(|p| !vehicle(p.0)).map(|p| p.1).sum();
        let all = active <= 0.0;
        if all {
            active = total;
        }
        for &(x, n) in parts {
            let ing: &IngredientDef = &c.ingredients[x];
            let w = n / total;
            if all || !vehicle(x) {
                for (a, val) in ing.quality.iter().enumerate() {
                    q[a] += val * n / active;
                }
                for (i, val) in ing.virtues.iter().enumerate() {
                    v[i] += val * n / active;
                }
            }
            tox += ing.toxic * w;
            cost += ing.price * n;
        }
        for &(a, by) in &def.shift {
            q[a] += by;
        }
        for (a, ax) in c.axes.iter().enumerate() {
            q[a] = round2(q[a].clamp(-ax.range, ax.range));
        }
        let bonus = recipe.map_or(1.0, |r| c.recipes[r].bonus);
        for x in &mut v {
            *x = round2(*x * bonus);
        }
        let potency = round2(
            def.strength * equip * bonus * (1.0 - 0.6 * false_share) * (1.0 - 0.5 * spoiled_share),
        );
        let doses = (total * def.yields).floor().max(1.0);
        let markup = c.workshop.as_ref().map_or(2.0, |w| w.markup);
        let price = match recipe.map(|r| c.recipes[r].price) {
            Some(p) if p > 0.0 => p,
            _ => round2((cost / doses * markup).max(0.1)),
        };
        (q, v, round2(tox * def.toxic), potency, price)
    }

    pub(super) fn cmd_prepare(
        &mut self,
        technique: &str,
        parts: &[(String, f64)],
        recipe: Option<&str>,
    ) -> Result<(), String> {
        let p = self.preview(technique, parts)?;
        if let Some(why) = p.problem {
            return Err(why);
        }
        if let Some(want) = recipe.filter(|r| !r.is_empty()) {
            if p.recipe.as_deref() != Some(want) {
                let name = self
                    .craft()
                    .recipe(want)
                    .map_or(want.to_string(), |r| self.rs.craft.recipes[r].name.clone());
                return Err(format!("these parts do not make {name} as it is written"));
            }
        }
        let c = &self.rs.craft;
        let t = c.technique(technique).unwrap();
        let mut list: Vec<(usize, f64)> = Vec::new();
        for (id, n) in parts {
            let x = c.ingredient(id).unwrap();
            if *n <= 0.0 {
                continue;
            }
            match list.iter_mut().find(|(y, _)| *y == x) {
                Some(e) => e.1 += n,
                None => list.push((x, *n)),
            }
        }
        let r = p.recipe.as_deref().and_then(|id| c.recipe(id));
        let public = r.and_then(|r| c.recipes[r].public);
        let def = c.techniques[t].clone();
        self.spend_time(def.time)?;
        // Take the parts from stock: sound lots first, the oldest first.
        let (mut false_qty, mut spoiled_qty, mut used) = (0.0, 0.0, Vec::new());
        for &(x, n) in &list {
            let mut need = n;
            let mut order: Vec<usize> = (0..self.shop.lots.len())
                .filter(|&i| self.shop.lots[i].what == What::Ingredient(x))
                .collect();
            order.sort_by_key(|&i| {
                let l = &self.shop.lots[i];
                (l.spoiled(), std::cmp::Reverse(l.age), l.id)
            });
            for i in order {
                if need <= 1e-9 {
                    break;
                }
                let l = &mut self.shop.lots[i];
                let take = need.min(l.qty);
                l.qty = round2(l.qty - take);
                need -= take;
                if l.adulterated {
                    false_qty += take;
                }
                if l.spoiled() {
                    spoiled_qty += take;
                }
                used.push((l.id, l.adulterated, l.spoiled(), x));
            }
        }
        self.shop.lots.retain(|l| l.qty > 1e-9);
        let total: f64 = list.iter().map(|p| p.1).sum();
        let (fs, ss) = (false_qty / total, spoiled_qty / total);
        let equip = self.equipment(t).unwrap_or(1.0);
        let (quality, virtues, toxic, potency, price) = self.mixture(t, &list, r, equip, fs, ss);
        let mut approved = false;
        if let Some((x, days)) = public {
            // A public preparation: the inspectors look at every lot that went in.
            let def_x = self.rs.craft.inspections[x].clone();
            let mut faults = Vec::new();
            for &(id, adulterated, spoiled, ing) in &used {
                let item = self.rs.craft.ingredients[ing].id.clone();
                if adulterated && self.rand() < def_x.detect {
                    faults.push(Fault {
                        lot: id,
                        item: item.clone(),
                        fault: "false".into(),
                        fine: def_x.fine_false,
                        at: None,
                    });
                }
                if spoiled {
                    faults.push(Fault {
                        lot: id,
                        item,
                        fault: "spoiled".into(),
                        fine: def_x.fine_spoiled,
                        at: None,
                    });
                }
            }
            let fine: f64 = faults.iter().map(|f| f.fine).sum::<f64>() + 0.0;
            let ok = faults.is_empty();
            let rep = if ok {
                def_x.praise * 3.0
            } else {
                -def_x.shame * faults.len() as f64
            };
            self.add_money(-fine);
            self.add_reputation(rep);
            self.shop.stats.fines += fine;
            self.shop.stats.ceremonies += 1;
            self.events.push(Event::Ceremony {
                inspection: def_x.id.clone(),
                recipe: self.rs.craft.recipes[r.unwrap()].id.clone(),
                ok,
                faults,
                fine,
                reputation: rep,
            });
            if !ok {
                // The batch is condemned: the parts are lost.
                self.shut_for(days);
                return Ok(());
            }
            approved = true;
        }
        let doses = (total * def.yields).floor().max(1.0);
        let keeps = def.keeps;
        let name = p.name.clone();
        let lot = self.new_lot(
            What::Product(Box::new(Product {
                name: name.clone(),
                recipe: r,
                technique: t,
                quality: quality.clone(),
                virtues,
                toxic,
                potency,
                price,
                approved,
                parts: list.clone(),
            })),
            doses,
            keeps,
            fs > 0.25,
            "workshop",
        );
        self.shop.stats.prepared += 1;
        self.shop.stats.doses += doses;
        if r.is_some() {
            self.shop.stats.by_the_book += 1;
        }
        self.events.push(Event::Prepared {
            lot,
            name,
            recipe: p.recipe.clone(),
            doses,
            quality,
            toxic,
            potency,
        });
        if let Some((_, days)) = public {
            self.shut_for(days);
        }
        Ok(())
    }

    /// A dose's qualities, virtues, toxicity, potency, price and recipe, from a lot.
    #[allow(clippy::type_complexity)]
    fn dose(&self, l: &Lot) -> (Vec<f64>, Vec<f64>, f64, f64, f64, Option<usize>, String) {
        let c = &self.rs.craft;
        match &l.what {
            What::Ingredient(x) => {
                let ing = &c.ingredients[*x];
                let w = c.workshop.as_ref();
                let simple = w.map_or(0.8, |w| w.simple) * if l.adulterated { 0.4 } else { 1.0 };
                let markup = w.map_or(2.0, |w| w.markup);
                (
                    ing.quality.clone(),
                    ing.virtues.clone(),
                    ing.toxic,
                    simple * if l.spoiled() { 0.5 } else { 1.0 },
                    round2((ing.price * markup).max(0.1)),
                    None,
                    ing.name.clone(),
                )
            }
            What::Product(p) => (
                p.quality.clone(),
                p.virtues.clone(),
                p.toxic,
                p.potency * if l.spoiled() { 0.5 } else { 1.0 },
                p.price,
                p.recipe,
                p.name.clone(),
            ),
        }
    }

    /// How well a lot would answer a guest's ailment, and the harm it would do them.
    pub fn assess(&self, guest: u32, lot: u32) -> Result<(f64, f64), String> {
        let g = self
            .guests
            .iter()
            .find(|g| g.id == guest)
            .ok_or("there is no such guest")?;
        let a = g.ailment.ok_or("that guest has no ailment")?;
        let l = &self.shop.lots[self.lot_index(lot)?];
        let (q, v, tox, pot, _, _, _) = self.dose(l);
        let eff = efficacy(&self.rs.craft, a, &q, &v, pot);
        let tox = tox * if l.spoiled() { 1.25 } else { 1.0 };
        let tol = self.rs.guests[g.kind].tolerance;
        Ok((eff, round2((tox - tol).max(0.0))))
    }

    pub(super) fn cmd_dispense(
        &mut self,
        guest: u32,
        lot: u32,
        price: Option<f64>,
    ) -> Result<(), String> {
        let gi = self
            .guests
            .iter()
            .position(|g| g.id == guest)
            .ok_or("there is no such guest")?;
        let a = self.guests[gi]
            .ailment
            .ok_or("that guest has not come for a remedy")?;
        let li = self.lot_index(lot)?;
        if self.shop.lots[li].qty < 1.0 - 1e-9 {
            return Err("there is not a whole dose left".into());
        }
        let l = self.shop.lots[li].clone();
        let (q, v, tox, pot, base, recipe, name) = self.dose(&l);
        let price = round2(price.unwrap_or(base).max(0.0));
        if price > self.guests[gi].purse + 1e-9 {
            return Err(format!(
                "they cannot pay {price}: they have {}",
                self.guests[gi].purse
            ));
        }
        let w = self.rs.craft.workshop.clone().expect("checked at load");
        let mut eff = efficacy(&self.rs.craft, a, &q, &v, pot);
        let asks = self.guests[gi].asks;
        let mut mood = 0.2 + 0.8 * eff;
        let prescribed = asks.map(|r| recipe == Some(r));
        match prescribed {
            Some(true) => {
                eff = eff.max(0.75);
                mood = (0.3 + 0.7 * eff).max(mood);
            }
            Some(false) => mood -= 0.25,
            None => {}
        }
        if price == 0.0 {
            mood += 0.1;
        }
        let tox = tox * if l.spoiled() { 1.25 } else { 1.0 };
        let tol = self.rs.guests[self.guests[gi].kind].tolerance;
        let harm = round2((tox - tol).max(0.0));
        let died = harm >= w.lethal;
        if harm > 0.0 {
            mood = 0.0;
            eff = 0.0;
            self.add_reputation(-(harm * w.harm + if died { w.death } else { 0.0 }));
            self.shop.stats.harmed += 1;
            if died {
                self.shop.stats.died += 1;
            }
        }
        // Pay and take the dose.
        self.guests[gi].purse -= price;
        self.add_money(price);
        self.stats.earned += price;
        self.stats.served += 1;
        self.feed(crate::script::FeedEvent::Served, 1.0);
        self.feed(crate::script::FeedEvent::Earned, price);
        self.shop.lots[li].qty = round2(l.qty - 1.0);
        if self.shop.lots[li].qty <= 1e-9 {
            self.shop.lots.remove(li);
        }
        self.shop.stats.dispensed += 1;
        let cured = harm == 0.0 && eff >= w.cured;
        if cured {
            self.shop.stats.cured += 1;
        }
        self.guests[gi].mood = mood.clamp(0.0, 1.0);
        self.events.push(Event::Dispense {
            guest,
            lot,
            name,
            efficacy: round2(eff),
            price,
            harm,
            died,
            cured,
            prescribed,
        });
        let why = if died {
            "died"
        } else if harm > 0.0 {
            "harmed"
        } else if cured {
            "cured"
        } else {
            "not helped"
        };
        self.leave(gi, why, true);
        if harm > 0.0 {
            if let Some(x) = w.inquiry {
                self.inspect(x, if died { "death" } else { "harm" }, None);
            }
        }
        Ok(())
    }

    /// An inspection: false and spoiled lots are taken and fined, poisons beyond what the locked
    /// cupboards hold are fined, and a clean shop is praised.
    pub(super) fn inspect(&mut self, x: usize, why: &str, only: Option<&[u32]>) {
        let def = self.rs.craft.inspections[x].clone();
        let mut faults = Vec::new();
        let mut taken = Vec::new();
        for i in 0..self.shop.lots.len() {
            let l = self.shop.lots[i].clone();
            if only.is_some_and(|o| !o.contains(&l.id)) {
                continue;
            }
            let item = self.lot_item(l.id);
            if l.adulterated && self.rand() < def.detect {
                faults.push(Fault {
                    lot: l.id,
                    item,
                    fault: "false".into(),
                    fine: def.fine_false,
                    at: None,
                });
                taken.push(l.id);
            } else if l.spoiled() && l.age > l.keeps + 1 {
                faults.push(Fault {
                    lot: l.id,
                    item,
                    fault: "spoiled".into(),
                    fine: def.fine_spoiled,
                    at: None,
                });
                taken.push(l.id);
            }
        }
        self.shop.lots.retain(|l| !taken.contains(&l.id));
        let (poisons, locks) = self.poison_count();
        if poisons > locks {
            let open: Vec<(u32, String)> = self
                .shop
                .lots
                .iter()
                .filter(|l| self.is_poison(l))
                .skip(locks as usize)
                .map(|l| (l.id, self.lot_item(l.id)))
                .collect();
            for (lot, item) in open {
                faults.push(Fault {
                    lot,
                    item,
                    fault: "unlocked".into(),
                    fine: def.fine_unlocked,
                    at: None,
                });
            }
        }
        if only.is_none() {
            faults.extend(self.place_faults(x));
        }
        let fine: f64 = faults.iter().map(|f| f.fine).sum::<f64>() + 0.0;
        let rep = if faults.is_empty() {
            def.praise
        } else {
            -def.shame * faults.len() as f64
        };
        self.add_money(-fine);
        self.add_reputation(rep);
        self.shop.stats.fines += fine;
        self.shop.stats.inspections += 1;
        if faults.is_empty() {
            self.shop.stats.clean += 1;
        }
        self.events.push(Event::Inspection {
            inspection: def.id,
            why: why.to_string(),
            faults,
            fine,
            reputation: rep,
        });
    }

    fn is_poison(&self, l: &Lot) -> bool {
        matches!(l.what, What::Ingredient(x) if self.rs.craft.ingredients[x].poison)
    }

    /// Poison lots in stock, and how many the locked cupboards hold.
    fn poison_count(&self) -> (u32, u32) {
        let poisons = self.shop.lots.iter().filter(|l| self.is_poison(l)).count() as u32;
        let locks = (0..self.unit_kind.len())
            .filter(|&u| self.gb.units[u].alive)
            .map(|u| self.rs.units[self.unit_kind[u]].locks)
            .sum();
        (poisons, locks)
    }

    // ---------- guests ----------

    /// Whether a guest kind may come now: not a `once` guest who came already, and with at least
    /// one of its ailments possible (if it has any).
    pub(super) fn may_come(&self, k: usize) -> bool {
        let def = &self.rs.guests[k];
        if def.once && self.shop.came.get(k).copied().unwrap_or(false) {
            return false;
        }
        def.ailments.is_empty()
            || def
                .ailments
                .iter()
                .any(|&(a, w)| self.ailment_weight(a, w) > 0.0)
    }

    fn ailment_weight(&self, a: usize, w: f64) -> f64 {
        let def = &self.rs.craft.ailments[a];
        if !self.all_hold(&def.when) {
            return 0.0;
        }
        let season = self.season_now();
        let k = if def.seasons.is_empty() {
            def.weight
        } else {
            def.seasons
                .iter()
                .find(|(s, _)| *s == season)
                .map_or(0.0, |(_, v)| *v)
        };
        w * k
    }

    /// A newly arrived guest's ailment and prescription (only for guests with ailments).
    pub(super) fn on_arrival(&mut self, g: &mut Guest) {
        let def = self.rs.guests[g.kind].clone();
        if let Some(c) = self.shop.came.get_mut(g.kind) {
            *c = true;
        }
        if def.ailments.is_empty() {
            return;
        }
        let weights: Vec<(usize, f64)> = def
            .ailments
            .iter()
            .map(|&(a, w)| (a, self.ailment_weight(a, w)))
            .filter(|(_, w)| *w > 0.0)
            .collect();
        let total: f64 = weights.iter().map(|p| p.1).sum();
        let mut pick = self.rand() * total;
        let mut a = weights[weights.len() - 1].0;
        for &(x, w) in &weights {
            pick -= w;
            if pick < 0.0 {
                a = x;
                break;
            }
        }
        g.ailment = Some(a);
        if def.prescription > 0.0 {
            let written: Vec<usize> = (0..self.rs.craft.recipes.len())
                .filter(|&r| {
                    let rd = &self.rs.craft.recipes[r];
                    rd.cures.contains(&a) && self.all_hold(&rd.when)
                })
                .collect();
            if !written.is_empty() && self.rand() < def.prescription {
                let i = ((self.rand() * written.len() as f64) as usize).min(written.len() - 1);
                g.asks = Some(written[i]);
            }
        }
    }

    // ---------- the view ----------

    pub(super) fn shop_view(&self) -> Option<ShopView> {
        if !self.shop_active() {
            return None;
        }
        let c = &self.rs.craft;
        let (season, year, sday) = self.date(self.day);
        let (sid, sname, sdays) = match &c.calendar {
            Some(k) => (
                k.seasons[season].0.clone(),
                k.seasons[season].1.clone(),
                k.days,
            ),
            None => (String::new(), String::new(), 0),
        };
        let chilled = self.chilled_lots();
        let lots = self
            .shop
            .lots
            .iter()
            .enumerate()
            .map(|(li, l)| {
                let (q, v, tox, pot, price, recipe, name) = self.dose(l);
                let (kind, item, technique, approved, parts) = match &l.what {
                    What::Ingredient(x) => (
                        "ingredient",
                        c.ingredients[*x].id.clone(),
                        None,
                        false,
                        Vec::new(),
                    ),
                    What::Product(p) => (
                        "product",
                        p.name.clone(),
                        Some(c.techniques[p.technique].id.clone()),
                        p.approved,
                        p.parts
                            .iter()
                            .map(|&(x, n)| (c.ingredients[x].id.clone(), n))
                            .collect(),
                    ),
                };
                LotView {
                    id: l.id,
                    kind: kind.into(),
                    item,
                    name,
                    qty: l.qty,
                    age: l.age,
                    keeps: l.keeps,
                    spoiled: l.spoiled(),
                    from: l.from.clone(),
                    day: l.day,
                    false_known: l.assayed.then_some(l.adulterated),
                    poison: self.is_poison(l),
                    recipe: recipe.map(|r| c.recipes[r].id.clone()),
                    technique,
                    quality: q,
                    virtues: v,
                    toxic: tox,
                    potency: pot,
                    price,
                    approved,
                    parts,
                    chilled: match &l.what {
                        What::Ingredient(x) if c.ingredients[*x].cold.is_some() => {
                            Some(chilled[li])
                        }
                        _ => None,
                    },
                }
            })
            .collect();
        let markets = c
            .markets
            .iter()
            .enumerate()
            .map(|(m, def)| MarketView {
                id: def.id.clone(),
                open: self.all_hold(&def.when),
                offers: self.shop.offers[m]
                    .iter()
                    .filter(|o| o.qty > 0.0)
                    .map(|o| OfferView {
                        ingredient: c.ingredients[o.ingredient].id.clone(),
                        qty: o.qty,
                        price: o.price,
                        supplied: o.supplied,
                    })
                    .collect(),
            })
            .collect();
        let sites = c
            .sites
            .iter()
            .map(|s| SiteView {
                id: s.id.clone(),
                open: self.all_hold(&s.when),
                finds: s
                    .finds
                    .iter()
                    .filter(|f| f.seasons.is_empty() || f.seasons.contains(&season))
                    .map(|f| c.ingredients[f.ingredient].id.clone())
                    .collect(),
                helper: s.helper.is_some_and(|(g, _)| {
                    f64::from(self.shop.errands) + 1.0 <= self.global(g) + 1e-9
                }),
            })
            .collect();
        let (poisons, locks) = self.poison_count();
        let value = round2(
            self.shop
                .lots
                .iter()
                .filter(|l| !l.spoiled())
                .map(|l| l.qty * self.dose(l).4)
                .sum::<f64>(),
        );
        Some(ShopView {
            year,
            season: sid,
            season_name: sname,
            season_day: sday,
            season_days: sdays,
            time: round2(self.work_time()),
            lots,
            markets,
            sites,
            poisons,
            locks,
            staff: c
                .staff
                .iter()
                .map(|s| (s.id.clone(), self.global(s.global)))
                .collect(),
            errands: self.shop.errands,
            stats: self.shop.stats.clone(),
            value,
            crew: self.crew_view(),
            occasions: self
                .ty
                .today
                .iter()
                .map(|&o| c.occasions[o].id.clone())
                .collect(),
            chill: self.chill_view(),
        })
    }
}
