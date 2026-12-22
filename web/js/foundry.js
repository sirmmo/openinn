// One level of the inn as a Foundry VTT scene description (js/ofm-scene.js, format ofm-scene/1),
// for any ruleset: the rooms as floors in their colours, walls where an indoor room meets rock,
// the yard or nothing, the inner walls and doors, the front door, light at fires, lamps and
// candles, the furniture as props and the rooms' names as notes. With it a `3d` block for 3D
// Canvas (through ofm-map-canvas): the floors and the furniture as the ruleset's own models,
// placed and turned as the view places them, each level's floor height, the wall heights.
// Pure: no DOM, no three.js. One grid space is one cell: a 5-foot square.
//
// Models go out only with an open licence the ruleset states in its look, one line a folder or
// a model (the most precise wins):  licence-<folder or folder/model> <CC0 | CC-BY-4.0> <credit>
// e.g. `licence-kaykit CC0 KayKit Dungeon Pack by Kay Lousberg (https://www.kaylousberg.com)`.
// A model without one (bought art, anything unmarked) is never exported; nor is anything that is
// not a glTF model (pictures, sprites).

import { SCENE_FORMAT, mergeWalls, r3 } from './ofm-scene.js';

export const MARGIN = 1; // cells of ground round the inn
const CELL = 4; // the view's world units per cell (js/view.js)
const SIDES = [[0, -1], [1, 0], [0, 1], [-1, 0]]; // n e s w

// Light by what a unit is called (its id or its models): metres, as the games' torches.
export const LIGHTS = [
  [/fire|hearth|firepit|campfire/, { bright_m: 4.5, dim_m: 9, color: '#ff8a30', kind: 'fire' }],
  [/stove|oven|range|forge/, { bright_m: 3, dim_m: 6, color: '#ff9b40', kind: 'fire' }],
  [/torch/, { bright_m: 6, dim_m: 12, color: '#ff9b40', kind: 'torch' }],
  [/lantern|lamp|light/, { bright_m: 4.5, dim_m: 9, color: '#ffd08a', kind: 'lantern' }],
  [/candle|altar/, { bright_m: 1.5, dim_m: 3, color: '#ffc870', kind: 'candle' }],
];
const PROPS = [
  ['bed', 'bed'], ['bunk', 'bed'], ['table', 'table'], ['bench', 'table'], ['bar', 'table'], ['desk', 'table'],
  ['barrel', 'barrel'], ['keg', 'barrel'], ['cask', 'barrel'], ['crate', 'crate'], ['shelf', 'crate'], ['shelves', 'crate'],
  ['larder', 'crate'], ['chest', 'chest'], ['trunk', 'chest'], ['altar', 'altar'], ['well', 'well'], ['statue', 'statue'],
  ['pillar', 'pillar'], ['column', 'pillar'], ['stairs', 'stairs'], ['ladder', 'ladder'], ['hearth', 'hearth'], ['fire', 'hearth'],
];

// A model hint: `name` or `name:x:z:degrees:scale:y` parts (as js/view.js reads them).
export function parts(hint) {
  return String(hint || '').split(/\s+/).filter(Boolean).map((t) => {
    const [name, x, z, deg, k, y] = t.split(':');
    return { name, x: +x || 0, z: +z || 0, y: +y || 0, deg: +deg || 0, scale: +k || 1 };
  });
}

// What the export needs of the look (as js/view.js reads it).
export function lookOf(raw = {}) {
  const w = (k) => String(raw[k] || '').split(/\s+/).filter(Boolean);
  const num = (v, d) => (v === undefined || Number.isNaN(+v) ? d : +v);
  const [dir = 'kaykit', ext = 'gltf'] = w('models');
  const licences = new Map();
  for (const [k, v] of Object.entries(raw)) {
    if (!k.startsWith('licence-')) continue;
    const [licence, ...credit] = String(v || '').trim().split(/\s+/);
    if (licence) licences.set(k.slice(8), { licence, text: credit.join(' ') || null });
  }
  return {
    dir, ext, scale: num(w('scale')[0], 1), furniture: num(w('furniture')[0], 1), floorY: num(w('floor-y')[0], 0),
    level: num(w('level')[0], 7), levelName: raw.levelname || 'Level', licences, base: w('model-base')[0] || null,
  };
}

