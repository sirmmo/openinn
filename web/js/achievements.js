// Achievements, for a ruleset that has them. A ruleset names its openachievements manifest and
// its triggers in its look block (`achievements achievements.json triggers.json`, files in
// games/<id>/); a ruleset without that line has no achievements, and nothing here runs. The
// manifest (achievements.json) lists the stats and achievements as openachievements reads them;
// the triggers (triggers.json) say when each happens, in terms of the engine's events and
// snapshot, so the page needs no code of its own for a ruleset's achievements:
//
//   { "stats": {
//       "nights_opened": { "on": "phase", "where": { "phase": "night" } },   add 1 per event
//       "silver_earned": { "on": "serve", "add": "price" },                  add an event's field
//       "guests_served": { "delta": "stats.served" },                        add what a fact gained
//       "best_reputation": { "best": "global.Reputation" } },                its highest value
//     "achievements": {
//       "ROYAL_SNUB": { "on": "leave", "where": { "kind": "messenger", "why": "shown the door" } },
//       "FULL_HOUSE": { "when": { "guests": ">= 14" } },                     a fact, at any moment
//       "MUCKED_OUT": { "night": { "max.Muck.stables": "< 2" },              all through an evening,
//                       "tonight": { "served.stabling": ">= 3" } } } }      and what it saw, at closing
//
// An achievement with a stat and a threshold in the manifest needs no trigger: the stat unlocks it.
// A test is a value (equal to it, or, for a list such as a serve's `combos`, in it) or a string
// "<op> <value>" with op one of >= > <= < == !=. Event fields are the engine's (docs/ENGINE.md),
// plus, on `serve`, the guest's `kind` and the `combos` that hold at the unit; an `idle` event's
// own fields (kind, id, label) are on it directly. Facts are read from the snapshot:
//   guests, day, run, open (1 while the door is open), global.<resource>, stats.<field>,
//   units.<unit> (how many), cells.<room> (how many), combos (how many different hold),
//   combos.<combo> (at how many units), max.<layer> and max.<layer>.<room> (the highest value
//   on any cell, or the room's), idle.<id> (a resource's amount, a generator's count, 1 for an
//   upgrade bought or a milestone reached, a prestige's count), idle.milestones (reached).
// In `tonight`: served, served.<service>, arrived, arrived.<guest kind>, happy, angry and kinds
// (the different kinds of guest served).
//
// Only what the player does counts: a save replayed when the page loads, or a new inn, is only
// looked at, so nothing is counted twice.

const WASM = 'vendor/openachievements/openachievements.wasm';

/** Starts openachievements for a ruleset if its look names a manifest; resolves to null if not. */
export async function startAchievements(game, look, catalog) {
  const spec = (look.achievements || '').split(/\s+/).filter(Boolean);
  if (!spec.length || !window.OpenAchievements) return null;
  const base = `games/${game}/`;
  const get = async (f) => {
    const r = await fetch(base + f);
    if (!r.ok) throw new Error(`${base + f}: HTTP ${r.status}`);
    return r.json();
  };
  const [manifest, triggers] = await Promise.all([get(spec[0]), get(spec[1] || 'triggers.json')]);
  // Icons are named from the manifest's folder; the library resolves them from the page's.
  for (const a of manifest.achievements || []) if (a.icon) a.icon = new URL(a.icon, new URL(base, document.baseURI)).href;
  const coarse = window.matchMedia && matchMedia('(pointer: coarse)').matches;
  const oa = window.OpenAchievements.start({ manifest, wasm: WASM, toastPosition: coarse ? 'top' : 'bottom-left' });
  return new Achievements(oa, manifest, triggers, catalog);
}

const OPS = {
  '>=': (a, b) => a >= b, '>': (a, b) => a > b, '<=': (a, b) => a <= b, '<': (a, b) => a < b,
  '==': (a, b) => a == b, '!=': (a, b) => a != b, // eslint-disable-line eqeqeq
};

