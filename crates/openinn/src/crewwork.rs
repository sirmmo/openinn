//! What each crew member is doing while the doors are open: the picture of the work, for the view.
//!
//! The engine counts the crew's work as globals (a cook's hands are the kitchen's capacity, see
//! tycoon.rs): rules and services take from the pool, never from a person. This module tells,
//! after every open tick, who of the crew on shift did which part of it, from what the engine has
//! just done:
//!
//! * a unit rule took a crew work global at a unit (the grill cooked, the sink washed): someone
//!   whose kind works that global is at that unit (`work`) for the rule's rate and a tick, and
//!   the unit nobody has seen to for the longest comes first;
//! * a service took one for a guest (a plate carried, a drink poured): someone is serving that
//!   guest at that unit (`serve`) for a few ticks;
//! * a guest who was served left a unit with seats: someone clears it (`clear`), when somebody
//!   who serves is free;
//! * nobody needed: `idle`, at the unit they last worked tonight if any.
//!
//! Which unit took what is read off a dry run of GlassBox's unit rules on a copy of the state,
//! done just before the real step: the same rules, in the same order, on the same numbers, so the
//! dry run takes exactly what the step then takes. Nothing here feeds back into the game: the
//! rules, the dice, the guests and the money are the same with it or without it, and a ruleset
//! without crew never runs it.

use glassbox::{around, emit, Body, Rules, Scope, State};
use serde::Serialize;

use super::Game;

/// Ticks a `serve` or a `clear` lasts: the walk to the guest and back.
pub(crate) const SERVE_TICKS: u32 = 3;
pub(crate) const CLEAR_TICKS: u32 = 3;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TaskKind {
    #[default]
    Idle,
    Work,
    Serve,
    Clear,
}

/// A crew member's task tonight.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Task {
    pub kind: TaskKind,
    /// The unit (an index into the GlassBox units) worked at, served or cleared at.
    pub unit: Option<usize>,
    pub guest: Option<u32>,
    /// The crew work global the task spends.
    pub work: Option<usize>,
    /// The phase tick it began, and the one it ends at.
    pub since: u32,
    pub until: u32,
    /// The unit last worked at tonight: where an idle hand stays.
    pub home: Option<usize>,
}

/// One member of the crew on shift, as the view draws them (`snapshot().staff`).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct StaffView {
    /// The member's number (as in `shop.crew`).
    pub id: u32,
    pub name: String,
    /// Their kind (`staff` block).
    pub staff: String,
    pub skill: u32,
    pub tired: f64,
    pub task: TaskKind,
    /// The unit of the task, or for an idle hand the one they last worked at tonight.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    /// That unit's cell.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<[usize; 3]>,
    /// The guest being served.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub guest: Option<u32>,
    /// The crew work global the task spends (`Kitchen`, `Floor`...).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub work: Option<String>,
    /// The phase tick the task began.
    pub since: u32,
}

/// A part of the tick's work that someone did: where, which global, for how long.
struct Demand {
    kind: TaskKind,
    unit: usize,
    guest: Option<u32>,
    work: usize,
    hold: u32,
}

impl Game {
    /// Whether the crew's tasks are followed now: an open phase with somebody on shift.
    pub(super) fn crew_tasks_on(&self) -> bool {
        self.rs.phases[self.phase].open && self.ty.crew.iter().any(|m| m.on)
    }

    /// Every crew kind's work globals, by resource.
    fn crew_pools(&self) -> Vec<bool> {
        let mut pools = vec![false; self.rs.rules.resources.len()];
        for s in &self.rs.craft.staff {
            if let Some(c) = &s.crew {
                for &(g, _) in &c.work {
                    pools[g] = true;
                }
            }
        }
        pools
    }

    /// The units whose rules will take a crew work global in this tick's step, with the global
    /// and the rule's rate: a dry run of the step's unit rules on a copy of the state.
    pub(super) fn crew_works(&self) -> Vec<(usize, usize, u32)> {
        let pools = self.crew_pools();
        if !pools.iter().any(|&p| p) {
            return Vec::new();
        }
        let (_, works) = dry_unit_rules(&self.rs.rules, &self.graph, &self.gb, &pools);
        works
    }