// A model's file under the page (models/…) and the licence line that covers it, or null.
export function modelFile(name, L) {
  if (!name || /\.(png|jpe?g|webp|gif|svg)$/i.test(name)) return null;
  const src = name.includes('/') ? `models/${name}${/\.\w+$/.test(name) ? '' : '.glb'}` : `models/${L.dir}/${name}.${L.ext}`;
  if (!/\.(glb|gltf)$/i.test(src)) return null;
  const path = src.slice('models/'.length).replace(/\.(glb|gltf)$/i, '');
  let best = null;
  for (const [prefix, lic] of L.licences) {
    if ((path === prefix || path.startsWith(`${prefix}/`)) && (!best || prefix.length > best.prefix.length)) best = { prefix, ...lic };
  }
  return best ? { src, credit: best.prefix, licence: best.licence, text: best.text } : null;
}

const k3 = (x, y, z) => `${x},${y},${z}`;

// Furniture turns its back to a wall when it has one (js/view.js facing): the yaw, three.js-wise.
function facing(x, y, z, dug) {
  const order = [[0, -1, 0], [-1, 0, Math.PI / 2], [1, 0, -Math.PI / 2], [0, 1, Math.PI]];
  for (const [dx, dy, ry] of order) if (!dug.has(k3(x + dx, y + dy, z))) return ry;
  return 0;
}

/**
 * The scene description of one level.
 * @param snap     the engine's view (grid, cells, walls, units)
 * @param catalog  the ruleset's catalog (inn, rooms, units, look)
 * @param opts     { level, title, link, base (where the page's models are, for the 3d block) }
 */