/** Whether a value passes a test (see above). */
export function passes(value, test) {
  if (typeof test === 'string') {
    const m = /^(>=|<=|==|!=|>|<)\s*(.*)$/.exec(test.trim());
    if (m) {
      const want = m[2] !== '' && !isNaN(+m[2]) ? +m[2] : m[2];
      if (Array.isArray(value)) return m[1] === '!=' ? !value.includes(want) : value.includes(want);
      return OPS[m[1]](typeof want === 'number' ? +(value ?? 0) : String(value ?? ''), want);
    }
  }
  if (Array.isArray(value)) return value.includes(test);
  return value === test || (typeof test === 'number' && +value === test);
}

/** Every test of a condition, on a lookup of names. */
function all(cond, get) {
  return Object.entries(cond || {}).every(([k, t]) => passes(get(k), t));
}

export class Achievements {
  constructor(oa, manifest, triggers, catalog) {
    this.oa = oa;
    this.catalog = catalog;
    this.stats = triggers.stats || {};
    this.achievements = triggers.achievements || {};
    this.float = new Map((manifest.stats || []).map((s) => [s.id, !!s.float]));
    this.kinds = new Map(); // guest id -> kind, from arrivals
    this.prev = new Map(); // `delta` facts at the last look
    this.carry = new Map(); // fractions of whole-number stats not yet added
    this.best = new Map(); // `best` values last sent
    this.done = new Set(); // achievements already unlocked
    this.night = null; // the evening being watched: { ok, served, arrived, ... }
    this.open = new Set(catalog.phases.filter((p) => p.open).map((p) => p.id));
    oa.ready?.then(() => {
      for (const v of oa.view?.() || []) if (v.unlocked) this.done.add(v.id);
    });
  }

  /** The list over the game. */
  toggle() {
    this.oa.toggleList();
  }

  isOpen() {
    return !!this.oa.isListOpen?.();
  }

  /**
   * Looks at what a command did: `state` is the snapshot after it, `events` its events; `live`
   * when the player did it (not a save replayed when loading, nor a new inn).
   */
  observe(state, events = [], live = true) {
    for (const e of events) {
      if (e.type === 'arrive') this.kinds.set(e.guest, e.kind);
    }
    const facts = this.facts(state);
    const deltas = new Map();
    for (const [id, t] of Object.entries(this.stats)) {
      if (!t.delta) continue;
      const now = +facts(t.delta) || 0;
      const was = this.prev.get(id);
      this.prev.set(id, now);
      // A fact that fell back (a new season, an inn passed on) counts again from nothing.
      if (was !== undefined) deltas.set(id, now >= was ? now - was : now);
    }
    if (!live) return;

    for (const e0 of events) {
      const e = this.event(e0, state);
      if (e.type === 'phase' && this.open.has(e.phase)) {
        this.night = { ok: true, served: 0, arrived: 0, happy: 0, angry: 0, kinds: new Set(), by: new Map() };
      }
      if (this.night) this.tally(e);
      for (const [id, t] of Object.entries(this.stats)) {
        if (t.on === e.type && all(t.where, (k) => e[k])) this.add(id, typeof t.add === 'string' ? +e[t.add] || 0 : t.add ?? 1);
      }
      for (const [id, t] of Object.entries(this.achievements)) {
        if (t.on === e.type && all(t.where, (k) => e[k]) && all(t.when, facts)) this.unlock(id);
      }
    }
    for (const [id, d] of deltas) if (d > 0) this.add(id, d);
    for (const [id, t] of Object.entries(this.stats)) if (t.best) this.setBest(id, +facts(t.best) || 0);
    for (const [id, t] of Object.entries(this.achievements)) {
      if (!t.on && t.when && all(t.when, facts)) this.unlock(id);
    }

    // The evening: what must hold all through it, and what it must have seen by closing time.
    if (this.night) {
      const open = facts('open') === 1;
      if (open) {
        for (const [id, t] of Object.entries(this.achievements)) {
          if (t.night && !all(t.night, facts)) (this.night.failed ??= new Set()).add(id);
        }
      } else {
        const n = this.night;
        this.night = null;
        const tonight = (k) => {
          if (k === 'kinds') return n.kinds.size;
          if (k in n && typeof n[k] === 'number') return n[k];
          return n.by.get(k) || 0;
        };
        for (const [id, t] of Object.entries(this.achievements)) {
          if ((t.night || t.tonight) && !t.on && !n.failed?.has(id) && all(t.tonight, tonight)) this.unlock(id);
        }
      }
    }
  }