    /// Sets the crew's tasks after a tick: `works` from [`Game::crew_works`], the services given
    /// and the seats left this tick from `self.ty.served` and `self.ty.left`.
    pub(super) fn crew_assign(&mut self, works: &[(usize, usize, u32)]) {
        let t = self.phase_tick;
        let pools = self.crew_pools();
        // The global a server spends: the first crew work global any service takes.
        let floor = self.rs.services.iter().find_map(|s| {
            s.takes
                .iter()
                .find(|k| pools[k.resource] && k.amount > 0.0)
                .map(|k| k.resource)
        });
        let mut demands: Vec<Demand> = Vec::new();
        for &(guest, u, s) in &self.ty.served {
            let g = self.rs.services[s]
                .takes
                .iter()
                .find(|k| pools[k.resource] && k.amount > 0.0)
                .map(|k| k.resource);
            if let Some(work) = g {
                demands.push(Demand {
                    kind: TaskKind::Serve,
                    unit: u,
                    guest: Some(guest),
                    work,
                    hold: SERVE_TICKS,
                });
            }
        }
        for &(u, work, every) in works {
            let hold = every.max(1) + 1;
            if let Some(d) = demands
                .iter_mut()
                .find(|d| d.kind == TaskKind::Work && d.unit == u && d.work == work)
            {
                d.hold = d.hold.max(hold);
                continue;
            }
            demands.push(Demand {
                kind: TaskKind::Work,
                unit: u,
                guest: None,
                work,
                hold,
            });
        }
        if let Some(work) = floor {
            for &u in &self.ty.left {
                if !demands
                    .iter()
                    .any(|d| d.kind == TaskKind::Clear && d.unit == u)
                {
                    demands.push(Demand {
                        kind: TaskKind::Clear,
                        unit: u,
                        guest: None,
                        work,
                        hold: CLEAR_TICKS,
                    });
                }
            }
        }

        // Tasks that are over: the hand is free (and stays where they last worked).
        for m in &mut self.ty.crew {
            if m.task.kind != TaskKind::Idle && t >= m.task.until {
                m.task.kind = TaskKind::Idle;
                m.task.guest = None;
                m.task.work = None;
                m.task.unit = None;
                m.task.since = t;
            }
            if !m.on {
                m.task = Task::default();
            }
        }
        // Stations are seen to in turn: the one nobody has been at the longest first (a lone
        // owner goes from the grill to the cold board and back, not to the grill all night).
        let n = self.gb.units.len();
        if self.ty.attended.len() < n {
            self.ty.attended.resize(n, 0);
        }
        let attended = &self.ty.attended;
        demands.sort_by_key(|d| match d.kind {
            TaskKind::Serve => (0, 0, 0),
            TaskKind::Work => (1, attended[d.unit], d.unit),
            _ => (2, 0, d.unit),
        });
        for d in demands {
            // Someone at it already: the unit is seen to.
            if d.kind == TaskKind::Work
                && self
                    .ty
                    .crew
                    .iter()
                    .any(|m| m.on && m.task.kind == TaskKind::Work && m.task.unit == Some(d.unit))
            {
                self.ty.attended[d.unit] = t + 1;
                continue;
            }
            // A free hand whose kind does this work: the one already at that unit, then the most
            // specialised (fewest kinds of work), the most of it, the lowest number.
            let mut best: Option<(usize, (bool, usize, i64, u32))> = None;
            for (i, m) in self.ty.crew.iter().enumerate() {
                if !m.on || m.task.kind != TaskKind::Idle {
                    continue;
                }
                let Some(c) = self.rs.craft.staff[m.staff].crew.as_ref() else {
                    continue;
                };
                let Some(&(_, per)) = c.work.iter().find(|(g, _)| *g == d.work) else {
                    continue;
                };
                let key = (
                    m.task.home != Some(d.unit),
                    c.work.len(),
                    -((per * 1000.0).round() as i64),
                    m.id,
                );
                if best.as_ref().map_or(true, |(_, k)| key < *k) {
                    best = Some((i, key));
                }
            }
            let Some((i, _)) = best else {
                continue;
            };
            if d.kind == TaskKind::Work {
                self.ty.attended[d.unit] = t + 1;
            }
            let m = &mut self.ty.crew[i];
            let home = if d.kind == TaskKind::Work {
                Some(d.unit)
            } else {
                m.task.home
            };
            m.task = Task {
                kind: d.kind,
                unit: Some(d.unit),
                guest: d.guest,
                work: Some(d.work),
                since: t,
                until: t + d.hold,
                home,
            };
        }
    }

