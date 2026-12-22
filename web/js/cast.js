// Who the guests look like: the view's own variety, never the simulation's. Every guest of a kind
// is drawn from that kind's cast (several models), in colours from the ruleset's palettes (skin,
// hair, clothes...), a little taller or wider, maybe with glasses or a suitcase. All of it comes
// from the game's seed and the guest's id, so the same game always shows the same people. Named
// guests (a kind with a `pin-` line) look the same every time. The `look` lines are in
// docs/RULES.md (Varied guests); this module has no three.js in it, so it can be tested alone.

const words = (v) => String(v ?? '').split(/\s+/).filter(Boolean);
const hexOk = (h) => /^#?[0-9a-f]{6}$/i.test(h);
const hex = (h) => h.replace('#', '').toLowerCase();

// A dress map: which parts of a model are which (skin, hair, top...), as `role:x:y[@bone]` words:
// the cell (column x, row y) of the model's palette texture, in the grid the map gives, optionally
// only on the vertices that follow these bones (`@head`, `@torso,arm`: `arm` is also `arm-left`
// and `arm-right`), and not inside these regions of the mesh (`!face`: a box the map names, as
// the facial features drawn in the hair's colour). A model without a palette texture names its
// materials: `role:=Material`.
export function parseDress(text) {
  return words(text).map((t) => {
    const [rest, ...not] = t.split('!');
    const [main, bone] = rest.split('@');
    const [role, ...at] = main.split(':');
    if (!role || !at.length) return null;
    const bones = bone ? bone.split(',').filter(Boolean) : null;
    const unless = not.filter(Boolean);
    if (at[0].startsWith('=')) return { role, material: at.join(':').slice(1), bones, unless };
    const [x, y] = at.map(Number);
    if (!Number.isInteger(x) || !Number.isInteger(y)) return null;
    return { role, x, y, bones, unless };
  }).filter(Boolean);
}

// Whether a dress map entry covers a vertex that follows this bone and is at [x, y, z] (in the
// mesh's own coordinates), with the map's regions.
export function covers(entry, bone, p, regions = {}) {
  if (entry.bones && !(bone && entry.bones.some((b) => bone === b || bone.startsWith(`${b}-`)))) return false;
  return !entry.unless.some((name) => {
    const r = regions[name];
    return r && p[0] >= r[0] && p[1] >= r[1] && p[2] >= r[2] && p[0] <= r[3] && p[1] <= r[4] && p[2] <= r[5];
  });
}

// The variety a ruleset asks for, from its `look` lines (and the characters' dress map, a JSON file
// `{ "grid": [16, 4], "models": { "<model>": "skin:3:2 hair:7:3@head ..." } }`). `kinds` are the
// catalog's guests (id, model).
export function readCast(raw = {}, kinds = [], dressFile = null) {
  const lines = Object.entries(raw);
  const pools = {};
  const palettes = {};
  for (const [k, v] of lines) {
    if (k.startsWith('pool-')) pools[k.slice(5)] = words(v);
    if (k.startsWith('palette-')) palettes[k.slice(8)] = words(v);
  }
  // `@name` in a cast or a palette: that pool's models, or the colours of `palette-name`.
  const expand = (list, from, seen = new Set()) => list.flatMap((w) => {
    if (!w.startsWith('@')) return [w];
    const name = w.slice(1);
    if (seen.has(name) || !from[name]) return [];
    return expand(from[name], from, new Set([...seen, name]));
  });
  for (const k of Object.keys(palettes)) palettes[k] = expand(palettes[k], palettes).filter(hexOk).map(hex);

  const ids = new Set(kinds.map((g) => g.id));
  const casts = {};
  const pins = {};
  for (const g of kinds) casts[g.id] = g.model ? [g.model] : [];
  for (const [k, v] of lines) {
    if (k.startsWith('cast-') && ids.has(k.slice(5))) {
      const list = expand(words(v), pools);
      if (list.length) casts[k.slice(5)] = list;
    }
    if (k.startsWith('pin-') && ids.has(k.slice(4))) pins[k.slice(4)] = readPin(v);
  }

  // Accessories: `wear-<name> <model> <bone> <x:y:z:degrees:scale> <chance> [kind ...] [!model ...]`
  // (only these kinds, and never on these models: one with glasses of its own).
  const wear = {};
  for (const [k, v] of lines) {
    if (!k.startsWith('wear-')) continue;
    const [model, bone, place = '', chance, ...only] = words(v);
    if (!model || !bone) continue;
    const [x, y, z, deg, s] = place.split(':').map(Number);
    wear[k.slice(5)] = {
      name: k.slice(5), model, bone,
      x: x || 0, y: y || 0, z: z || 0, rot: ((deg || 0) * Math.PI) / 180, scale: s || 1,
      chance: chance === undefined || Number.isNaN(+chance) ? 0.2 : Math.min(1, Math.max(0, +chance)),
      kinds: only.some((w) => !w.startsWith('!')) ? new Set(only.filter((w) => !w.startsWith('!'))) : null,
      not: new Set(only.filter((w) => w.startsWith('!')).map((w) => w.slice(1))),
    };
  }

  // The dress map: the file's, then the look's own `dress-<model>` lines over it.
  const grid = words(raw['dress-grid']).map(Number);
  const dress = { grid: grid.length === 2 ? grid : dressFile?.grid || [16, 4], models: {}, regions: { ...dressFile?.regions } };
  for (const [m, text] of Object.entries(dressFile?.models || {})) dress.models[m] = parseDress(text);
  for (const [k, v] of lines) {
    if (k.startsWith('dress-region-')) {
      const box = words(v).map(Number);
      if (box.length === 6 && box.every(Number.isFinite)) dress.regions[k.slice(13)] = box;
    } else if (k.startsWith('dress-') && k !== 'dress-grid') dress.models[k.slice(6)] = parseDress(v);
  }

  // How much people differ in size and pace: `vary <height> <width> <pace>`, fractions either way.
  const [vh, vw, vp] = words(raw.vary).map(Number);
  const vary = {
    height: Number.isFinite(vh) ? Math.min(0.3, Math.abs(vh)) : 0.06,
    width: Number.isFinite(vw) ? Math.min(0.3, Math.abs(vw)) : 0.06,
    pace: Number.isFinite(vp) ? Math.min(0.5, Math.abs(vp)) : 0.08,
  };
  return { casts, pins, palettes, wear, dress, vary, kinds: new Map(kinds.map((g) => [g.id, g])) };
}

