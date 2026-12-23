//! Running a business: the menu and its prices, staff as people (crew) with skills, tiredness and
//! shifts, stock bridged to GlassBox globals, cold storage, rent, occasions, moving furniture, and
//! the forecast that tells a player what a placement would do before it is made.
//!
//! Nothing here changes a ruleset that does not use these lines: no menus, no crew, no `global`
//! on an ingredient, no occasions, no upkeep, no forecast unless asked for.

use serde::Serialize;

use super::crewwork::Task;
use super::workshop::What;
use super::{CellView, Command, Event, Game};
use crate::script::{ScoreTerm, Total};
use crate::Fault;

/// One crew member.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Member {
    pub id: u32,
    pub staff: usize,
    pub name: String,
    /// 1 to 5.
    pub skill: u32,
    /// 0 to 100.
    pub tired: f64,
    /// On tonight's shift.
    pub on: bool,
    /// Worked last night (rests less this morning).
    pub worked: bool,
    /// There from the start (the owner): cannot be let go.
    pub fixed: bool,
    /// What they are doing tonight (crewwork.rs: the view's picture, never the rules').
    pub task: Task,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Ty {
    /// Per service: on the menu, and its price.
    pub menu: Vec<(bool, f64)>,
    pub crew: Vec<Member>,
    pub next_member: u32,
    /// Today's occasions, and the chance of a guest times this.
    pub today: Vec<usize>,
    pub arrive: f64,
    /// Per ingredient: its global as last set (the stock bridge).
    pub seen: Vec<f64>,
    /// This tick's services (guest id, unit, service) and the seat units served guests left: what
    /// the crew's tasks are read from (crewwork.rs).
    pub served: Vec<(u32, usize, usize)>,
    pub left: Vec<usize>,
    /// Per unit: 1 + the tick someone last worked at it tonight (0: nobody yet).
    pub attended: Vec<u32>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MenuView {
    pub service: String,
    pub on: bool,
    pub price: f64,
    /// The price written in the ruleset.
    pub base: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CrewView {
    pub id: u32,
    pub staff: String,
    pub name: String,
    pub skill: u32,
    pub tired: f64,
    pub on: bool,
    pub fixed: bool,
    /// What training them a level costs (null at the top level).
    pub train: Option<f64>,
}

/// The shop as it would be, its layers settled (`Game::forecast`).
#[derive(Clone, Debug, Serialize)]
pub struct Forecast {
    pub layers: Vec<String>,
    /// Every dug cell with its layers after settling.
    pub cells: Vec<CellView>,
    pub seats: u32,
    /// Guests a night: who would come, how many the seats can take, and how many would be served.
    pub visitors: f64,
    pub capacity: f64,
    pub served: f64,
    /// What a guest spends, on average, and the night's takings.
    pub spend: f64,
    pub income: f64,
    /// Mean mood the combos give at the seats (negative: cramped, too hot...).
    pub comfort: f64,
    /// Per combo that holds: how many units have it.
    pub combos: Vec<(String, u32)>,
    /// Every unit with the combos that hold for it.
    pub units: Vec<ForecastUnit>,
    /// The ruleset's `score` blocks: id, total, and each term.
    pub scores: Vec<ScoreView>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ForecastUnit {
    pub x: usize,
    pub y: usize,
    pub z: usize,
    pub unit: String,
    pub combos: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ScoreView {
    pub id: String,
    pub name: String,
    pub total: f64,
    pub terms: Vec<(String, f64)>,
}

fn round2(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}

/// Ticks a forecast runs the layers for.
const SETTLE: u32 = 30;

impl Game {
    pub(super) fn ty_init(&mut self) {
        self.ty.menu = self
            .rs
            .services
            .iter()
            .map(|s| (s.menu.map_or(true, |(_, on)| on), s.price))
            .collect();
        for s in &self.rs.services {
            if let Some((g, on)) = s.menu {
                self.gb.accounts[0][g] = if on { 1.0 } else { 0.0 };
            }
        }
        self.ty.arrive = 1.0;
        self.ty.seen = vec![0.0; self.rs.craft.ingredients.len()];
        for s in 0..self.rs.craft.staff.len() {
            let Some(c) = self.rs.craft.staff[s].crew.clone() else {
                continue;
            };
            for _ in 0..c.start {
                let name = self.member_name(s);
                self.ty.next_member += 1;
                self.ty.crew.push(Member {
                    id: self.ty.next_member,
                    staff: s,
                    name,
                    skill: c.skill.1,
                    tired: 0.0,
                    on: true,
                    worked: false,
                    fixed: true,
                    task: Task::default(),
                });
            }
        }
        self.crew_count();
        self.ty_sync();
    }

    // ---------- the menu ----------

    /// A service's price before the incremental layer and combos: the player's, or the ruleset's.
    pub(super) fn base_price(&self, s: usize) -> f64 {
        self.ty
            .menu
            .get(s)
            .map_or(self.rs.services[s].price, |m| m.1)
    }

    pub(super) fn on_menu(&self, s: usize) -> bool {
        self.ty.menu.get(s).map_or(true, |m| m.0)
    }

    /// How a guest feels about the price paid: cheaper than written pleases, dearer displeases,
    /// less so where the inn's `pricing ease` layer is high.
    pub(super) fn price_mood(&self, u: usize, s: usize) -> f64 {
        let k = self.rs.inn.pricing;
        let base = self.rs.services[s].price;
        if k == 0.0 || base <= 0.0 {
            return 0.0;
        }
        let mut d = k * (base - self.base_price(s)) / base;
        if d < 0.0 {
            if let Some((m, per)) = self.rs.inn.pricing_ease {
                let v = self.gb.maps[m][self.place[self.unit_cell[u]]].max(0.0);
                d /= 1.0 + per * v;
            }
        }
        d.clamp(-0.25, 0.25)
    }

    pub(super) fn cmd_menu(
        &mut self,
        service: &str,
        on: Option<bool>,
        price: Option<f64>,
    ) -> Result<(), String> {
        let s = self
            .rs
            .service(service)
            .ok_or_else(|| format!("there is no service {service:?}"))?;
        let def = &self.rs.services[s];
        let (g, _) = def
            .menu
            .ok_or_else(|| format!("{} is not on the menu", def.name))?;
        if let Some(p) = price {
            let (lo, hi) = (def.price * 0.25, (def.price * 4.0).max(1.0));
            if !(p.is_finite() && p >= lo - 1e-9 && p <= hi + 1e-9) {
                return Err(format!(
                    "{}: a price between {} and {}",
                    def.name,
                    round2(lo),
                    round2(hi)
                ));
            }
            self.ty.menu[s].1 = round2(p);
        }
        if let Some(on) = on {
            self.ty.menu[s].0 = on;
            self.gb.accounts[0][g] = if on { 1.0 } else { 0.0 };
        }
        Ok(())
    }

    pub(super) fn menu_view(&self) -> Vec<MenuView> {
        self.rs
            .services
            .iter()
            .enumerate()
            .filter(|(_, s)| s.menu.is_some())
            .map(|(i, s)| MenuView {
                service: s.id.clone(),
                on: self.ty.menu[i].0,
                price: self.ty.menu[i].1,
                base: s.price,
            })
            .collect()
    }

    // ---------- guests ----------

    pub(super) fn guest_weight(&self, k: usize) -> f64 {
        let def = &self.rs.guests[k];
        let extra = def
            .weight_per
            .map_or(0.0, |(g, per)| per * self.global(g).max(0.0));
        (def.weight + extra).max(0.0)
    }

    // ---------- moving ----------

    pub(super) fn cmd_move(
        &mut self,
        (x, y, z): (usize, usize, usize),
        (tx, ty, tz): (usize, usize, usize),
    ) -> Result<(), String> {
        let from = self.at(x, y, z)?;
        let to = self.at(tx, ty, tz)?;
        let u = self.unit_at[from].ok_or("nothing stands there")?;
        let k = self.unit_kind[u];
        if from == to {
            return Err("it is there already".into());
        }
        if self.rs.units[k].stairs {
            return Err("stairs stay where they are built".into());
        }
        let room = self.room[to].ok_or("dig there first")?;
        if self.unit_at[to].is_some() {
            return Err("something already stands there".into());
        }
        let kind = &self.rs.units[k];
        if !kind.rooms.is_empty() && !kind.rooms.contains(&room) {
            let names: Vec<_> = kind
                .rooms
                .iter()
                .map(|&r| self.rs.rooms[r].name.as_str())
                .collect();
            return Err(format!("a {} belongs in: {}", kind.name, names.join(", ")));
        }
        self.pay(self.rs.inn.move_cost)?;
        self.unit_at[from] = None;
        self.unit_at[to] = Some(u);
        self.unit_cell[u] = to;
        self.gb.units[u].place = self.place[to];
        self.refresh_combos();
        Ok(())
    }

    // ---------- rent ----------

    /// Every morning from the second day: the fixed upkeep and so much per dug cell.
    pub(super) fn upkeep(&mut self) {
        let (fixed, per) = self.rs.inn.upkeep;
        if self.day <= 1 || (fixed == 0.0 && per == 0.0) {
            return;
        }
        let amount = round2(fixed + per * self.cell_of.len() as f64);
        let m = self.rs.inn.money;
        self.gb.accounts[0][m] -= amount;
        self.events.push(Event::Upkeep { amount });
    }

    // ---------- crew ----------

    fn member_name(&mut self, s: usize) -> String {
        let def = &self.rs.craft.staff[s];
        let names = def
            .crew
            .as_ref()
            .map(|c| c.names.clone())
            .unwrap_or_default();
        let free: Vec<&String> = names
            .iter()
            .filter(|n| !self.ty.crew.iter().any(|m| &m.name == *n))
            .collect();
        if free.is_empty() {
            let n = self.ty.crew.iter().filter(|m| m.staff == s).count() + 1;
            return format!("{} {n}", def.name);
        }
        let i = ((self.rand() * free.len() as f64) as usize).min(free.len() - 1);
        free[i].clone()
    }

    /// Each crew kind's global: how many are on shift.
    fn crew_count(&mut self) {
        for s in 0..self.rs.craft.staff.len() {
            if self.rs.craft.staff[s].crew.is_none() {
                continue;
            }
            let g = self.rs.craft.staff[s].global;
            self.gb.accounts[0][g] =
                self.ty.crew.iter().filter(|m| m.staff == s && m.on).count() as f64;
        }
    }

    fn staff_event(&mut self, m: usize, why: &str) {
        let s = self.ty.crew[m].staff;
        self.events.push(Event::Staff {
            staff: self.rs.craft.staff[s].id.clone(),
            count: self.ty.crew.iter().filter(|x| x.staff == s).count() as f64,
            why: why.into(),
            member: Some(self.ty.crew[m].id),
            name: Some(self.ty.crew[m].name.clone()),
        });
    }

    pub(super) fn crew_hire(
        &mut self,
        s: usize,
        hire: bool,
        member: Option<u32>,
    ) -> Result<(), String> {
        let def = self.rs.craft.staff[s].clone();
        let c = def.crew.clone().expect("a crew kind");
        if hire {
            if !self.all_hold(&def.when) {
                return Err(format!("no {} will come yet", def.name));
            }
            let n = self.ty.crew.iter().filter(|m| m.staff == s).count() as u32;
            if n + 1 > def.max {
                return Err(format!("{} is as many as the shop can keep", def.max));
            }
            self.pay(def.cost)?;
            let span = c.skill.1 - c.skill.0 + 1;
            let skill = c.skill.0 + ((self.rand() * f64::from(span)) as u32).min(span - 1);
            let name = self.member_name(s);
            self.ty.next_member += 1;
            self.ty.crew.push(Member {
                id: self.ty.next_member,
                staff: s,
                name,
                skill,
                tired: 0.0,
                on: true,
                worked: false,
                fixed: false,
                task: Task::default(),
            });
            self.crew_count();
            self.staff_event(self.ty.crew.len() - 1, "hired");
        } else {
            let i = match member {
                Some(id) => self.ty.crew.iter().position(|m| m.id == id && m.staff == s),
                None => self.ty.crew.iter().rposition(|m| m.staff == s && !m.fixed),
            }
            .ok_or_else(|| format!("there is no {} to let go", def.name))?;
            if self.ty.crew[i].fixed {
                return Err(format!("{} runs the place", self.ty.crew[i].name));
            }
            self.staff_event(i, "dismissed");
            self.ty.crew.remove(i);
            self.crew_count();
        }
        Ok(())
    }

    fn member_index(&self, id: u32) -> Result<usize, String> {
        self.ty
            .crew
            .iter()
            .position(|m| m.id == id)
            .ok_or_else(|| format!("there is nobody numbered {id}"))
    }

    pub(super) fn cmd_train(&mut self, id: u32) -> Result<(), String> {
        let i = self.member_index(id)?;
        let m = &self.ty.crew[i];
        if m.skill >= 5 {
            return Err(format!("{} knows the job as well as anyone", m.name));
        }
        let c = self.rs.craft.staff[m.staff].crew.as_ref().expect("crew");
        let cost = c.train * f64::from(m.skill + 1);
        self.pay(cost)?;
        self.ty.crew[i].skill += 1;
        self.staff_event(i, "trained");
        Ok(())
    }

    pub(super) fn cmd_shift(&mut self, id: u32, on: bool) -> Result<(), String> {
        let i = self.member_index(id)?;
        self.ty.crew[i].on = on;
        self.crew_count();
        Ok(())
    }

    /// The morning: wages (one who cannot be paid leaves), rest, and the work time staff add.
    pub(super) fn crew_morning(&mut self) -> f64 {
        let mut hours = 0.0;
        let mut i = 0;
        while i < self.ty.crew.len() {
            let s = self.ty.crew[i].staff;
            let def = self.rs.craft.staff[s].clone();
            let c = def.crew.as_ref().expect("crew");
            if self.money() + 1e-9 < def.wage && !self.ty.crew[i].fixed {
                self.staff_event(i, "unpaid");
                self.ty.crew.remove(i);
                continue;
            }
            self.add_money_ty(-def.wage);
            let m = &mut self.ty.crew[i];
            let rest = if m.worked { c.rest } else { c.rest * 2.5 };
            m.tired = round2((m.tired - rest).max(0.0));
            m.worked = false;
            if m.on {
                hours += def.time;
            }
            i += 1;
        }
        self.crew_count();
        hours
    }

    fn add_money_ty(&mut self, v: f64) {
        let m = self.rs.inn.money;
        self.gb.accounts[0][m] += v;
    }

    /// Sets the crew's work globals: while the doors are open, the hands on shift work (and tire);
    /// otherwise 0.
    pub(super) fn ty_work(&mut self, open: bool) {
        self.set_pools(open, open);
    }

    fn set_pools(&mut self, open: bool, tire: bool) {
        if self.ty.crew.is_empty() && !self.rs.craft.staff.iter().any(|s| s.crew.is_some()) {
            return;
        }
        for s in &self.rs.craft.staff {
            if let Some(c) = &s.crew {
                for &(g, _) in &c.work {
                    self.gb.accounts[0][g] = 0.0;
                }
            }
        }
        if !open {
            return;
        }
        for i in 0..self.ty.crew.len() {
            let m = self.ty.crew[i].clone();
            if !m.on {
                continue;
            }
            let c = self.rs.craft.staff[m.staff].crew.clone().expect("crew");
            let k = f64::from(m.skill) * (1.0 - m.tired / 200.0);
            for &(g, per) in &c.work {
                self.gb.accounts[0][g] += k * per;
            }
            if tire {
                let m = &mut self.ty.crew[i];
                m.tired = (m.tired + c.tire).min(100.0);
                m.worked = true;
            }
        }
    }

    pub(super) fn crew_view(&self) -> Vec<CrewView> {
        self.ty
            .crew
            .iter()
            .map(|m| {
                let c = self.rs.craft.staff[m.staff].crew.as_ref().expect("crew");
                CrewView {
                    id: m.id,
                    staff: self.rs.craft.staff[m.staff].id.clone(),
                    name: m.name.clone(),
                    skill: m.skill,
                    tired: (m.tired * 10.0).round() / 10.0,
                    on: m.on,
                    fixed: m.fixed,
                    train: (m.skill < 5).then(|| c.train * f64::from(m.skill + 1)),
                }
            })
            .collect()
    }

    // ---------- occasions ----------

    pub(super) fn occasions_morning(&mut self) {
        let occ = self.rs.craft.occasions.clone();
        if occ.is_empty() {
            return;
        }
        for o in &occ {
            for &(g, _) in &o.set {
                self.gb.accounts[0][g] = 0.0;
            }
        }
        self.ty.today.clear();
        self.ty.arrive = 1.0;
        for (i, o) in occ.iter().enumerate() {
            let mut on = o.days.contains(&self.day)
                || (o.every > 0 && self.day >= o.from && (self.day - o.from) % o.every == 0);
            if !on && o.chance > 0.0 {
                on = self.rand() < o.chance;
            }
            if !on || !self.all_hold(&o.when) {
                continue;
            }
            for &(g, v) in &o.set {
                self.gb.accounts[0][g] = v;
            }
            self.ty.arrive *= o.arrive;
            self.ty.today.push(i);
            self.events.push(Event::Occasion {
                occasion: o.id.clone(),
            });
        }
    }

    // ---------- stock and totals ----------

    /// After every command and tick: what GlassBox rules and services took from (or added to) an
    /// ingredient's global comes out of (or into) its lots; then the global is the sound stock
    /// again. Layer totals are worked out.
    pub(super) fn ty_sync(&mut self) {
        for x in 0..self.rs.craft.ingredients.len() {
            let Some(g) = self.rs.craft.ingredients[x].global else {
                continue;
            };
            let (cur, seen) = (self.gb.accounts[0][g], self.ty.seen[x]);
            if cur < seen - 1e-9 {
                self.consume(x, seen - cur);
            } else if cur > seen + 1e-9 {
                self.add_produce(x, round2(cur - seen), "kitchen");
            }
            let sum = self.sound_stock(x);
            self.gb.accounts[0][g] = sum;
            self.ty.seen[x] = sum;
        }
        for &(m, g, how) in &self.rs.layer_totals {
            let vals = &self.gb.maps[m];
            let n = self.cell_of.len().min(vals.len());
            let v = match how {
                Total::Sum => vals[..n].iter().sum(),
                Total::Max => vals[..n].iter().copied().fold(0.0, f64::max),
                Total::Mean if n > 0 => vals[..n].iter().sum::<f64>() / n as f64,
                Total::Mean => 0.0,
            };
            self.gb.accounts[0][g] = round2(v);
        }
    }

    fn sound_stock(&self, x: usize) -> f64 {
        round2(
            self.shop
                .lots
                .iter()
                .filter(|l| l.what == What::Ingredient(x) && !l.spoiled())
                .map(|l| l.qty)
                .sum(),
        )
    }

    /// Takes so much of an ingredient from its sound lots, the oldest first.
    fn consume(&mut self, x: usize, mut need: f64) {
        let mut order: Vec<usize> = (0..self.shop.lots.len())
            .filter(|&i| {
                self.shop.lots[i].what == What::Ingredient(x) && !self.shop.lots[i].spoiled()
            })
            .collect();
        order.sort_by_key(|&i| {
            (
                std::cmp::Reverse(self.shop.lots[i].age),
                self.shop.lots[i].id,
            )
        });
        for i in order {
            if need <= 1e-9 {
                break;
            }
            let l = &mut self.shop.lots[i];
            let take = need.min(l.qty);
            l.qty = round2(l.qty - take);
            need -= take;
        }
        self.shop.lots.retain(|l| l.qty > 1e-9);
    }

    // ---------- cold storage ----------

    /// Whether each lot is held by cold storage: cold lots in the order they came, while the
    /// units with `chills` have room (a lot fits whole or not at all).
    pub(super) fn chilled_lots(&self) -> Vec<bool> {
        let mut room = self.chill_room();
        self.shop
            .lots
            .iter()
            .map(|l| match l.what {
                What::Ingredient(x)
                    if self.rs.craft.ingredients[x].cold.is_some() && l.qty <= room + 1e-9 =>
                {
                    room -= l.qty;
                    true
                }
                _ => false,
            })
            .collect()
    }

    fn chill_room(&self) -> f64 {
        (0..self.unit_kind.len())
            .filter(|&u| self.gb.units[u].alive)
            .map(|u| self.rs.units[self.unit_kind[u]].chills)
            .sum()
    }

    pub(super) fn chill_view(&self) -> Option<(f64, f64)> {
        if !self.rs.units.iter().any(|u| u.chills > 0.0) {
            return None;
        }
        let cold: f64 = self
            .shop
            .lots
            .iter()
            .filter(|l| matches!(l.what, What::Ingredient(x) if self.rs.craft.ingredients[x].cold.is_some()))
            .map(|l| l.qty)
            .sum();
        Some((round2(self.chill_room()), round2(cold)))
    }

    // ---------- inspections of the place ----------

    /// Faults of the place an inspection finds: cells above its layer limits, cold lots out of
    /// cold storage, seats whose way out is blocked.
    pub(super) fn place_faults(&self, x: usize) -> Vec<Fault> {
        let def = &self.rs.craft.inspections[x];
        let mut out = Vec::new();
        for mf in &def.fine_maps {
            for (p, &c) in self.cell_of.iter().enumerate() {
                if !mf.rooms.is_empty() && !self.room[c].is_some_and(|r| mf.rooms.contains(&r)) {
                    continue;
                }
                let unit = self.unit_at[c].filter(|&u| self.gb.units[u].alive);
                if !mf.units.is_empty()
                    && !unit.is_some_and(|u| mf.units.contains(&self.unit_kind[u]))
                {
                    continue;
                }
                if self.gb.maps[mf.map][p] > mf.above {
                    let (cx, cy, cz) = self.xyz(c);
                    out.push(Fault {
                        lot: 0,
                        item: match unit {
                            Some(u) => self.rs.units[self.unit_kind[u]].id.clone(),
                            None => self.rs.rooms[self.room[c].unwrap()].id.clone(),
                        },
                        fault: self.rs.rules.maps[mf.map].id.clone(),
                        fine: mf.fine,
                        at: Some([cx, cy, cz]),
                    });
                }
            }
        }
        if def.fine_warm > 0.0 {
            let chilled = self.chilled_lots();
            for (i, l) in self.shop.lots.iter().enumerate() {
                if let What::Ingredient(ing) = l.what {
                    if self.rs.craft.ingredients[ing].cold.is_some() && !chilled[i] && !l.spoiled()
                    {
                        out.push(Fault {
                            lot: l.id,
                            item: self.rs.craft.ingredients[ing].id.clone(),
                            fault: "warm".into(),
                            fine: def.fine_warm,
                            at: None,
                        });
                    }
                }
            }
        }
        if def.fine_exit > 0.0 {
            for c in self.blocked_seats() {
                let (cx, cy, cz) = self.xyz(c);
                let u = self.unit_at[c].unwrap();
                out.push(Fault {
                    lot: 0,
                    item: self.rs.units[self.unit_kind[u]].id.clone(),
                    fault: "exit".into(),
                    fine: def.fine_exit,
                    at: Some([cx, cy, cz]),
                });
            }
        }
        out
    }

    /// Cells of seats (units with seats) from which the entrance cannot be reached without
    /// walking through a unit that blocks.
    pub fn blocked_seats(&self) -> Vec<usize> {
        let blocks = |c: usize| {
            self.unit_at[c]
                .is_some_and(|u| self.gb.units[u].alive && self.rs.units[self.unit_kind[u]].blocks)
        };
        let start = self.place[self.entrance()];
        let mut seen = vec![false; self.graph.len()];
        let mut q = std::collections::VecDeque::from([start]);
        seen[start] = true;
        while let Some(p) = q.pop_front() {
            if p != start && blocks(self.cell_of[p]) {
                continue;
            }
            for &n in &self.graph[p] {
                if !seen[n] {
                    seen[n] = true;
                    q.push_back(n);
                }
            }
        }
        (0..self.unit_kind.len())
            .filter(|&u| self.gb.units[u].alive && self.rs.units[self.unit_kind[u]].seats > 0)
            .map(|u| self.unit_cell[u])
            .filter(|&c| !seen[self.place[c]])
            .collect()
    }

    // ---------- the forecast ----------

    /// A copy of the game for trying things on (without its incremental layer).
    fn sandbox(&self) -> Game {
        Game {
            rs: self.rs.clone(),
            seed: self.seed.clone(),
            mode: self.mode,
            width: self.width,
            height: self.height,
            levels: self.levels,
            max_guests: self.max_guests,
            walls: self.walls.clone(),
            rng: self.rng,
            room: self.room.clone(),
            place: self.place.clone(),
            cell_of: self.cell_of.clone(),
            graph: self.graph.clone(),
            gb: self.gb.clone(),
            unit_at: self.unit_at.clone(),
            unit_kind: self.unit_kind.clone(),
            unit_cell: self.unit_cell.clone(),
            unit_rot: self.unit_rot.clone(),
            combo_on: self.combo_on.clone(),
            finish: self.finish.clone(),
            name: None,
            seated: vec![0; self.seated.len()],
            held: vec![0; self.held.len()],
            guests: Vec::new(),
            next_guest: self.next_guest,
            expected: Vec::new(),
            phase: self.phase,
            phase_tick: self.phase_tick,
            day: self.day,
            nights_done: self.nights_done,
            over: false,
            stats: self.stats.clone(),
            turned: self.turned,
            commands: Vec::new(),
            events: Vec::new(),
            idle: None,
            fx: self.fx.clone(),
            runs: self.runs,
            shop: self.shop.clone(),
            ty: self.ty.clone(),
        }
    }

    /// The shop as it would be with `cmd` applied (or as it is), its layers settled by running
    /// an open night's rules for a while with nobody in: the layers, the score, who would come
    /// and what they would spend. Nothing in the game changes.
    pub fn forecast(&self, cmd: Option<Command>) -> Result<Forecast, String> {
        let mut g = self.sandbox();
        if let Some(c) = cmd {
            g.apply(c)?;
        }
        g.settle();
        Ok(g.measure())
    }

    fn settle(&mut self) {
        let Some(open) = self.rs.phases.iter().position(|p| p.open) else {
            return;
        };
        for m in &mut self.gb.maps {
            m.iter_mut().for_each(|v| *v = 0.0);
        }
        for (r, v) in self.rs.phases[open].set.clone() {
            self.gb.accounts[0][r] = v;
        }
        for m in &mut self.ty.crew {
            m.tired = 0.0;
        }
        for _ in 0..SETTLE {
            self.set_pools(true, false);
            for u in 0..self.unit_kind.len() {
                if self.combo_on[u].is_empty() {
                    continue;
                }
                let at = self.place[self.unit_cell[u]];
                let active: Vec<usize> = self.active(u).collect();
                for c in active {
                    for &(m, amount, radius) in &self.rs.combos[c].emits {
                        let k = self.fx.combo[c];
                        glassbox::emit(&self.graph, &mut self.gb.maps[m], at, amount * k, radius);
                    }
                }
            }
            glassbox::step(&self.rs.rules, &self.graph, &mut self.gb);
            self.ty_sync();
        }
    }

    fn measure(&self) -> Forecast {
        let snap = self.snapshot();
        let entrance = self.entrance();
        let alive: Vec<usize> = (0..self.unit_kind.len())
            .filter(|&u| self.gb.units[u].alive)
            .collect();
        let seats: u32 = alive
            .iter()
            .map(|&u| self.rs.units[self.unit_kind[u]].seats)
            .sum();
        // Who may come, and how much they weigh.
        let kinds: Vec<(usize, f64)> = (0..self.rs.guests.len())
            .filter(|&k| {
                let def = &self.rs.guests[k];
                def.ailments.is_empty()
                    && def.when.iter().all(|t| self.test(t, entrance))
                    && !(def.once && self.shop.came.get(k).copied().unwrap_or(false))
            })
            .map(|k| (k, self.guest_weight(k)))
            .filter(|(_, w)| *w > 0.0)
            .collect();
        let wsum: f64 = kinds.iter().map(|p| p.1).sum();
        let mean = |f: &dyn Fn(usize) -> f64| -> f64 {
            if wsum <= 0.0 {
                0.0
            } else {
                kinds.iter().map(|&(k, w)| w * f(k)).sum::<f64>() / wsum
            }
        };
        let stay = mean(&|k| {
            let s = self.rs.guests[k].stay;
            f64::from(s.0 + s.1) / 2.0
        })
        .max(1.0);
        let (mut visitors, mut capacity) = (0.0, 0.0);
        for ph in self.rs.phases.iter().filter(|p| p.open) {
            let mut chance = ph.arrive;
            if let Some((r, per)) = ph.arrive_per {
                chance += per * self.global(r).max(0.0);
            }
            for &(m, k) in &ph.draw {
                chance += k * self.gb.maps[m][self.place[entrance]].max(0.0);
            }
            chance = (chance * self.fx.arrive * self.ty.arrive).clamp(0.0, 1.0);
            if wsum > 0.0 {
                visitors += chance * f64::from(ph.length);
            }
            capacity += f64::from(seats) * f64::from(ph.length) / stay;
        }
        // What a guest would order, at the menu's prices, of what can be had.
        let spend = mean(&|k| self.spend_of(k));
        let served = visitors.min(capacity);
        let mut combos: Vec<(String, u32)> = Vec::new();
        let mut comfort = (0.0, 0u32);
        let mut units = Vec::new();
        for &u in &alive {
            let active: Vec<usize> = self.active(u).collect();
            let k = self.unit_kind[u];
            if self.rs.units[k].seats > 0 {
                comfort.0 += active
                    .iter()
                    .map(|&c| self.rs.combos[c].mood * self.fx.combo[c])
                    .sum::<f64>();
                comfort.1 += 1;
            }
            for &c in &active {
                let id = &self.rs.combos[c].id;
                match combos.iter_mut().find(|(i, _)| i == id) {
                    Some(e) => e.1 += 1,
                    None => combos.push((id.clone(), 1)),
                }
            }
            let (x, y, z) = self.xyz(self.unit_cell[u]);
            units.push(ForecastUnit {
                x,
                y,
                z,
                unit: self.rs.units[k].id.clone(),
                combos: active
                    .iter()
                    .map(|&c| self.rs.combos[c].id.clone())
                    .collect(),
            });
        }
        let comfort = if comfort.1 > 0 {
            comfort.0 / f64::from(comfort.1)
        } else {
            0.0
        };
        let income = served * spend;
        let n = self.cell_of.len().max(1) as f64;
        let scores = self
            .rs
            .scores
            .iter()
            .map(|sd| {
                let terms: Vec<(String, f64)> = sd
                    .terms
                    .iter()
                    .map(|t| {
                        let (label, v) = match t {
                            ScoreTerm::Seats(k) => ("seats".to_string(), k * f64::from(seats)),
                            ScoreTerm::Visitors(k) => ("visitors".into(), k * served),
                            ScoreTerm::Income(k) => ("income".into(), k * income),
                            ScoreTerm::LayerMean(m, k) => (
                                format!("layer {}", self.rs.rules.maps[*m].id),
                                k * self.gb.maps[*m][..self.cell_of.len()].iter().sum::<f64>() / n,
                            ),
                            ScoreTerm::Entrance(m, k) => (
                                format!("entrance {}", self.rs.rules.maps[*m].id),
                                k * self.gb.maps[*m][self.place[entrance]],
                            ),
                            ScoreTerm::Combo(c, k) => {
                                let id = &self.rs.combos[*c].id;
                                let count = combos.iter().find(|(i, _)| i == id).map_or(0, |e| e.1);
                                (format!("combo {id}"), k * f64::from(count))
                            }
                            ScoreTerm::Units(list, k) => {
                                let count = alive
                                    .iter()
                                    .filter(|&&u| list.contains(&self.unit_kind[u]))
                                    .count();
                                let names: Vec<_> =
                                    list.iter().map(|&u| self.rs.units[u].id.clone()).collect();
                                (format!("units {}", names.join(",")), k * count as f64)
                            }
                            ScoreTerm::Global(r, k) => (
                                format!("global {}", self.rs.rules.resources[*r].id),
                                k * self.global(*r),
                            ),
                        };
                        (label, round2(v))
                    })
                    .collect();
                ScoreView {
                    id: sd.id.clone(),
                    name: sd.name.clone(),
                    total: round2(terms.iter().map(|t| t.1).sum()),
                    terms,
                }
            })
            .collect();
        Forecast {
            layers: snap.layers,
            cells: snap.cells,
            seats,
            visitors: round2(visitors),
            capacity: round2(capacity),
            served: round2(served),
            spend: round2(spend),
            income: round2(income),
            comfort: round2(comfort),
            combos,
            units,
            scores,
        }
    }

    /// What a guest of a kind would spend: for each of their needs, as many orders as it would
    /// call for over their stay, at the mean price of what is on the menu for it now (never more
    /// than their purse, on average).
    fn spend_of(&self, k: usize) -> f64 {
        let def = &self.rs.guests[k];
        let stay = f64::from(def.stay.0 + def.stay.1) / 2.0;
        let mut total = 0.0;
        for &(n, grow, start) in &def.needs {
            let can: Vec<usize> = (0..self.rs.services.len())
                .filter(|&s| {
                    let sv = &self.rs.services[s];
                    sv.need == n
                        && self.on_menu(s)
                        && sv.unless.is_empty()
                        && (0..self.unit_kind.len()).any(|u| {
                            self.gb.units[u].alive
                                && sv.units.contains(&self.unit_kind[u])
                                && sv.when.iter().all(|t| self.test(t, self.unit_cell[u]))
                        })
                })
                .collect();
            let can = if can.is_empty() {
                // Only services some guests are refused: count them all the same.
                (0..self.rs.services.len())
                    .filter(|&s| self.rs.services[s].need == n && self.on_menu(s))
                    .collect()
            } else {
                can
            };
            if can.is_empty() {
                continue;
            }
            let price = can.iter().map(|&s| self.price(s)).sum::<f64>() / can.len() as f64;
            let relief =
                can.iter().map(|&s| self.rs.services[s].relief).sum::<f64>() / can.len() as f64;
            let amount = start + grow.max(0.0) * stay;
            let urgent = self.rs.needs[n].urgent;
            if amount < urgent {
                continue;
            }
            let orders = (1.0 + ((amount - urgent) / relief.max(1.0)).floor()).min(6.0);
            total += orders * price;
        }
        total.min((def.purse.0 + def.purse.1) / 2.0)
    }
}