    /// Forgets the night's tasks (a phase begins).
    pub(super) fn crew_rest(&mut self) {
        for m in &mut self.ty.crew {
            m.task = Task::default();
        }
        self.ty.served.clear();
        self.ty.left.clear();
        self.ty.attended.clear();
    }

    /// The crew on shift and what each is doing, while a phase is open; empty otherwise.
    pub(super) fn staff_view(&self) -> Vec<StaffView> {
        if !self.rs.phases[self.phase].open {
            return Vec::new();
        }
        let alive =
            |u: &Option<usize>| u.filter(|&u| u < self.gb.units.len() && self.gb.units[u].alive);
        self.ty
            .crew
            .iter()
            .filter(|m| m.on)
            .map(|m| {
                let unit = match m.task.kind {
                    TaskKind::Idle => alive(&m.task.home),
                    _ => alive(&m.task.unit),
                };
                StaffView {
                    id: m.id,
                    name: m.name.clone(),
                    staff: self.rs.craft.staff[m.staff].id.clone(),
                    skill: m.skill,
                    tired: (m.tired * 10.0).round() / 10.0,
                    task: m.task.kind,
                    unit: unit.map(|u| self.rs.units[self.unit_kind[u]].id.clone()),
                    at: unit.map(|u| {
                        let (x, y, z) = self.xyz(self.unit_cell[u]);
                        [x, y, z]
                    }),
                    guest: m.task.guest,
                    work: m.task.work.map(|g| self.rs.rules.resources[g].id.clone()),
                    since: m.task.since,
                }
            })
            .collect()
    }
}

/// The unit rules of one GlassBox step, run on a copy of the state exactly as `glassbox::step`
/// runs them (units in the order they were made, each rule at its rate): what the copy looks like
/// after them, and for every rule run that took a global marked in `pools`, the unit, the global
/// and the rule's rate.
pub(crate) fn dry_unit_rules(
    rules: &Rules,
    graph: &[Vec<usize>],
    state: &State,
    pools: &[bool],
) -> (State, Vec<(usize, usize, u32)>) {
    let mut s = state.clone();
    s.sync(rules, graph.len());
    let by_unit = rules.rules_by_unit();
    let mut out = Vec::new();
    for i in 0..s.units.len() {
        if !s.units[i].alive {
            continue;
        }
        let (def, place, account) = (s.units[i].def, s.units[i].place, s.units[i].account);
        for &ri in &by_unit[def] {
            let rule = &rules.unit_rules[ri];
            if (s.tick + i as u64) % u64::from(rule.every.max(1)) != 0 {
                continue;
            }
            let f = run(rules, graph, &mut s, &rule.body, place, account, Some(i));
            if f <= 0.0 {
                continue;
            }
            for inp in &rule.body.inputs {
                if inp.amount > 0.0
                    && pools.get(inp.resource).copied().unwrap_or(false)
                    && !out.iter().any(|&(u, g, _)| u == i && g == inp.resource)
                {
                    out.push((i, inp.resource, rule.every));
                }
            }
        }
    }
    (s, out)
}

// GlassBox's own rule body (glassbox 0.1, engine.rs `run`), for the dry run.

fn held(rules: &Rules, s: &State, r: usize, account: usize, unit: Option<usize>) -> f64 {
    match rules.resources[r].scope {
        Scope::Global => s.accounts[account][r],
        _ => unit.map_or(0.0, |u| s.units[u].stock[r]),
    }
}

fn take(rules: &Rules, s: &mut State, r: usize, account: usize, unit: Option<usize>, amount: f64) {
    match rules.resources[r].scope {
        Scope::Global => s.accounts[account][r] = (s.accounts[account][r] - amount).max(0.0),
        _ => {
            if let Some(u) = unit {
                s.units[u].stock[r] = (s.units[u].stock[r] - amount).max(0.0);
            }
        }
    }
}

fn give(rules: &Rules, s: &mut State, r: usize, account: usize, unit: Option<usize>, amount: f64) {
    match (rules.resources[r].scope, unit) {
        (Scope::Global, _) => s.accounts[account][r] += amount,
        (Scope::Agent, Some(u)) => s.units[u].outbox[r] += amount,
        (Scope::Local, Some(u)) => s.units[u].stock[r] += amount,
        _ => {}
    }
}