// `pin-<kind> [model:<m>] [<role>:<hex>]... [wear:<name>]... [size:<height>:<width>] [pace:<p>]`.
function readPin(text) {
  const pin = { model: null, colours: {}, wear: [], height: 1, width: 1, pace: 1 };
  for (const t of words(text)) {
    const [k, ...rest] = t.split(':');
    const v = rest.join(':');
    if (k === 'model') pin.model = v;
    else if (k === 'wear') pin.wear.push(v);
    else if (k === 'size') {
      const [h, w] = rest.map(Number);
      pin.height = h > 0 ? h : 1;
      pin.width = w > 0 ? w : pin.height;
    } else if (k === 'pace') pin.pace = +v > 0 ? +v : 1;
    else if (rest.length && hexOk(v)) pin.colours[k] = hex(v);
  }
  return pin;
}

// FNV-1a over the text, then mulberry32: a small, fast, well-spread generator, the same in every
// browser.
export function hashText(s) {
  let h = 0x811c9dc5;
  for (let i = 0; i < s.length; i++) {
    h ^= s.charCodeAt(i);
    h = Math.imul(h, 0x01000193) >>> 0;
  }
  return h >>> 0;
}

export function rng(seed) {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

// The roles a model has (skin, hair...), in the dress map's order.
export function rolesOf(cast, model) {
  return [...new Set((cast.dress.models[model] || []).map((d) => d.role))];
}

// How one guest looks: `{ model, colours: {role: hex}, height, width, pace, wear: [...], key }`.
// The same seed and guest id always give the same answer. A kind's own palette for a role
// (`palette-<role>-<kind>`) comes before the shared one (`palette-<role>`).
export function pickLook(cast, seed, guest) {
  const kind = cast.kinds.get(guest.kind);
  const pin = cast.pins[guest.kind];
  if (pin) {
    const model = pin.model || kind?.model || null;
    const wear = pin.wear.map((n) => cast.wear[n]).filter(Boolean);
    return finish({ model, colours: { ...pin.colours }, height: pin.height, width: pin.width, pace: pin.pace, wear });
  }
  const r = rng(hashText(`${seed}#${guest.id}`));
  // Always as many draws, in this order, whatever the ruleset has: one more palette or accessory
  // does not change the rest of a guest's look.
  const pick = (list) => {
    const x = r();
    return list.length ? list[Math.floor(x * list.length)] : null;
  };
  const list = cast.casts[guest.kind] || (kind?.model ? [kind.model] : []);
  const model = pick(list);
  const colours = {};
  const roles = rolesOf(cast, model);
  for (const role of roles) {
    const pal = cast.palettes[`${role}-${guest.kind}`] || cast.palettes[role] || [];
    let c = pick(pal);
    const again = r();
    // Clothes of one colour head to foot only when the palette leaves no other choice.
    const clothes = (k) => k !== 'skin' && k !== 'hair';
    if (c && clothes(role) && pal.length > 1 && Object.entries(colours).some(([k, v]) => v === c && clothes(k))) {
      c = pal[(pal.indexOf(c) + 1 + Math.floor(again * (pal.length - 1))) % pal.length];
    }
    if (c) colours[role] = c;
  }
  const { vary } = cast;
  const h = 1 + (r() * 2 - 1) * vary.height;
  // Width follows height a little (a tall person is not thinner), plus its own spread.
  const w = 1 + ((h - 1) * 0.4) + (r() * 2 - 1) * vary.width * 0.8;
  const pace = 1 + (r() * 2 - 1) * vary.pace;
  const wear = [];
  const taken = new Set();
  for (const a of Object.values(cast.wear)) {
    const x = r();
    if ((a.kinds && !a.kinds.has(guest.kind)) || a.not.has(model)) continue;
    if (x < a.chance && !taken.has(a.bone)) {
      wear.push(a);
      taken.add(a.bone);
    }
  }
  return finish({ model, colours, height: h, width: w, pace, wear });
}

function finish(look) {
  const cols = Object.keys(look.colours).sort().map((k) => `${k}:${look.colours[k]}`).join(',');
  look.key = `${look.model}|${cols}|${look.wear.map((a) => a.name).join(',')}`;
  return look;
}

// Every model a cast may draw (to load them all at the start), and the accessories'.
export function castModels(cast) {
  const out = new Set();
  for (const list of Object.values(cast.casts)) for (const m of list) out.add(m);
  for (const p of Object.values(cast.pins)) if (p.model) out.add(p.model);
  return out;
}

export function wearModels(cast) {
  return new Set(Object.values(cast.wear).map((a) => a.model));
}