  // An event with the page's extra fields: `kind` and `combos` on a serve, an idle event's own.
  event(e, state) {
    if (e.type === 'idle') return { ...e.event, ...e, kind: e.event?.kind, id: e.event?.id };
    if (e.type === 'serve') {
      const u = state.units.find((x) => x.x === e.x && x.y === e.y && (x.z ?? 0) === (e.z ?? 0));
      return { ...e, kind: this.kinds.get(e.guest), combos: u?.combos || [] };
    }
    return e;
  }

  tally(e) {
    const n = this.night;
    const bump = (k) => n.by.set(k, (n.by.get(k) || 0) + 1);
    if (e.type === 'serve') {
      n.served += 1;
      bump(`served.${e.service}`);
      if (e.kind) n.kinds.add(e.kind);
    } else if (e.type === 'arrive') {
      n.arrived += 1;
      bump(`arrived.${e.kind}`);
    } else if (e.type === 'leave' && e.why !== 'shown the door') {
      if (e.mood >= 0.5) n.happy += 1;
      else n.angry += 1;
    }
  }

  // The facts of a snapshot, by name (see above).
  facts(state) {
    const cache = new Map();
    const phase = this.catalog.phases.find((p) => p.id === state.phase);
    const idle = state.idle;
    const read = (name) => {
      const [head, a, b] = name.split('.');
      switch (head) {
        case 'guests': return state.guests.length;
        case 'day': return state.day;
        case 'run': return state.run || 0;
        case 'open': return phase?.open && !state.build && !state.over ? 1 : 0;
        case 'global': return state.globals.find(([k]) => k === a)?.[1] ?? 0;
        case 'stats': return state.stats?.[a] ?? 0;
        case 'units': return state.units.filter((u) => u.unit === a).length;
        case 'cells': return state.cells.filter((c) => c.room === a).length;
        case 'combos':
          if (a) return state.units.filter((u) => (u.combos || []).includes(a)).length;
          return new Set(state.units.flatMap((u) => u.combos || [])).size;
        case 'max': {
          const i = state.layers.indexOf(a);
          if (i < 0) return 0;
          let m = 0;
          for (const c of state.cells) if (!b || c.room === b) m = Math.max(m, c.maps[i] ?? 0);
          return m;
        }
        case 'idle': {
          if (!idle) return 0;
          if (a === 'milestones') return idle.milestones.filter((m) => m.done).length;
          const find = (k) => idle[k]?.find((x) => x.id === a);
          let x;
          if ((x = find('resources'))) return +x.amount || 0;
          if ((x = find('generators'))) return +x.owned || 0;
          if ((x = find('upgrades'))) return x.bought ? 1 : 0;
          if ((x = find('milestones'))) return x.done ? 1 : 0;
          if ((x = find('prestiges'))) return +x.count || 0;
          return 0;
        }
        default: return undefined;
      }
    };
    return (name) => {
      if (!cache.has(name)) cache.set(name, read(name));
      return cache.get(name);
    };
  }

  add(id, by) {
    if (!(by > 0)) return;
    if (!this.float.get(id)) {
      // Whole numbers for platforms that keep them so: fractions wait until they make one.
      const sum = (this.carry.get(id) || 0) + by;
      by = Math.floor(sum + 1e-9);
      this.carry.set(id, sum - by);
      if (by <= 0) return;
    }
    this.oa.add(id, by);
  }

  setBest(id, v) {
    if (!this.float.get(id)) v = Math.floor(v + 1e-9);
    if (v <= (this.best.get(id) ?? 0)) return;
    this.best.set(id, v);
    this.oa.set(id, v);
  }

  unlock(id) {
    if (this.done.has(id)) return;
    this.done.add(id);
    this.oa.unlock(id);
  }
}