fn run(
    rules: &Rules,
    graph: &[Vec<usize>],
    s: &mut State,
    b: &Body,
    place: usize,
    account: usize,
    unit: Option<usize>,
) -> f64 {
    if !b
        .map_tests
        .iter()
        .all(|t| t.cmp.test(s.maps[t.map][place], t.value))
    {
        return 0.0;
    }
    if !b
        .global_tests
        .iter()
        .all(|t| t.cmp.test(s.accounts[account][t.resource], t.value))
    {
        return 0.0;
    }
    let mut f = 1.0f64;
    for i in &b.inputs {
        if i.amount > 0.0 {
            f = f.min(held(rules, s, i.resource, account, unit) / i.amount);
        }
    }
    let f = f.clamp(0.0, 1.0);
    if f <= 0.0 {
        return 0.0;
    }
    for i in &b.inputs {
        take(rules, s, i.resource, account, unit, i.amount * f);
    }
    let out = f * s.factor[place];
    for o in &b.outputs {
        give(rules, s, o.resource, account, unit, o.amount * out);
    }
    for m in &b.map_in {
        let floor = rules.maps[m.map].min;
        for (p, d) in around(graph, place, m.radius) {
            let v = &mut s.maps[m.map][p];
            *v -= (m.amount * f / f64::from(1 + d)).min(*v - floor).max(0.0);
        }
    }
    for m in &b.map_out {
        emit(graph, &mut s.maps[m.map], place, m.amount * out, m.radius);
    }
    for &(k, v) in &b.logs {
        s.metrics[k] += v * out;
    }
    f
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Command;
    use std::path::Path;

    /// The dry run takes what GlassBox's step takes: on every state of a few nights of each test
    /// ruleset and game, the globals (those no map rule touches) and the units' stock after the
    /// dry run are those after a real step.
    #[test]
    fn the_dry_run_takes_what_the_step_takes() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let dirs = [
            root.join("tests/staff"),
            root.join("tests/tycoon"),
            root.join("../../games/dungeon-inn"),
            root.join("../../games/village-inn"),
            root.join("../../games/slow-orbit"),
        ];
        let mut checked = 0;
        for dir in dirs {
            let rs = crate::load_dir(&dir).unwrap();
            let mut g = Game::new(rs, "dry");
            for (x, y, room) in [(3, 1), (2, 1), (4, 1), (3, 2), (2, 2), (4, 2)]
                .iter()
                .zip(["hall", "hall", "hall", "kitchen", "kitchen", "kitchen"])
                .map(|(&(x, y), r)| (x, y, r))
            {
                let _ = g.apply(Command::Dig {
                    x,
                    y,
                    z: 0,
                    room: room.into(),
                });
            }
            let units: Vec<String> = g.rs.units.iter().map(|u| u.id.clone()).collect();
            for (i, u) in units.iter().enumerate() {
                for (x, y) in [
                    (3, 1),
                    (2, 1),
                    (4, 1),
                    (3, 2),
                    (2, 2),
                    (4, 2),
                    (6, 1),
                    (5, 1),
                ] {
                    if i % 3 == (x + y) % 3 {
                        let _ = g.apply(Command::Build {
                            x,
                            y,
                            z: 0,
                            unit: u.clone(),
                        });
                    }
                }
            }
            let rules = &g.rs.rules;
            let mut touched = vec![false; rules.resources.len()];
            for r in &rules.map_rules {
                for f in r.body.inputs.iter().chain(&r.body.outputs) {
                    touched[f.resource] = true;
                }
            }
            let pools = vec![true; rules.resources.len()];
            for _ in 0..400 {
                if g.over {
                    break;
                }
                if g.snapshot().build {
                    g.apply(Command::Next).unwrap();
                    continue;
                }
                let rules = &g.rs.rules;
                let mut real = g.gb.clone();
                glassbox::step(rules, &g.graph, &mut real);
                let (dry, _) = dry_unit_rules(rules, &g.graph, &g.gb, &pools);
                for (r, def) in rules.resources.iter().enumerate() {
                    if def.scope == Scope::Global && !touched[r] {
                        assert_eq!(dry.accounts[0][r], real.accounts[0][r], "{}", def.id);
                    }
                }
                for (u, d) in dry.units.iter().enumerate() {
                    for (r, def) in rules.resources.iter().enumerate() {
                        if def.scope == Scope::Local {
                            assert_eq!(d.stock[r], real.units[u].stock[r]);
                        }
                    }
                }
                checked += 1;
                g.apply(Command::Tick { n: 1 }).unwrap();
            }
        }
        assert!(checked > 500, "{checked}");
    }
}