export function toFoundryScene(snap, catalog, { level = 0, title = null, link = null, base = null } = {}) {
  const L = lookOf(catalog.look || {});
  const [gw, gh, levels] = snap.grid;
  const rooms = new Map(catalog.rooms.map((r) => [r.id, r]));
  const unitsById = new Map(catalog.units.map((u) => [u.id, u]));
  const cells = snap.cells.filter((c) => c.z === level);
  if (!cells.length) throw new Error('Nothing is dug on this level.');
  const dug = new Set(snap.cells.map((c) => k3(c.x, c.y, c.z)));
  const outside = new Set(snap.cells.filter((c) => rooms.get(c.room)?.outdoor).map((c) => k3(c.x, c.y, c.z)));
  const indoor = new Set([...dug].filter((k) => !outside.has(k)));
  // inner walls by the edge they stand on, as an east or south side
  const edgeKey = (w) => (w.side === 'n' ? `${w.x},${w.y - 1},${w.z},s` : w.side === 'w' ? `${w.x - 1},${w.y},${w.z},e` : `${w.x},${w.y},${w.z},${w.side}`);
  const listed = new Set((snap.walls || []).map(edgeKey));
  const at = (v) => v + MARGIN;
  const [ex, ey] = catalog.inn.entrance || [-1, -1];

  const floors = [];
  const walls = [];
  for (const c of cells) {
    const room = rooms.get(c.room);
    const x = at(c.x), y = at(c.y);
    const f = { role: room?.outdoor ? 'grass' : 'floor', poly: [[x, y], [x + 1, y], [x + 1, y + 1], [x, y + 1]] };
    if (/^#?[0-9a-f]{6}$/i.test(room?.colour || '')) f.color = room.colour.startsWith('#') ? room.colour : `#${room.colour}`;
    floors.push(f);
    if (outside.has(k3(c.x, c.y, c.z))) continue;
    // an indoor cell's outer walls: towards rock, nothing or the yard, unless the walls list has
    // that edge (drawn below); the front door on the entrance's north edge
    SIDES.forEach(([dx, dy], d) => {
      if (indoor.has(k3(c.x + dx, c.y + dy, c.z))) return;
      const key = edgeKey({ x: c.x, y: c.y, z: c.z, side: 'nesw'[d] });
      if (dug.has(k3(c.x + dx, c.y + dy, c.z)) && listed.has(key)) return;
      const seg = [[x, y, x + 1, y], [x + 1, y, x + 1, y + 1], [x, y + 1, x + 1, y + 1], [x, y, x, y + 1]][d];
      const front = level === 0 && c.x === ex && c.y === ey && d === 0;
      walls.push({ c: seg, kind: front ? 'door' : 'wall' });
    });
  }
  for (const w of snap.walls || []) {
    if (w.z !== level) continue;
    const x = at(w.x), y = at(w.y);
    const seg = { n: [x, y, x + 1, y], e: [x + 1, y, x + 1, y + 1], s: [x, y + 1, x + 1, y + 1], w: [x, y, x, y + 1] }[w.side];
    if (seg) walls.push({ c: seg, kind: w.door ? 'door' : 'wall' });
  }

  // Furniture: props, light, and the models of the 3d block.
  const props = [];
  const lights = [];
  const models = [];
  const credits = {};
  const refused = new Set();
  const place = (name, cx, cy, yaw, k, y) => {
    const f = modelFile(name, L);
    if (!f) { refused.add(name); return; }
    credits[f.credit] ??= { licence: f.licence, text: f.text };
    models.push({ src: f.src, x: r3(cx), y: r3(cy), z: r3(y), rot: ((Math.round(-(yaw * 180) / Math.PI) % 360) + 360) % 360, scale: r3(k / CELL), credit: f.credit, name });
  };
  for (const c of cells) {
    const room = rooms.get(c.room);
    const finish = c.finish && room?.finishes?.find((f) => f.id === c.finish);
    for (const p of parts(finish ? finish.model : room?.floor)) {
      place(p.name, at(c.x) + 0.5 + p.x, at(c.y) + 0.5 + p.z, (p.deg * Math.PI) / 180, L.scale * p.scale, L.floorY / CELL + p.y);
    }
  }
  for (const u of snap.units || []) {
    if (u.z !== level) continue;
    const def = unitsById.get(u.unit);
    const hint = u.model ?? def?.model;
    const cx = at(u.x) + 0.5, cy = at(u.y) + 0.5;
    const yaw = facing(u.x, u.y, u.z, dug) - ((u.rot || 0) * Math.PI) / 2;
    for (const p of parts(hint)) {
      // a part's place in its cell, turned with the unit (three.js's turn about y)
      const ox = p.x * Math.cos(yaw) + p.z * Math.sin(yaw);
      const oz = -p.x * Math.sin(yaw) + p.z * Math.cos(yaw);
      place(p.name, cx + ox, cy + oz, yaw + (p.deg * Math.PI) / 180, L.furniture * p.scale, p.y);
    }
    const words = `${u.unit} ${def?.name || ''} ${hint || ''}`.toLowerCase();
    const light = LIGHTS.find(([re]) => re.test(words));
    if (light) lights.push({ x: r3(cx), y: r3(cy), ...light[1] });
    const prop = PROPS.find(([w]) => words.includes(w));
    props.push({ x: r3(cx), y: r3(cy), w: 0.8, h: 0.8, rot: (u.rot || 0) * 90, kind: prop ? prop[1] : 'thing' });
  }

  // The rooms' names, in the middle of each room's cells.
  const notes = [];
  const seen = new Set();
  for (const c of cells) {
    const k = k3(c.x, c.y, c.z);
    if (seen.has(k) || !c.room) continue;
    const group = [];
    const stack = [c];
    seen.add(k);
    while (stack.length) {
      const d = stack.pop();
      group.push(d);
      for (const [dx, dy] of SIDES) {
        const n = cells.find((e) => e.x === d.x + dx && e.y === d.y + dy && e.room === c.room);
        if (n && !seen.has(k3(n.x, n.y, n.z))) { seen.add(k3(n.x, n.y, n.z)); stack.push(n); }
      }
    }
    const mx = group.reduce((a, d) => a + d.x, 0) / group.length, my = group.reduce((a, d) => a + d.y, 0) / group.length;
    notes.push({ x: r3(at(mx) + 0.5), y: r3(at(my) + 0.5), text: rooms.get(c.room)?.name || c.room });
  }

  // Levels: drawn look.level world units apart, up or down (js/view.js levelY).
  const step = (L.level / CELL) * (catalog.inn.down ? -1 : 1);
  const lv = [];
  for (let z = 0; z < levels; z++) {
    const floor = r3(z * step) + 0; // no -0
    lv.push({ id: z, name: `${L.levelName} ${z + 1}`, floor, ceiling: r3(floor + Math.min(2, Math.abs(step) || 2)) });
  }
  const innName = snap.name || catalog.inn.name || 'Inn';
  const three = {
    base, credits, walls: { wall: 2, edge: 2, door: [0, 1.6] }, levels: lv, level, models,
    camera: { x: r3(gw / 2 + MARGIN), y: r3(gh + MARGIN + gh * 0.6), z: r3(Math.max(gw, gh) * 0.6), target: [r3(gw / 2 + MARGIN), r3(gh / 2 + MARGIN), 0] },
  };
  if (refused.size) three.left = [...refused].sort();
  return {
    format: SCENE_FORMAT,
    source: 'openinn',
    title: title || (levels > 1 ? `${innName} · ${L.levelName} ${level + 1}` : innName),
    ref: catalog.inn.id ? `${catalog.inn.id} ${L.levelName.toLowerCase()} ${level + 1}` : null,
    link,
    grid: { type: 'square', distance: 5, units: 'ft' },
    size: [gw + 2 * MARGIN, gh + 2 * MARGIN],
    ground: 'earth',
    floors,
    lines: [],
    walls: mergeWalls(walls),
    lights,
    props,
    notes,
    ...(base && models.length ? { '3d': three } : {}),
  };
}
