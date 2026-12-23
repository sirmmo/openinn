// The 3D inn: floors, walls and furniture on a grid of 4-unit cells, animated guests, an overlay
// for the GlassBox layers, and a camera you can drag, turn and zoom. Which models and colours,
// the ruleset says in its `look` block (docs/RULES.md); the rest is the same for every inn.

import * as THREE from 'three';
import { GLTFLoader } from '../vendor/jsm/loaders/GLTFLoader.js';
import { clone as cloneSkinned } from '../vendor/jsm/utils/SkeletonUtils.js';
import { readCast, pickLook, castModels, wearModels, covers } from './cast.js';
import { readCrew, frontSpot } from './crew.js';
import { walkGrid, route } from './walk.js';

export const CELL = 4;
const GUEST_SCALE = 2.6;
const TAU = Math.PI * 2;
const LAYER_COLOURS = [0xff9f1c, 0x4fc3f7, 0xe4572e, 0x9ccc65, 0xba68c8];

// A model hint: `name` or `name:x:z:degrees:scale:y` parts, separated by spaces (x, z and y in
// cells from the cell's centre on its floor), e.g. `table chair:0:-0.3:0 chair:0:0.3:180`. A name
// with a folder, `ruins/Statue_Fox`, comes from that folder of web/models/ (a .glb).
function parts(hint) {
  return (hint || '').split(/\s+/).filter(Boolean).map((t) => {
    const [name, x, z, deg, k, y] = t.split(':');
    return { name, x: +x || 0, z: +z || 0, y: +y || 0, rot: ((+deg || 0) * Math.PI) / 180, scale: +k || 1 };
  });
}

// The `look` block, with neutral defaults.
function readLook(raw = {}) {
  const w = (k) => (raw[k] || '').split(/\s+/).filter(Boolean);
  const num = (v, d) => (v === undefined || Number.isNaN(+v) ? d : +v);
  const hex = (v, d) => (v ? parseInt(v.replace('#', ''), 16) : d);
  const [dir = 'kaykit', ext = 'gltf'] = w('models');
  const [cdir = 'guests', cext = 'glb'] = w('characters');
  const [win, winEvery] = w('window');
  const [decor, decorEvery, dx, dy, dz] = w('decor');
  const [ent, entScale, entDeg, entOff] = w('entrance');
  const [sky, low] = w('light');
  const [grid1, grid2] = w('grid');
  return {
    dir, ext, cdir, cext,
    scale: num(w('scale')[0], 1),
    furniture: num(w('furniture')[0], 1),
    floorY: num(w('floor-y')[0], 0),
    wall: w('wall')[0],
    window: win ? { name: win, every: num(winEvery, 3) } : null,
    decor: decor ? { name: decor, every: num(decorEvery, 3), x: num(dx, 0), y: num(dy, 2), z: num(dz, 0.5) } : null,
    entrance: ent ? { name: ent, scale: num(entScale, 1), rot: (num(entDeg, 0) * Math.PI) / 180, back: num(entOff, 0) } : null,
    background: hex(w('background')[0], 0x17131f),
    ground: w('ground')[0] === 'none' ? null : hex(w('ground')[0], 0x2b2433),
    grid: [hex(grid1, 0x4a3f58), hex(grid2 || grid1, 0x3a3146)],
    edge: hex(w('edge')[0], 0x6b5c80),
    light: [hex(sky, 0xffe6c7), hex(low, 0x2a2238)],
    stars: num(w('stars')[0], 0),
    inner: num(w('inner')[0], 0.55),
    door: w('door')[0],
    level: num(w('level')[0], 7),
    // Covered outdoor rooms (a portico): columns on their open edges, and a canopy overhead.
    column: w('column')[0] ? { name: w('column')[0], scale: num(w('column')[1], 1) } : null,
    arch: w('arch')[0] ? { name: w('arch')[0], scale: num(w('arch')[1], 1) } : null,
    canopy: { colour: hex(w('canopy')[0], 0x6b5a4a), height: num(w('canopy')[1], 1.25) },
    seats: readSeats(raw),
  };
}

// `seats-<unit> x:z:degrees:y ...` lines: the chairs of a unit, one anchor per seat, in cells from
// the cell's centre as in model hints (before the unit turns). A seated guest faces `degrees` (0 is
// towards +z, the way a model part at 0 faces; left out, towards the cell's centre) and sits at
// height y (in cells; the seat's top, for guests whose `sit` clip sits on the floor). A fifth part
// `stand` makes it a place to stand at (a standing table, a bar rail): the guest stands there.
function readSeats(raw) {
  const out = {};
  for (const [key, line] of Object.entries(raw)) {
    if (!key.startsWith('seats-')) continue;
    out[key.slice(6)] = String(line || '').split(/\s+/).filter(Boolean).map((t) => {
      const [x, z, deg, y, how] = t.split(':');
      const rot = deg === undefined || deg === '' || Number.isNaN(+deg) ? null : (+deg * Math.PI) / 180;
      return { x: +x || 0, z: +z || 0, y: +y || 0, rot, pose: how === 'stand' ? 'idle' : 'sit' };
    });
  }
  return out;
}

// How far apart levels are drawn, and which way they go (set from the ruleset by View.load).
let levelStep = 0;

export function levelY(z = 0) {
  return z * levelStep;
}

export function cellCenter(x, y, z = 0) {
  return new THREE.Vector3(x * CELL + CELL / 2, levelY(z), y * CELL + CELL / 2);
}

const SIDES = { n: [0, -1], e: [1, 0], s: [0, 1], w: [-1, 0] };

export class View {
  constructor(canvas) {
    this.canvas = canvas;
    this.renderer = new THREE.WebGLRenderer({ canvas, antialias: true, preserveDrawingBuffer: false });
    this.renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
    this.renderer.shadowMap.enabled = true;
    this.renderer.shadowMap.type = THREE.PCFSoftShadowMap;
    this.scene = new THREE.Scene();
    this.scene.background = new THREE.Color(0x17131f);
    this.scene.fog = new THREE.Fog(0x17131f, 70, 140);
    this.camera = new THREE.PerspectiveCamera(40, 1, 0.5, 400);
    this.cam = { target: new THREE.Vector3(24, 0, 12), yaw: 0.35, pitch: 0.95, dist: 52 };

    this.hemi = new THREE.HemisphereLight(0xffe6c7, 0x2a2238, 1.1);
    this.scene.add(this.hemi);
    const sun = new THREE.DirectionalLight(0xfff1dd, 1.6);
    sun.position.set(-20, 40, 30);
    sun.castShadow = true;
    sun.shadow.mapSize.set(2048, 2048);
    Object.assign(sun.shadow.camera, { left: -60, right: 60, top: 60, bottom: -60, near: 1, far: 140 });
    this.sun = sun;
    this.scene.add(sun, sun.target);

    this.templates = {};
    this.clips = {};
    this.cells = new Map(); // "x,y,z" -> { group, room, walls }
    this.units = new Map(); // "x,y,z" -> { obj, unit }
    this.walls = new Map(); // "x,y,z,side" -> { obj, door }
    this.landings = new Map(); // "x,y,z" -> where stairs from the level before come out
    this.level = 0; // the level shown
    this.guests = new Map(); // id -> { obj, mixer, actions, moves, seat, ... }
    this.seats = new Map(); // guest id -> { key: "x,y,z" of the unit, unit, i: which anchor }
    this.overlay = new Map();
    this.layer = null;
    this.hints = new THREE.Group();
    this.scene.add(this.hints);
    this.clock = new THREE.Clock();
    this.tickTime = 0.25; // seconds per engine tick, set by the page
    this.sinceTick = 0;
    // Varied guests (cast.js): drawn from the game's seed and each guest's id; the page sets
    // both (setSeed, setVariety). Off, every guest of a kind is its one model, as it comes.
    this.seed = '';
    this.varied = true;
    this.dressed = new Map(); // "model|mesh|colours" -> a geometry with the colours in it
    this.dressMats = new Map(); // material uuid -> its copy that takes vertex colours
    this.parts = new Map(); // "model|mesh" -> which vertex is which part (skin, hair...)
    this.pixels = new Map(); // a palette texture's image -> its pixels
    // The crew at work (the snapshot's `staff`): drawn like guests, walking the walk grid
    // (walk.js) between their stations, the pass and the guests they serve. The page can hide them.
    this.staff = new Map(); // member id -> { obj, body, mixer, actions, moves, data, goal, ... }
    this.showStaff = true;
    this.walks = new Map(); // level -> { key, grid }
    this.boxes = new Map(); // model name -> its bounding box, as loaded

    const hover = new THREE.Mesh(
      new THREE.PlaneGeometry(CELL * 0.96, CELL * 0.96).rotateX(-Math.PI / 2),
      new THREE.MeshBasicMaterial({ color: 0xfff3b0, transparent: true, opacity: 0.35, depthWrite: false }),
    );
    hover.visible = false;
    hover.renderOrder = 3;
    this.hover = hover;
    this.scene.add(hover);

    this.raycaster = new THREE.Raycaster();
    this.ground = new THREE.Plane(new THREE.Vector3(0, 1, 0), 0);
    this.resize();
    window.addEventListener('resize', () => this.resize());
    this.renderer.setAnimationLoop(() => this.frame());
  }

  async load(catalog, onProgress) {
    this.catalog = catalog;
    const { inn } = catalog;
    const look = readLook(catalog.look);
    this.look = look;
    this.scene.background.set(look.background);
    this.scene.fog.color.set(look.background);
    this.hemi.color.set(look.light[0]);
    this.hemi.groundColor.set(look.light[1]);
    const loader = new GLTFLoader();
    levelStep = look.level * (inn.down ? -1 : 1);
    this.grid = [inn.width, inn.height, inn.levels];
    const names = new Set([look.column?.name, look.arch?.name, look.wall, look.window?.name, look.decor?.name, look.entrance?.name, look.door].filter(Boolean));
    // Floors (a room's own and the finishes it can have) cast no shadows.
    const floors = new Set();
    for (const r of catalog.rooms) {
      for (const hint of [r.floor, ...(r.finishes || []).map((f) => f.model)]) for (const p of parts(hint)) floors.add(p.name);
    }
    for (const n of floors) names.add(n);
    for (const u of catalog.units) for (const p of parts(u.model)) names.add(p.name);
    // Who the guests can be (cast.js): every model of every cast, and what they may wear.
    let dressFile = null;
    if (catalog.look?.dress) {
      try {
        const r = await fetch(`models/${look.cdir}/${catalog.look.dress}`);
        if (r.ok) dressFile = await r.json();
      } catch (e) {
        console.warn('no dress map', e);
      }
    }
    // The crew (people, `crew` in a staff block) are cast like guests: their kinds share the
    // look's cast-, palette-, pin- and wear- lines.
    this.crewLook = readCrew(catalog.look);
    const crewKinds = (catalog.craft?.staff || []).filter((k) => k.crew).map((k) => ({ id: k.id, model: null }));
    this.cast = readCast(catalog.look, [...catalog.guests, ...crewKinds], dressFile);
    const fallback = this.crewLook.models.length ? this.crewLook.models : [...castModels(this.cast)].slice(0, 1);
    for (const k of crewKinds) if (!this.cast.casts[k.id]?.length && !this.cast.pins[k.id]) this.cast.casts[k.id] = fallback;
    const carry = this.crewLook.carry?.model;
    const guests = new Set([...catalog.guests.map((g) => g.model), ...castModels(this.cast), ...wearModels(this.cast), carry].filter(Boolean));
    const jobs = [
      // A name with a folder (`ruins/Statue_Fox`) is a model of another pack: web/models/ruins/Statue_Fox.glb.
      ...[...names].map((m) => [m, m.includes('/') ? `models/${m}${/\.\w+$/.test(m) ? '' : '.glb'}` : `models/${look.dir}/${m}.${look.ext}`]),
      ...[...guests].map((m) => [m, `models/${look.cdir}/${m}.${look.cext}`]),
    ];
    let done = 0;
    await Promise.all(jobs.map(async ([name, url]) => {
      try {
        const gltf = await loader.loadAsync(url);
        gltf.scene.traverse((o) => {
          if (o.isMesh) {
            o.castShadow = !floors.has(name);
            o.receiveShadow = true;
          }
        });
        this.templates[name] = gltf.scene;
        if (gltf.animations.length) this.clips[name] = gltf.animations;
      } catch (e) {
        console.warn('missing model', name, e);
      }
      onProgress?.(++done / jobs.length);
    }));

    this.base = new THREE.Group(); // the ground and the grid, moved to the level shown
    this.scene.add(this.base);
    this.setGrid(this.grid);
    if (look.stars) this.scene.add(starfield(look.stars, inn.width * CELL, inn.height * CELL));

    // The way in (stairs, a door), on the north edge of the entrance cell.
    const [ex, ey] = inn.entrance;
    const door = look.entrance && this.model(look.entrance.name);
    if (door) {
      door.scale.setScalar(look.scale * look.entrance.scale);
      door.rotation.y = look.entrance.rot;
      // On the north edge, moved back (north) by `back` cells.
      door.position.copy(cellCenter(ex, ey)).add(new THREE.Vector3(0, 0, -CELL / 2 - look.entrance.back * CELL));
      this.scene.add(door);
      this.entranceObj = door;
    }
    this.cam.target.copy(cellCenter(ex, ey + 2));
  }

  // The ground all around the diggable grid (rock, or nothing), and a faint grid over it; the
  // grid's size is the game's (the endless mode's is larger).
  setGrid([gw, gh, levels]) {
    const { look } = this;
    this.grid = [gw, gh, levels];
    this.base.clear();
    const w = gw * CELL;
    const h = gh * CELL;
    if (look.ground !== null) {
      // A rectangle with a hole at every stairwell going down from the level shown.
      const shape = new THREE.Shape();
      shape.moveTo(-40, -40).lineTo(w + 40, -40).lineTo(w + 40, h + 40).lineTo(-40, h + 40).lineTo(-40, -40);
      for (const k of this.shafts || []) {
        const [x, y, z] = k.split(',').map(Number);
        if (z !== this.level) continue;
        const hole = new THREE.Path();
        hole.moveTo(x * CELL, y * CELL).lineTo(x * CELL, (y + 1) * CELL).lineTo((x + 1) * CELL, (y + 1) * CELL).lineTo((x + 1) * CELL, y * CELL).lineTo(x * CELL, y * CELL);
        shape.holes.push(hole);
      }
      // The shape is drawn in x and z (as its y), then laid flat.
      const rock = new THREE.Mesh(
        new THREE.ShapeGeometry(shape).rotateX(Math.PI / 2),
        new THREE.MeshStandardMaterial({ color: look.ground, roughness: 1, side: THREE.DoubleSide }),
      );
      rock.position.y = -0.15;
      rock.receiveShadow = true;
      this.base.add(rock);
    }
    const grid = new THREE.GridHelper(Math.max(w, h), Math.max(gw, gh), look.grid[0], look.grid[1]);
    grid.position.set(Math.max(w, h) / 2, -0.1, Math.max(w, h) / 2);
    this.base.add(grid);
    const edge = new THREE.LineSegments(
      new THREE.EdgesGeometry(new THREE.BoxGeometry(w, 0.01, h)),
      new THREE.LineBasicMaterial({ color: look.edge }),
    );
    edge.position.set(w / 2, -0.08, h / 2);
    this.base.add(edge);
  }

  // Shows one level: the others are hidden, the ground and the camera move to it.
  setLevel(z) {
    const moved = this.level !== z;
    this.level = z;
    if (moved && this.shafts?.size) this.setGrid(this.grid);
    this.base.position.y = levelY(z);
    if (this.entranceObj) this.entranceObj.visible = z === 0;
    const on = (k) => +k.split(',')[2] === z;
    for (const [k, c] of this.cells) c.group.visible = on(k);
    for (const [k, u] of this.units) {
      u.obj.visible = on(k);
      u.mark.visible = on(k) && u.combos.length > 0;
    }
    for (const [k, w] of this.walls) w.obj.visible = on(k);
    for (const [k, m] of this.landings) m.visible = on(k);
    for (const v of this.guests.values()) v.obj.visible = v.data?.z === z;
    for (const v of this.staff.values()) v.obj.visible = v.level === z;
    this.cam.target.y = levelY(z);
    this.drawOverlay();
  }

  model(name) {
    const t = this.templates[name];
    return t ? t.clone(true) : null;
  }

  // A model hint's parts in one group, scaled; null when none of them is loaded.
  assemble(hint, scale) {
    const g = new THREE.Group();
    for (const p of parts(hint)) {
      const m = this.model(p.name);
      if (!m) continue;
      m.position.set(p.x * CELL, p.y * CELL, p.z * CELL);
      m.rotation.y = p.rot;
      m.scale.setScalar(scale * p.scale);
      g.add(m);
    }
    return g.children.length ? g : null;
  }

  resize() {
    const w = this.canvas.clientWidth || window.innerWidth;
    const h = this.canvas.clientHeight || window.innerHeight;
    this.renderer.setSize(w, h, false);
    this.camera.aspect = w / h;
    this.camera.updateProjectionMatrix();
  }

  // ---------- the inn ----------

  sync(view) {
    if (view.grid.join() !== this.grid.join()) this.setGrid(view.grid);
    const dug = new Set(view.cells.map((c) => `${c.x},${c.y},${c.z}`));
    // Outdoor rooms (a terrace, a yard, a portico) have no walls of their own; a room indoors
    // has its outer wall towards them, except where a wall or door of the walls list stands on
    // that edge (it is drawn there). A covered one has a canopy, and columns on its open edges.
    const rooms = new Map(this.catalog.rooms.map((r) => [r.id, r]));
    const outside = new Set(view.cells.filter((c) => rooms.get(c.room)?.outdoor).map((c) => `${c.x},${c.y},${c.z}`));
    const edges = new Set((view.walls || []).map((w) => `${w.x},${w.y},${w.z},${w.side}`));
    const indoor = new Set([...dug].filter((k) => !outside.has(k)));
    const seenCells = new Set();
    for (const c of view.cells) {
      const k = `${c.x},${c.y},${c.z}`;
      seenCells.add(k);
      let walls = outside.has(k) ? 0 : this.wallMask(c.x, c.y, c.z, outside.size ? indoor : dug);
      if (outside.size && !outside.has(k)) {
        [['n', 0, -1], ['e', 1, 0], ['s', 0, 1], ['w', -1, 0]].forEach(([side, dx, dy], d) => {
          const key = side === 'n' ? `${c.x},${c.y - 1},${c.z},s` : side === 'w' ? `${c.x - 1},${c.y},${c.z},e` : `${c.x},${c.y},${c.z},${side}`;
          if (outside.has(`${c.x + dx},${c.y + dy},${c.z}`) && edges.has(key)) walls &= ~(1 << d);
        });
      }
      // A covered cell's open edges (to undug cells): bits as in wallMask, from bit 4 up.
      if (outside.has(k) && rooms.get(c.room)?.covered) walls = 16 | (this.wallMask(c.x, c.y, c.z, dug) << 5);
      const cur = this.cells.get(k);
      const finish = c.finish || null;
      if (cur && cur.room === c.room && cur.walls === walls && cur.finish === finish) continue;
      if (cur) this.scene.remove(cur.group);
      const g = this.cellGroup(c, walls);
      g.visible = c.z === this.level;
      this.scene.add(g);
      if (!cur) this.pop(g);
      this.cells.set(k, { group: g, room: c.room, walls, finish });
    }
    for (const [k, v] of this.cells) {
      if (!seenCells.has(k)) {
        this.scene.remove(v.group);
        this.cells.delete(k);
      }
    }
    // Inner walls and doors.
    const seenWalls = new Set();
    for (const w of view.walls) {
      const k = `${w.x},${w.y},${w.z},${w.side}`;
      seenWalls.add(k);
      const cur = this.walls.get(k);
      if (cur && cur.door === w.door) continue;
      if (cur) this.scene.remove(cur.obj);
      const obj = this.innerWall(w);
      obj.visible = w.z === this.level;
      this.scene.add(obj);
      this.pop(obj);
      this.walls.set(k, { obj, door: w.door });
    }
    for (const [k, v] of this.walls) {
      if (!seenWalls.has(k)) {
        this.scene.remove(v.obj);
        this.walls.delete(k);
      }
    }
    // Units, and where stairs come out on the next level.
    const stairs = new Set(this.catalog.units.filter((u) => u.stairs).map((u) => u.id));
    const seen = new Set();
    const landings = new Set();
    for (const u of view.units) {
      const k = `${u.x},${u.y},${u.z}`;
      seen.add(k);
      if (stairs.has(u.unit)) landings.add(`${u.x},${u.y},${u.z + 1}`);
      let cur = this.units.get(k);
      if (!cur || cur.unit !== u.unit) {
        if (cur) this.scene.remove(cur.obj, cur.mark);
        const obj = this.assemble(u.model, this.look.furniture) || new THREE.Mesh(new THREE.BoxGeometry(2, 2, 2), new THREE.MeshStandardMaterial({ color: 0xaa8866 }));
        obj.position.copy(cellCenter(u.x, u.y, u.z));
        const mark = comboMark();
        mark.position.copy(cellCenter(u.x, u.y, u.z)).add(new THREE.Vector3(0, 3.4, 0));
        this.scene.add(obj, mark);
        this.pop(obj);
        cur = { obj, mark, unit: u.unit, base: this.facing(u.x, u.y, u.z, dug), rot: -1, combos: [] };
        this.units.set(k, cur);
      }
      // Turned a quarter at a time, clockwise seen from above.
      if (cur.rot !== (u.rot || 0)) {
        cur.rot = u.rot || 0;
        cur.obj.rotation.y = cur.base - (cur.rot * Math.PI) / 2;
      }
      cur.combos = u.combos || [];
      cur.obj.visible = u.z === this.level;
      cur.mark.visible = cur.obj.visible && cur.combos.length > 0;
    }
    for (const [k, v] of this.units) {
      if (!seen.has(k)) {
        this.scene.remove(v.obj, v.mark);
        this.units.delete(k);
      }
    }
    for (const k of landings) {
      if (this.landings.has(k)) continue;
      const [x, y, z] = k.split(',').map(Number);
      const m = landingMark();
      m.position.copy(cellCenter(x, y, z)).setY(levelY(z) + 0.12);
      m.visible = z === this.level;
      this.scene.add(m);
      this.landings.set(k, m);
    }
    for (const [k, m] of this.landings) {
      if (!landings.has(k)) {
        this.scene.remove(m);
        this.landings.delete(k);
      }
    }
    // Stairs going down open a shaft: their cell has no floor, the ground a hole.
    if (this.catalog.inn.down) {
      const shafts = new Set(view.units.filter((u) => stairs.has(u.unit)).map((u) => `${u.x},${u.y},${u.z}`));
      for (const [k, c] of this.cells) {
        c.group.traverse((o) => { if (o.userData.floor) o.visible = !shafts.has(k); });
      }
      const key = [...shafts].sort().join(';');
      if (key !== this.shaftsKey) {
        this.shafts = shafts;
        this.shaftsKey = key;
        this.setGrid(this.grid);
      }
    }
    this.syncGuests(view);
    this.view = view;
    this.syncStaff(view);
    this.drawOverlay();
  }

  // Bit d set when the neighbour in direction d (0 north, 1 east, 2 south, 3 west) is undug.
  wallMask(x, y, z, dug) {
    let m = 0;
    [[0, -1], [1, 0], [0, 1], [-1, 0]].forEach(([dx, dy], d) => {
      if (!dug.has(`${x + dx},${y + dy},${z}`)) m |= 1 << d;
    });
    return m;
  }

  // An inner wall or door, on the east or south side of its cell.
  innerWall(w) {
    const { look } = this;
    const obj = new THREE.Group();
    const m = this.model(w.door ? look.door || look.wall : look.wall);
    if (m) {
      m.scale.setScalar(look.scale);
      m.scale.y = look.scale * look.inner;
      obj.add(m);
    }
    const [dx, dy] = SIDES[w.side];
    obj.position.copy(cellCenter(w.x, w.y, w.z)).add(new THREE.Vector3((dx * CELL) / 2, 0, (dy * CELL) / 2));
    obj.rotation.y = dx ? Math.PI / 2 : 0;
    return obj;
  }

  cellGroup(c, walls) {
    const g = new THREE.Group();
    const room = this.catalog.rooms.find((r) => r.id === c.room);
    const { look } = this;
    if (walls & 16) {
      // A covered outdoor cell: its floor, a canopy, eaves and columns on the open edges.
      const open = walls >> 5;
      walls = 0;
      this.canopy(g, open);
    }
    const finish = c.finish && room?.finishes?.find((f) => f.id === c.finish);
    const floor = this.assemble(finish ? finish.model : room?.floor, look.scale);
    if (floor) {
      floor.position.y = look.floorY;
      floor.userData.floor = true;
      g.add(floor);
    }
    const tint = new THREE.Mesh(
      new THREE.PlaneGeometry(CELL, CELL).rotateX(-Math.PI / 2),
      new THREE.MeshBasicMaterial({ color: room?.colour || '#888', transparent: true, opacity: 0.13, depthWrite: false }),
    );
    tint.position.y = 0.07;
    g.add(tint);
    const { entrance } = this.catalog.inn;
    const isEntrance = c.x === entrance[0] && c.y === entrance[1] && c.z === 0;
    for (let d = 0; d < 4; d++) {
      if (!(walls & (1 << d))) continue;
      if (isEntrance && d === 0) continue; // the way in
      const back = d === 0 || d === 3; // full height away from the camera, low in front
      const win = look.window && back && (c.x * 5 + c.y * 3 + d) % look.window.every === 0;
      const w = this.model(win ? look.window.name : look.wall);
      if (!w) continue;
      w.scale.setScalar(look.scale);
      w.scale.y = look.scale * (back ? 1 : 0.22);
      const off = [[0, -CELL / 2], [CELL / 2, 0], [0, CELL / 2], [-CELL / 2, 0]][d];
      w.position.set(off[0], 0, off[1]);
      w.rotation.y = d % 2 ? Math.PI / 2 : 0;
      g.add(w);
      const dec = look.decor;
      if (dec && back && d === 0 && (c.x + c.y) % dec.every === 0) {
        const t = this.model(dec.name);
        if (t) {
          t.position.set(dec.x, dec.y, -CELL / 2 + dec.z);
          g.add(t);
        }
      }
    }
    g.position.copy(cellCenter(c.x, c.y, c.z));
    return g;
  }

  // The roof of a covered outdoor cell (a portico): a see-through canopy over the cell, an eave
  // along each open edge, and a column at each end of it (the look's `column` model, or a post).
  canopy(g, open) {
    const { look } = this;
    const h = look.canopy.height * CELL;
    const mat = new THREE.MeshStandardMaterial({ color: look.canopy.colour, roughness: 0.9, transparent: true, opacity: 0.3, depthWrite: false });
    const roof = new THREE.Mesh(new THREE.BoxGeometry(CELL, 0.15, CELL), mat);
    roof.position.y = h;
    roof.renderOrder = 4;
    g.add(roof);
    const solid = new THREE.MeshStandardMaterial({ color: look.canopy.colour, roughness: 0.9 });
    const sides = [[0, -1], [1, 0], [0, 1], [-1, 0]];
    for (let d = 0; d < 4; d++) {
      if (!(open & (1 << d))) continue;
      const [dx, dz] = sides[d];
      const eave = new THREE.Mesh(new THREE.BoxGeometry(dx ? 0.5 : CELL, 0.35, dx ? CELL : 0.5), solid);
      eave.position.set((dx * (CELL - 0.5)) / 2, h, (dz * (CELL - 0.5)) / 2);
      eave.castShadow = true;
      g.add(eave);
      // An arch between the two columns (the look's `arch` model, its span along x): an arcade.
      const arch = look.arch && this.model(look.arch.name);
      if (arch) {
        arch.scale.setScalar(look.scale * look.arch.scale);
        arch.rotation.y = dx ? Math.PI / 2 : 0;
        arch.position.set((dx * CELL * 0.9) / 2, 0, (dz * CELL * 0.9) / 2);
        g.add(arch);
      }
      // Columns at the edge's two ends (a neighbour along the edge draws its own: they meet).
      for (const s of [-1, 1]) {
        const x = dx ? (dx * CELL) / 2 * 0.9 : (s * CELL) / 2 * 0.9;
        const z = dz ? (dz * CELL) / 2 * 0.9 : (s * CELL) / 2 * 0.9;
        const m = look.column && this.model(look.column.name);
        let col;
        if (m) {
          col = m;
          col.scale.setScalar(look.scale * look.column.scale);
        } else {
          col = new THREE.Mesh(new THREE.CylinderGeometry(0.18, 0.22, h, 10), solid);
          col.position.y = h / 2;
          col.castShadow = true;
        }
        const holder = new THREE.Group();
        holder.add(col);
        holder.position.set(x, 0, z);
        g.add(holder);
      }
    }
  }

  // Furniture turns its back to a wall when it has one.
  facing(x, y, z, dug) {
    const order = [[0, -1, 0], [-1, 0, Math.PI / 2], [1, 0, -Math.PI / 2], [0, 1, Math.PI]];
    for (const [dx, dy, ry] of order) if (!dug.has(`${x + dx},${y + dy},${z}`)) return ry;
    return 0;
  }

  pop(obj) {
    obj.userData.pop = 0;
    obj.scale.multiplyScalar(0.01);
    obj.userData.popScale = obj.scale.clone().multiplyScalar(100);
  }

  // ---------- guests ----------

  syncGuests(view) {
    this.assignSeats(view);
    const seen = new Set();
    // Guests sharing a cell stand evenly around it (those on a chair aside).
    const slots = new Map();
    const count = new Map();
    for (const g of view.guests) {
      if (this.seats.has(g.id)) continue;
      const k = `${g.x},${g.y},${g.z}`;
      slots.set(g.id, count.get(k) || 0);
      count.set(k, (count.get(k) || 0) + 1);
    }
    const walk = Math.max(0.05, this.tickTime - 0.25); // time to reach a chair within the tick
    for (const g of view.guests) {
      seen.add(g.id);
      let v = this.guests.get(g.id);
      const seat = this.seats.get(g.id);
      const pose = seat && this.seatPose(seat, g);
      const spot = pose ? pose.pos : this.guestSpot(g, slots.get(g.id), count.get(`${g.x},${g.y},${g.z}`));
      const seatId = seat ? `${seat.key}#${seat.i}` : null;
      const fresh = !v;
      if (fresh) {
        v = this.makeGuest(g);
        if (!v) continue;
        this.guests.set(g.id, v);
      }
      // New, or taking the stairs: no gliding between levels.
      if (fresh || v.data.z !== g.z) {
        v.obj.position.copy(spot);
        v.moves = [{ to: spot, dur: 0, play: pose ? pose.play : g.busy ? 'sit' : 'idle', rot: pose?.rot }];
      } else if (pose && v.seat === seatId) {
        // On their chair already (or still on the way to it).
        if (!v.moves.length) v.moves = [{ to: spot, dur: 0.15, play: pose.play, rot: pose.rot }];
      } else {
        v.moves = [];
        const from = v.obj.position.clone();
        if (v.seat) {
          // Off the chair first, where it stands.
          from.y = levelY(v.data.z);
          v.moves.push({ to: from.clone(), dur: 0.12, play: 'idle' });
        }
        if (pose) {
          // To the chair on foot, then up onto it, facing the table.
          const foot = spot.clone().setY(levelY(g.z));
          // A brisker walker is there a little sooner (never later than the tick allows).
          v.moves.push({ to: foot, dur: walk * Math.min(1, 1 / (v.look?.pace || 1)), play: from.distanceTo(foot) > 0.2 ? 'walk' : 'idle', rot: 'travel' });
          v.moves.push({ to: spot, dur: 0.18, play: pose.play, rot: pose.rot });
        } else {
          const moving = from.distanceTo(spot) > 0.2;
          v.moves.push({ to: spot, dur: this.tickTime, play: g.busy ? 'sit' : moving ? 'walk' : 'idle', rot: moving ? 'travel' : undefined });
        }
      }
      v.seat = seatId;
      v.obj.visible = g.z === this.level;
      v.busy = g.busy;
      v.mood = g.mood;
      v.data = g;
      v.ring.material.color.setHSL(0.33 * g.mood, 0.75, 0.5);
    }
    for (const [id, v] of this.guests) {
      if (!seen.has(id)) {
        this.scene.remove(v.obj);
        this.guests.delete(id);
      }
    }
    this.sinceTick = 0;
  }

  // The engine's seat numbers (the `seating` op: [{ guest, slot }]), so that a guest holding a seat
  // sits on that seat's chair (its anchor in `seats-<unit>`) rather than the nearest free one: a page
  // that says who sits beside whom (a story layer) and draws them there. null: the nearest, as before.
  setSeatSlots(list) {
    this.slots = list ? new Map(list.map((s) => [s.guest, s.slot])) : null;
  }

  // Who sits where. A guest served at a unit whose look has `seats-<unit>` anchors, or back at the
  // unit whose seat they hold for the visit (`seat`, at units that `hold` seats), takes the free chair
  // nearest them, and keeps it while they stay in that cell: two guests never share one, and a
  // guest lingering after being served gives theirs up only to one being served or holding a seat.
  assignSeats(view) {
    const byId = new Map(view.guests.map((g) => [g.id, g]));
    const cellOf = (g) => `${g.x},${g.y},${g.z}`;
    const holds = (g) => !!g && (!!g.busy || (!!g.seat && g.seat.join() === cellOf(g)));
    for (const [id, s] of this.seats) {
      const g = byId.get(id);
      const u = this.units.get(s.key);
      if (!g || cellOf(g) !== s.key || !u || u.unit !== s.unit || s.i >= (this.look.seats[u.unit]?.length || 0)) this.seats.delete(id);
    }
    const taken = new Map(); // unit key -> Map(anchor -> guest id)
    const usedAt = (key) => taken.get(key) || taken.set(key, new Map()).get(key);
    for (const [id, s] of this.seats) usedAt(s.key).set(s.i, id);
    for (const g of view.guests) {
      if (!holds(g) || this.seats.has(g.id)) continue;
      const key = cellOf(g);
      const u = this.units.get(key);
      const anchors = u && this.look.seats[u.unit];
      if (!anchors?.length) continue;
      const used = usedAt(key);
      let free = anchors.map((_, i) => i).filter((i) => !used.has(i));
      if (!free.length) {
        // Every chair taken: one guest who has been served already stands up.
        const idle = [...used].find(([, id]) => !holds(byId.get(id)));
        if (!idle) continue;
        used.delete(idle[0]);
        this.seats.delete(idle[1]);
        free = [idle[0]];
      }
      const at = this.guests.get(g.id)?.obj.position || cellCenter(g.x, g.y, g.z);
      const near = (i) => this.seatPose({ key, unit: u.unit, i }, g).pos.distanceToSquared(at);
      // The engine's number for the seat they hold (setSeatSlots), when the page passes it.
      const want = this.slots?.get(g.id);
      const i = want !== undefined && free.includes(want) ? want : free.reduce((a, b) => (near(b) < near(a) ? b : a));
      used.set(i, g.id);
      this.seats.set(g.id, { key, unit: u.unit, i });
    }
  }

  // Where a seat anchor is in the world, turned with its unit, and which way its guest faces.
  seatPose(seat, g) {
    const u = this.units.get(seat.key);
    const a = this.look.seats[seat.unit][seat.i];
    const th = u.obj.rotation.y;
    const [c, s] = [Math.cos(th), Math.sin(th)];
    const [lx, lz] = [a.x * CELL, a.z * CELL];
    const centre = cellCenter(g.x, g.y, g.z);
    const pos = centre.clone().add(new THREE.Vector3(lx * c + lz * s, a.y * CELL, -lx * s + lz * c));
    const rot = a.rot === null ? Math.atan2(centre.x - pos.x, centre.z - pos.z) : th + a.rot;
    return { pos, rot, play: a.pose };
  }

  // The page's game seed: the guests' looks follow it (and the guest ids).
  setSeed(seed) {
    seed = String(seed ?? '');
    if (seed === this.seed) return;
    this.seed = seed;
    // Another game: its guests are made anew at the next sync.
    for (const v of this.guests.values()) this.scene.remove(v.obj);
    this.guests.clear();
    this.clearStaff();
  }

  // Varied guests on or off (a setting of the page).
  setVariety(on) {
    if (!!on === this.varied) return;
    this.varied = !!on;
    this.redrawGuests();
  }

  // Every guest made again, where they are, as they now look.
  redrawGuests() {
    for (const v of this.guests.values()) this.scene.remove(v.obj);
    this.guests.clear();
    if (this.view && this.catalog) this.syncGuests(this.view);
  }

  // How a guest looks (cast.js): their model, colours, size, pace and what they wear; with
  // variety off, or for a model that did not load, their kind's model as it comes.
  guestLook(g, kind) {
    const plain = { model: kind?.model, colours: {}, height: 1, width: 1, pace: 1, wear: [] };
    if (!this.varied || !this.cast) return plain;
    const look = pickLook(this.cast, this.seed, g);
    return this.templates[look.model] ? look : { ...plain, height: look.height, width: look.width, pace: look.pace };
  }

  makeGuest(g) {
    const kind = this.catalog.guests.find((k) => k.id === g.kind);
    const look = this.guestLook(g, kind);
    const t = this.templates[look.model];
    if (!t) return null;
    const obj = new THREE.Group();
    const body = cloneSkinned(t);
    // Taller or shorter, wider or narrower, from the feet (or the seat) up: a seated guest's
    // hips stay on the seat.
    body.scale.set(GUEST_SCALE * look.width, GUEST_SCALE * look.height, GUEST_SCALE * look.width);
    if (Object.keys(look.colours).length) this.dress(t, body, look);
    // What they wear or carry: on a bone of the model (glasses on the head), or on the floor
    // beside them (`floor`: a suitcase), which stays on the floor when they sit.
    const floor = [];
    for (const a of look.wear) {
      const bone = a.bone === 'floor' ? obj : body.getObjectByName(a.bone);
      const m = bone && this.model(a.model);
      if (!m) continue;
      const k = a.bone === 'floor' ? GUEST_SCALE * look.width : 1;
      m.position.set(a.x * k, a.y * k, a.z * k);
      m.rotation.y = a.rot;
      m.scale.setScalar(a.scale * k);
      m.traverse((o) => { if (o.isMesh) o.castShadow = true; });
      bone.add(m);
      if (a.bone === 'floor') floor.push({ obj: m, y: a.y * k });
    }
    obj.add(body);
    const ring = new THREE.Mesh(
      new THREE.RingGeometry(0.75, 1.0, 24).rotateX(-Math.PI / 2),
      new THREE.MeshBasicMaterial({ color: 0x66cc66, transparent: true, opacity: 0.85, depthWrite: false }),
    );
    ring.position.y = 0.12;
    obj.add(ring);
    obj.traverse((o) => { o.userData.guest = g.id; });
    this.scene.add(obj);
    const mixer = new THREE.AnimationMixer(body);
    const actions = {};
    for (const clip of this.clips[look.model] || []) actions[clip.name] = mixer.clipAction(clip);
    // Some walk a little faster than others: their stride, and the walk to a chair.
    if (actions.walk) actions.walk.timeScale = look.pace;
    return { obj, body, ring, mixer, actions, current: null, moves: [], seat: null, look, floor };
  }

  // A guest in their own colours: each mesh gets a geometry with vertex colours that turn the
  // parts the dress map names (skin, hair, top...) to the colours picked, and a copy of its
  // material that reads them. Guests in the same colours share the geometry; every guest of a
  // model shares the material: no more draw calls, and no new textures.
  dress(template, body, look) {
    const meshes = [];
    template.traverse((o) => { if (o.isMesh) meshes.push(o); });
    let index = -1;
    body.traverse((o) => {
      if (!o.isMesh) return;
      index += 1;
      const src = meshes[index];
      const parts = src && this.partsOf(look.model, index, src);
      if (!parts) return;
      const used = parts.roles.filter((r) => look.colours[r]);
      if (!used.length) return;
      const key = `${look.model}|${index}|${used.map((r) => `${r}:${look.colours[r]}`).join(',')}`;
      let geo = this.dressed.get(key);
      if (!geo) {
        geo = dressedGeometry(src.geometry, parts, look.colours);
        this.dressed.set(key, geo);
      }
      o.geometry = geo;
      o.material = this.dressMaterial(o.material);
    });
  }

  dressMaterial(mat) {
    if (Array.isArray(mat)) return mat.map((m) => this.dressMaterial(m));
    let m = this.dressMats.get(mat.uuid);
    if (!m) {
      m = mat.clone();
      m.vertexColors = true;
      this.dressMats.set(mat.uuid, m);
    }
    return m;
  }

  // Which vertex of a model's mesh is which part, from the dress map: by the cell of the palette
  // texture it reads (and the bone it follows, when the map says), or by its material's name for
  // a model without one. With each vertex, the colour it has now and how light it is against
  // its cell's middle, so a part keeps its shading in a new colour.
  partsOf(model, index, mesh) {
    const key = `${model}|${index}`;
    if (this.parts.has(key)) return this.parts.get(key);
    const entries = this.cast?.dress.models[model];
    let out = null;
    const geo = mesh.geometry;
    const mat = Array.isArray(mesh.material) ? null : mesh.material;
    // (A model with vertex colours of its own is left as it is.)
    if (entries?.length && mat && geo.attributes.position && !geo.attributes.color) {
      const n = geo.attributes.position.count;
      const uv = geo.attributes.uv;
      const pix = mat.map && uv ? this.pixelsOf(mat.map.image) : null;
      const [gx, gy] = this.cast.dress.grid;
      const bones = mesh.isSkinnedMesh && geo.attributes.skinIndex && geo.attributes.skinWeight ? mesh.skeleton.bones : null;
      const roles = [];
      const role = new Int16Array(n).fill(-1);
      const colour = new Float32Array(n * 3);
      const shade = new Float32Array(n).fill(1);
      const own = new THREE.Color().copy(mat.color || new THREE.Color(1, 1, 1));
      const { regions } = this.cast.dress;
      const pos = geo.attributes.position;
      const at = (v) => [pos.getX(v), pos.getY(v), pos.getZ(v)];
      for (let v = 0; v < n; v++) {
        let bone = null;
        if (bones) {
          let best = 0;
          for (let k = 0; k < 4; k++) {
            const w = geo.attributes.skinWeight.getComponent(v, k);
            if (w > best) { best = w; bone = bones[geo.attributes.skinIndex.getComponent(v, k)]?.name; }
          }
        }
        let e;
        if (pix) {
          const u = uv.getX(v) - Math.floor(uv.getX(v));
          const t = uv.getY(v) - Math.floor(uv.getY(v));
          const cx = Math.min(gx - 1, Math.floor(u * gx));
          const cy = Math.min(gy - 1, Math.floor(t * gy));
          e = entries.find((d) => d.x === cx && d.y === cy && covers(d, bone, at(v), regions));
          if (!e) continue;
          const c = pix.at(u, t);
          const mid = pix.at((cx + 0.5) / gx, (cy + 0.5) / gy);
          colour.set([c[0] * own.r, c[1] * own.g, c[2] * own.b], v * 3);
          shade[v] = luma(c) / Math.max(1e-4, luma(mid));
        } else {
          e = entries.find((d) => d.material === mat.name && covers(d, bone, at(v), regions));
          if (!e) continue;
          colour.set([own.r, own.g, own.b], v * 3);
        }
        if (!roles.includes(e.role)) roles.push(e.role);
        role[v] = roles.indexOf(e.role);
      }
      out = roles.length ? { roles, role, colour, shade } : null;
    }
    this.parts.set(key, out);
    return out;
  }

  // A palette texture's pixels, linear, read once: at(u, v) gives [r, g, b].
  pixelsOf(image) {
    if (!image) return null;
    if (this.pixels.has(image)) return this.pixels.get(image);
    let out = null;
    try {
      const w = image.width;
      const h = image.height;
      const canvas = typeof OffscreenCanvas !== 'undefined' ? new OffscreenCanvas(w, h) : Object.assign(document.createElement('canvas'), { width: w, height: h });
      const ctx = canvas.getContext('2d', { willReadFrequently: true });
      ctx.drawImage(image, 0, 0);
      const data = ctx.getImageData(0, 0, w, h).data;
      out = {
        at(u, v) {
          // glTF textures are not flipped: v grows downwards in the image.
          const x = Math.min(w - 1, Math.max(0, Math.floor(u * w)));
          const y = Math.min(h - 1, Math.max(0, Math.floor(v * h)));
          const i = (y * w + x) * 4;
          return [toLinear(data[i] / 255), toLinear(data[i + 1] / 255), toLinear(data[i + 2] / 255)];
        },
      };
    } catch (e) {
      console.warn('cannot read a palette texture', e);
    }
    this.pixels.set(image, out);
    return out;
  }

  play(v, name) {
    if (v.current === name) return;
    const next = v.actions[name] || v.actions.idle;
    if (!next) return;
    next.reset().fadeIn(0.2).play();
    if (v.current && v.actions[v.current]) v.actions[v.current].fadeOut(0.2);
    v.current = name;
  }

  // Where a guest stands: spread around the cell so several do not overlap; next to the unit
  // when being served at one without seat anchors.
  guestSpot(g, slot, of) {
    const p = cellCenter(g.x, g.y, g.z);
    const a = (slot / of) * TAU + (g.x * 7 + g.y * 3) * 0.7;
    const r = of > 1 || g.busy ? 1.25 : 0.5;
    p.x += Math.cos(a) * r;
    p.z += Math.sin(a) * r;
    return p;
  }

  // ---------- the crew ----------

  // Crew on or off (a setting of the page: fewer people to draw on a slow phone).
  setStaff(on) {
    if (!!on === this.showStaff) return;
    this.showStaff = !!on;
    if (!this.showStaff) this.clearStaff();
    else if (this.view) this.syncStaff(this.view);
  }

  clearStaff() {
    for (const v of this.staff.values()) this.scene.remove(v.obj);
    this.staff.clear();
  }

  // The crew on shift, each at what the engine says they are doing (`staff` in the snapshot: at a
  // station, serving a guest, clearing a seat, or idle at the station they last worked or at their
  // post). A new task sends them on a walk over the walk grid: round the furniture, behind the
  // counter, to the pass for a dish on the way to a guest. Each ends at a spot of their own.
  syncStaff(view) {
    const list = this.showStaff ? view.staff || [] : [];
    const seen = new Set(list.map((m) => m.id));
    for (const [id, v] of this.staff) {
      if (!seen.has(id)) {
        this.scene.remove(v.obj);
        this.staff.delete(id);
      }
    }
    if (!list.length) return;
    const order = { work: 0, serve: 1, clear: 2, idle: 3 };
    const sorted = [...list].sort((a, b) => (order[a.task] ?? 4) - (order[b.task] ?? 4) || a.id - b.id);
    const taken = []; // spots already someone's: { x, z, level }
    const todo = [];
    for (const m of sorted) {
      let v = this.staff.get(m.id);
      if (!v) {
        v = this.makeStaff(m);
        if (!v) continue;
        this.staff.set(m.id, v);
      }
      const want = this.staffWant(m, v);
      v.data = m;
      // The same task as before, and still the same place: they carry on.
      if (v.goal && v.sig === want.sig && v.level === want.level) taken.push({ ...v.goal, level: v.level });
      else todo.push([m, v, want]);
    }
    for (const [m, v, want] of todo) this.planStaff(m, v, want, taken);
  }

  // Where a member's task puts them: { level, to: {x, z}, face, sig, pass, play, unit }.
  staffWant(m, v) {
    const at = m.at || null;
    const key = at ? `${at[0]},${at[1]},${at[2]}` : null;
    const u = key ? this.units.get(key) : null;
    const sig = `${m.task}|${key}|${m.guest ?? ''}|${m.since}`;
    const crew = this.crewLook;
    if (u && m.task === 'work') return { ...this.unitSpot(u, at, crew.work[u.unit] || this.frontOf(u)), sig, level: at[2], play: 'interact-right' };
    if (u && m.task === 'serve') {
      const seat = this.seats.get(m.guest);
      const guest = this.guests.get(m.guest);
      const anchors = crew.serve[u.unit];
      let want;
      if (anchors?.length) want = this.unitSpot(u, at, anchors[(seat && seat.key === key ? seat.i : 0) % anchors.length]);
      else if (seat && seat.key === key) {
        // Beside the guest's chair, facing them.
        const pose = this.seatPose(seat, guest?.data || { x: at[0], y: at[1], z: at[2] });
        const side = pose.rot + Math.PI / 2;
        want = { to: { x: pose.pos.x + Math.sin(side) * 1.3, z: pose.pos.z + Math.cos(side) * 1.3 }, face: null };
      } else want = { to: guest ? { x: guest.obj.position.x, z: guest.obj.position.z } : this.unitSpot(u, at, { x: 0, z: 0, rot: null }).to, face: null };
      const look = guest ? guest.obj.position : cellCenter(at[0], at[1], at[2]);
      return { ...want, look, sig, level: at[2], pass: true, play: 'serve' };
    }
    if (u && m.task === 'clear') {
      const anchors = crew.serve[u.unit];
      const want = anchors?.length ? this.unitSpot(u, at, anchors[0]) : this.unitSpot(u, at, { x: 0, z: 0.45, rot: null });
      return { ...want, look: cellCenter(at[0], at[1], at[2]), sig, level: at[2], play: 'clear' };
    }
    // Idle: at the station they last worked tonight (one of their post's units, if their kind has a
    // `post-` line), or else at their post.
    const posts = crew.post[m.staff];
    if (u && (!posts || posts.some((p) => p.unit === u.unit))) return { ...this.unitSpot(u, at, crew.work[u.unit] || this.frontOf(u)), sig, level: at[2], play: 'idle' };
    const post = this.postOf(m.staff, v);
    return { ...post, sig, play: 'idle' };
  }

  // A spot at a unit (x:z:rot in cells from its centre, before it turns), in the world.
  unitSpot(u, at, a) {
    const th = u.obj.rotation.y;
    const [c, s] = [Math.cos(th), Math.sin(th)];
    const [lx, lz] = [a.x * CELL, a.z * CELL];
    const centre = cellCenter(at[0], at[1], at[2]);
    const to = { x: centre.x + lx * c + lz * s, z: centre.z - lx * s + lz * c };
    const face = a.rot === null || a.rot === undefined ? Math.atan2(centre.x - to.x, centre.z - to.z) : th + a.rot;
    return { to, face };
  }

  // In front of a unit: just past the front of its footprint.
  frontOf(u) {
    const front = (u.front ?? (u.front = this.footprint(u.unit).reduce((m, b) => Math.max(m, b.z1), 0))) / CELL;
    return frontSpot(front);
  }

  // Where an idle hand of this kind waits: the look's `post-<staff>` (the listed unit nearest the
  // middle of the inn's units of that kind), or else the entrance.
  postOf(kind, v) {
    for (const p of this.crewLook.post[kind] || []) {
      const all = [...this.units.entries()].filter(([, u]) => u.unit === p.unit);
      if (!all.length) continue;
      const mid = all.reduce((a, [k]) => { const [x, y] = k.split(',').map(Number); return [a[0] + x / all.length, a[1] + y / all.length]; }, [0, 0]);
      const [k, u] = all.reduce((best, e) => {
        const [x, y] = e[0].split(',').map(Number);
        const d = (x - mid[0]) ** 2 + (y - mid[1]) ** 2;
        return !best || d < best.d - 1e-9 ? { d, e } : best;
      }, null).e;
      const at = k.split(',').map(Number);
      return { ...this.unitSpot(u, at, p.spot || this.frontOf(u)), level: at[2] };
    }
    const [ex, ey] = this.catalog.inn.entrance;
    const c = cellCenter(ex, ey + 1, 0);
    return { to: { x: c.x, z: c.z }, face: Math.PI, level: v?.level ?? 0 };
  }

  // The pass nearest a point: where a server picks up the dish (the look's `pass` units).
  passNear(p, level) {
    let best = null;
    for (const a of this.crewLook.pass) {
      for (const [k, u] of this.units) {
        if (u.unit !== a.unit) continue;
        const at = k.split(',').map(Number);
        if (at[2] !== level) continue;
        const spot = this.unitSpot(u, at, a.spot || this.crewLook.work[u.unit] || this.frontOf(u));
        const d = (spot.to.x - p.x) ** 2 + (spot.to.z - p.z) ** 2;
        if (!best || d < best.d) best = { ...spot, d };
      }
    }
    return best;
  }

  // Sends a member on their way: a walk to the pass first if they are to serve with empty hands,
  // then to their spot, and what they do there.
  planStaff(m, v, want, taken) {
    const avoid = taken.filter((t) => t.level === want.level).map((t) => ({ x: t.x, z: t.z, r: 1.0 }));
    const speed = Math.max(8, CELL / Math.max(0.05, this.tickTime)) * (v.look?.pace || 1);
    const fresh = !v.goal || v.level !== want.level;
    const grid = this.walkGrid(want.level);
    const moves = [];
    let from = fresh ? want.to : { x: v.obj.position.x, z: v.obj.position.z };
    if (fresh) {
      const spot = route(grid, want.to, want.to, avoid).pop();
      v.obj.position.set(spot.x, levelY(want.level), spot.z);
      from = spot;
    }
    let carrying = !!v.tray?.visible;
    const walk = (pts) => {
      for (let k = 1; k < pts.length; k++) {
        const to = new THREE.Vector3(pts[k].x, levelY(want.level), pts[k].z);
        const d = Math.hypot(pts[k].x - pts[k - 1].x, pts[k].z - pts[k - 1].z);
        if (d < 0.05) continue;
        moves.push({ to, dur: d / speed, play: carrying ? 'carry-walk' : 'walk', rot: 'travel' });
      }
    };
    if (want.pass && !carrying && v.tray && !fresh) {
      const pass = this.passNear(from, want.level);
      if (pass && Math.hypot(pass.to.x - want.to.x, pass.to.z - want.to.z) > 1.2) {
        const r = route(grid, from, pass.to, avoid);
        walk(r);
        const end = r[r.length - 1];
        moves.push({ to: new THREE.Vector3(end.x, levelY(want.level), end.z), dur: 0.22, play: 'pick-up', rot: pass.face, carry: true });
        carrying = true;
        from = end;
      }
    }
    const r = route(grid, from, want.to, avoid);
    if (!fresh) walk(r);
    const goal = r[r.length - 1];
    const end = new THREE.Vector3(goal.x, levelY(want.level), goal.z);
    const face = want.look ? Math.atan2(want.look.x - goal.x, want.look.z - goal.z) : want.face;
    if (want.play === 'serve') {
      if (carrying || fresh) {
        moves.push({ to: end, dur: 0.3, play: 'interact-right', rot: face, carry: true });
        moves.push({ to: end, dur: 0, play: 'idle', rot: face, carry: false });
      } else moves.push({ to: end, dur: 0, play: 'interact-right', rot: face });
    } else if (want.play === 'clear') {
      moves.push({ to: end, dur: 0.35, play: 'interact-right', rot: face, carry: false });
      moves.push({ to: end, dur: 0, play: v.tray ? 'carry-idle' : 'idle', rot: face, carry: true });
    } else if (want.play === 'interact-right') {
      moves.push({ to: end, dur: 0, play: 'interact-right', rot: face, carry: false });
    } else {
      moves.push({ to: end, dur: 0, play: 'idle', rot: face, carry: false });
    }
    v.moves = moves;
    v.goal = { x: goal.x, z: goal.z };
    v.sig = want.sig;
    v.level = want.level;
    v.obj.visible = want.level === this.level;
    taken.push({ x: goal.x, z: goal.z, level: want.level });
  }

  // The walk grid of a level (walk.js), made again when the building changes.
  walkGrid(level) {
    const view = this.view;
    const units = [...this.units.entries()].filter(([k]) => +k.split(',')[2] === level);
    const key = JSON.stringify([view?.cells?.length, view?.walls, units.map(([k, u]) => `${k}:${u.unit}:${u.rot}`)]);
    const had = this.walks.get(level);
    if (had && had.key === key) return had.grid;
    const rooms = new Map(this.catalog.rooms.map((r) => [r.id, r]));
    const cells = (view?.cells || []).filter((c) => c.z === level).map((c) => ({ x: c.x, y: c.y, outdoor: !!rooms.get(c.room)?.outdoor }));
    const walls = (view?.walls || []).filter((w) => w.z === level);
    const boxes = [];
    for (const [k, u] of units) {
      const at = k.split(',').map(Number);
      const th = u.obj.rotation.y;
      const centre = cellCenter(at[0], at[1], at[2]);
      for (const b of this.footprint(u.unit)) {
        // Turned with the unit (quarter turns, and the wall it backs onto), then moved to its cell.
        const xs = [];
        const zs = [];
        for (const [x, z] of [[b.x0, b.z0], [b.x1, b.z0], [b.x0, b.z1], [b.x1, b.z1]]) {
          xs.push(centre.x + x * Math.cos(th) + z * Math.sin(th));
          zs.push(centre.z - x * Math.sin(th) + z * Math.cos(th));
        }
        boxes.push({ x0: Math.min(...xs), z0: Math.min(...zs), x1: Math.max(...xs), z1: Math.max(...zs) });
      }
    }
    const grid = walkGrid({ cells, walls, boxes, cell: CELL, radius: 0.26, stand: 0.4 });
    this.walks.set(level, { key, grid });
    return grid;
  }

  // A unit kind's parts on the floor, as boxes in world units from its cell's centre, before it
  // turns (parts hung overhead, a hood, a lantern on the wall, do not count).
  footprint(id) {
    this.footprints ??= new Map();
    if (this.footprints.has(id)) return this.footprints.get(id);
    const def = this.catalog.units.find((u) => u.id === id);
    const out = [];
    for (const p of parts(def?.model)) {
      const t = this.templates[p.name];
      if (!t) continue;
      let box = this.boxes.get(p.name);
      if (!box) {
        t.updateMatrixWorld(true);
        box = new THREE.Box3().setFromObject(t);
        this.boxes.set(p.name, box);
      }
      if (box.isEmpty()) continue;
      const k = this.look.furniture * p.scale;
      const lift = p.y * CELL + box.min.y * k;
      if (lift > 1.6) continue;
      const [c, s] = [Math.cos(p.rot), Math.sin(p.rot)];
      const xs = [];
      const zs = [];
      for (const [x, z] of [[box.min.x, box.min.z], [box.max.x, box.min.z], [box.min.x, box.max.z], [box.max.x, box.max.z]]) {
        xs.push(p.x * CELL + (x * c + z * s) * k);
        zs.push(p.z * CELL + (-x * s + z * c) * k);
      }
      out.push({ x0: Math.min(...xs), z0: Math.min(...zs), x1: Math.max(...xs), z1: Math.max(...zs) });
    }
    this.footprints.set(id, out);
    return out;
  }

  // A crew member, cast like a guest (cast.js, from the seed and their number), with what they
  // carry hidden in their hands and the clips for carrying it.
  makeStaff(m) {
    const look = pickLook(this.cast, this.seed, { kind: m.staff, id: `crew-${m.id}` });
    const t = this.templates[look.model];
    if (!t) return null;
    const obj = new THREE.Group();
    const body = cloneSkinned(t);
    body.scale.set(GUEST_SCALE * look.width, GUEST_SCALE * look.height, GUEST_SCALE * look.width);
    if (Object.keys(look.colours).length) this.dress(t, body, look);
    for (const a of look.wear) {
      if (a.bone === 'floor') continue;
      const bone = body.getObjectByName(a.bone);
      const w = bone && this.model(a.model);
      if (!w) continue;
      w.position.set(a.x, a.y, a.z);
      w.rotation.y = a.rot;
      w.scale.setScalar(a.scale);
      w.traverse((o) => { if (o.isMesh) o.castShadow = true; });
      bone.add(w);
    }
    let tray = null;
    const c = this.crewLook.carry;
    if (c) {
      const bone = body.getObjectByName(c.bone) || body;
      tray = this.model(c.model);
      if (tray) {
        tray.position.set(c.x, c.y, c.z);
        tray.rotation.y = c.rot;
        tray.scale.setScalar(c.scale);
        tray.visible = false;
        tray.traverse((o) => { if (o.isMesh) o.castShadow = true; });
        bone.add(tray);
      }
    }
    obj.add(body);
    obj.traverse((o) => { o.userData.staff = m.id; });
    this.scene.add(obj);
    const mixer = new THREE.AnimationMixer(body);
    const actions = {};
    const clips = this.clips[look.model] || [];
    for (const clip of clips) actions[clip.name] = mixer.clipAction(clip);
    // Walking and standing with both hands on a tray: the walk's legs, the holding clip's arms.
    const hold = clips.find((k) => k.name === 'holding-both');
    const arms = (tr) => /arm/.test(tr.name);
    for (const [name, base] of [['carry-walk', 'walk'], ['carry-idle', 'idle']]) {
      const b = clips.find((k) => k.name === base);
      if (b && hold) actions[name] = mixer.clipAction(new THREE.AnimationClip(name, b.duration, [...b.tracks.filter((tr) => !arms(tr)), ...hold.tracks.filter(arms)]));
    }
    if (actions['pick-up']) {
      actions['pick-up'].setLoop(THREE.LoopOnce, 1);
      actions['pick-up'].clampWhenFinished = true;
    }
    if (actions.walk) actions.walk.timeScale = look.pace;
    return { obj, body, mixer, actions, current: null, moves: [], look, tray, floor: [], level: 0 };
  }

  // ---------- overlay, hints, picking ----------

  setLayer(id) {
    this.layer = id;
    this.drawOverlay();
  }

  drawOverlay() {
    for (const m of this.overlay.values()) this.scene.remove(m);
    this.overlay.clear();
    if (!this.layer || !this.view) return;
    const li = this.view.layers.indexOf(this.layer);
    const def = this.catalog.layers.find((l) => l.id === this.layer);
    const max = def?.max || 20;
    const colour = def?.colour ? new THREE.Color(def.colour) : LAYER_COLOURS[this.catalog.layers.indexOf(def) % LAYER_COLOURS.length];
    for (const c of this.view.cells) {
      if (c.z !== this.level) continue;
      const v = c.maps[li] || 0;
      if (v <= 0.01) continue;
      const m = new THREE.Mesh(
        new THREE.PlaneGeometry(CELL, CELL).rotateX(-Math.PI / 2),
        new THREE.MeshBasicMaterial({ color: colour, transparent: true, opacity: Math.min(0.7, 0.12 + (2.5 * v) / max), depthWrite: false }),
      );
      m.position.copy(cellCenter(c.x, c.y, c.z)).add(new THREE.Vector3(0, 0.2, 0));
      m.renderOrder = 2;
      this.scene.add(m);
      this.overlay.set(`${c.x},${c.y},${c.z}`, m);
    }
  }

  // Glowing squares where the current tool can go: [x, y] or [x, y, colour] (brighter).
  showHints(cells, colour = 0xfff3b0) {
    this.hints.clear();
    const geo = new THREE.PlaneGeometry(CELL * 0.9, CELL * 0.9).rotateX(-Math.PI / 2);
    const mats = new Map();
    const mat = (c, o) => {
      if (!mats.has(c)) mats.set(c, new THREE.MeshBasicMaterial({ color: c, transparent: true, opacity: o, depthWrite: false }));
      return mats.get(c);
    };
    for (const [x, y, own] of cells) {
      const m = new THREE.Mesh(geo, own === undefined ? mat(colour, 0.22) : mat(own, 0.5));
      m.position.copy(cellCenter(x, y, this.level)).add(new THREE.Vector3(0, 0.15, 0));
      m.renderOrder = 2;
      this.hints.add(m);
    }
  }

  // Glowing bars on the edges where a wall can go (or come down): [x, y, side] on this level.
  showEdgeHints(edges, colour = 0xfff3b0) {
    this.hints.clear();
    const mat = new THREE.MeshBasicMaterial({ color: colour, transparent: true, opacity: 0.45, depthWrite: false });
    const geo = new THREE.BoxGeometry(CELL * 0.8, 0.25, 0.35);
    for (const [x, y, side] of edges) {
      const m = new THREE.Mesh(geo, mat);
      this.placeEdge(m, x, y, side);
      m.renderOrder = 2;
      this.hints.add(m);
    }
  }

  placeEdge(obj, x, y, side) {
    const [dx, dy] = SIDES[side];
    obj.position.copy(cellCenter(x, y, this.level)).add(new THREE.Vector3((dx * CELL) / 2, 0.2, (dy * CELL) / 2));
    obj.rotation.y = dx ? Math.PI / 2 : 0;
  }

  setHover(cell) {
    this.hover.visible = !!cell;
    this.hover.scale.set(1, 1, 1);
    this.hover.rotation.y = 0;
    if (cell) this.hover.position.copy(cellCenter(cell[0], cell[1], this.level)).add(new THREE.Vector3(0, 0.18, 0));
  }

  setHoverEdge(edge) {
    this.hover.visible = !!edge;
    if (!edge) return;
    this.placeEdge(this.hover, edge[0], edge[1], edge[2]);
    this.hover.scale.set(0.9, 1, 0.12);
  }

  ray(clientX, clientY) {
    const r = this.canvas.getBoundingClientRect();
    const ndc = new THREE.Vector2(((clientX - r.left) / r.width) * 2 - 1, -((clientY - r.top) / r.height) * 2 + 1);
    this.raycaster.setFromCamera(ndc, this.camera);
    return this.raycaster;
  }

  groundPoint(clientX, clientY) {
    const p = new THREE.Vector3();
    this.ground.constant = -levelY(this.level);
    return this.ray(clientX, clientY).ray.intersectPlane(this.ground, p) ? p : null;
  }

  pickCell(clientX, clientY) {
    const p = this.groundPoint(clientX, clientY);
    if (!p) return null;
    const x = Math.floor(p.x / CELL);
    const y = Math.floor(p.z / CELL);
    const [width, height] = this.grid;
    return x >= 0 && y >= 0 && x < width && y < height ? [x, y] : null;
  }

  // The cell side nearest the pointer: [x, y, side].
  pickEdge(clientX, clientY) {
    const cell = this.pickCell(clientX, clientY);
    if (!cell) return null;
    const p = this.groundPoint(clientX, clientY);
    const fx = p.x / CELL - cell[0];
    const fy = p.z / CELL - cell[1];
    const d = { n: fy, s: 1 - fy, w: fx, e: 1 - fx };
    const side = Object.keys(d).reduce((a, b) => (d[a] <= d[b] ? a : b));
    return [cell[0], cell[1], side];
  }

  pickGuest(clientX, clientY) {
    const objs = [...this.guests.values()].map((v) => v.obj);
    const hit = this.ray(clientX, clientY).intersectObjects(objs, true)[0];
    return hit ? hit.object.userData.guest ?? null : null;
  }

  // The crew member under the pointer (their number, as in the snapshot's `staff`), or null.
  pickStaff(clientX, clientY) {
    const objs = [...this.staff.values()].filter((v) => v.obj.visible).map((v) => v.obj);
    const hit = this.ray(clientX, clientY).intersectObjects(objs, true)[0];
    return hit ? hit.object.userData.staff ?? null : null;
  }

  // Whichever is nearer the camera under the pointer: { guest } or { staff }, or null.
  pickPerson(clientX, clientY) {
    const objs = [...this.guests.values(), ...[...this.staff.values()].filter((v) => v.obj.visible)].map((v) => v.obj);
    const hit = this.ray(clientX, clientY).intersectObjects(objs, true)[0];
    if (!hit) return null;
    const d = hit.object.userData;
    return d.staff !== undefined ? { staff: d.staff } : d.guest !== undefined ? { guest: d.guest } : null;
  }

  // ---------- camera ----------

  // Looks at the dug part of the inn, from far enough to see all of it.
  focus(cells) {
    cells = cells.filter((c) => (c.z ?? 0) === this.level);
    if (!cells.length) return;
    let [x0, y0, x1, y1] = [Infinity, Infinity, -Infinity, -Infinity];
    for (const c of cells) {
      x0 = Math.min(x0, c.x); y0 = Math.min(y0, c.y);
      x1 = Math.max(x1, c.x); y1 = Math.max(y1, c.y);
    }
    this.cam.target.set(((x0 + x1 + 1) / 2) * CELL, levelY(this.level), ((y0 + y1 + 1) / 2) * CELL);
    this.cam.dist = Math.min(110, Math.max(26, Math.max(x1 - x0 + 1, y1 - y0 + 1) * CELL * 1.15 + 8));
  }

  pan(dx, dy) {
    const k = this.cam.dist / 600;
    const s = Math.sin(this.cam.yaw);
    const c = Math.cos(this.cam.yaw);
    this.cam.target.x -= (dx * c + dy * s) * k;
    this.cam.target.z -= (-dx * s + dy * c) * k;
  }

  turn(dyaw, dpitch = 0) {
    this.cam.yaw += dyaw;
    this.cam.pitch = Math.min(1.45, Math.max(0.45, this.cam.pitch + dpitch));
  }

  zoom(f) {
    this.cam.dist = Math.min(130, Math.max(14, this.cam.dist * f));
  }

  updateCamera() {
    const { target, yaw, pitch, dist } = this.cam;
    this.camera.position.set(
      target.x + Math.sin(yaw) * Math.cos(pitch) * dist,
      target.y + Math.sin(pitch) * dist,
      target.z + Math.cos(yaw) * Math.cos(pitch) * dist,
    );
    this.camera.lookAt(target);
    this.sun.position.copy(target).add(new THREE.Vector3(-20, 40, 30));
    this.sun.target.position.copy(target);
  }

  // Plays a guest's moves in turn: each goes from where they are to `to` in `dur` seconds,
  // with an animation, and turns them (`travel`: the way they go).
  stepGuest(v, dt) {
    let left = dt;
    while (v.moves.length && left >= 0) {
      const m = v.moves[0];
      if (!m.from) {
        m.from = v.obj.position.clone();
        m.t = 0;
        this.play(v, m.play);
        if (m.carry !== undefined && v.tray) v.tray.visible = m.carry;
        if (m.rot === 'travel') {
          if (m.from.distanceTo(m.to) > 0.2) v.obj.rotation.y = Math.atan2(m.to.x - m.from.x, m.to.z - m.from.z);
        } else if (typeof m.rot === 'number') v.obj.rotation.y = m.rot;
      }
      const need = m.dur - m.t;
      if (left < need) {
        m.t += left;
        v.obj.position.lerpVectors(m.from, m.to, m.t / m.dur);
        return;
      }
      left -= Math.max(0, need);
      v.obj.position.copy(m.to);
      v.moves.shift();
      if (!v.moves.length) return;
    }
  }

  frame() {
    const dt = Math.min(this.clock.getDelta(), 0.1);
    this.sinceTick += dt;
    for (const v of this.guests.values()) {
      this.stepGuest(v, dt);
      v.mixer.update(dt);
      for (const f of v.floor) f.obj.position.y = levelY(v.data?.z || 0) - v.obj.position.y + f.y;
    }
    for (const v of this.staff.values()) {
      this.stepGuest(v, dt);
      v.mixer.update(dt);
    }
    const now = this.clock.elapsedTime;
    for (const u of this.units.values()) {
      if (!u.mark.visible) continue;
      u.mark.rotation.y = now * 1.6;
      u.mark.children[0].position.y = Math.sin(now * 2.2 + u.obj.position.x) * 0.18;
    }
    const popping = [...this.cells.values()].map((c) => c.group)
      .concat([...this.units.values()].map((u) => u.obj), [...this.walls.values()].map((w) => w.obj));
    for (const g of popping) {
      if (g.userData.pop === undefined) continue;
      g.userData.pop = Math.min(1, g.userData.pop + dt * 4);
      const e = 1 - Math.pow(1 - g.userData.pop, 3);
      g.scale.copy(g.userData.popScale).multiplyScalar(Math.max(0.01, e));
      if (g.userData.pop >= 1) delete g.userData.pop;
    }
    this.updateCamera();
    this.renderer.render(this.scene, this.camera);
  }
}

// sRGB to linear, and how light a linear colour looks.
function toLinear(c) {
  return c <= 0.04045 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4);
}

function luma(c) {
  return 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
}

// A copy of a geometry (sharing its buffers) with a colour per vertex: 1 where nothing changes,
// and where a part changes colour, what turns the colour it has into the new one at its shade.
function dressedGeometry(geo, parts, colours) {
  const n = parts.role.length;
  const out = new Float32Array(n * 3).fill(1);
  const targets = parts.roles.map((r) => {
    if (!colours[r]) return null;
    const v = parseInt(colours[r], 16);
    return [toLinear(((v >> 16) & 255) / 255), toLinear(((v >> 8) & 255) / 255), toLinear((v & 255) / 255)];
  });
  for (let v = 0; v < n; v++) {
    const t = targets[parts.role[v]];
    if (parts.role[v] < 0 || !t) continue;
    for (let k = 0; k < 3; k++) {
      const have = Math.max(0.004, parts.colour[v * 3 + k]);
      out[v * 3 + k] = Math.min(40, (t[k] * parts.shade[v]) / have);
    }
  }
  const g = new THREE.BufferGeometry();
  g.setIndex(geo.index);
  for (const [name, attr] of Object.entries(geo.attributes)) if (name !== 'color') g.setAttribute(name, attr);
  g.setAttribute('color', new THREE.BufferAttribute(out, 3));
  for (const gr of geo.groups) g.addGroup(gr.start, gr.count, gr.materialIndex);
  g.boundingBox = geo.boundingBox;
  g.boundingSphere = geo.boundingSphere;
  return g;
}

// Stars below and around the grid, for inns with nothing underneath.
function starfield(n, w, h) {
  const pos = new Float32Array(n * 3);
  let seed = 7;
  const rnd = () => ((seed = (seed * 16807) % 2147483647) / 2147483647);
  for (let i = 0; i < n; i++) {
    pos[i * 3] = w / 2 + (rnd() - 0.5) * 260;
    pos[i * 3 + 1] = -8 - rnd() * 70;
    pos[i * 3 + 2] = h / 2 + (rnd() - 0.5) * 260;
  }
  const geo = new THREE.BufferGeometry();
  geo.setAttribute('position', new THREE.BufferAttribute(pos, 3));
  return new THREE.Points(geo, new THREE.PointsMaterial({ color: 0xdfe8ff, size: 0.5, sizeAttenuation: true, fog: false }));
}

// Over furniture whose combo holds: a small turning gem.
function comboMark() {
  const g = new THREE.Group();
  const gem = new THREE.Mesh(
    new THREE.OctahedronGeometry(0.42),
    new THREE.MeshBasicMaterial({ color: 0xffd65c, transparent: true, opacity: 0.9 }),
  );
  gem.scale.y = 1.4;
  g.add(gem);
  g.visible = false;
  g.renderOrder = 4;
  return g;
}

// Where stairs come out on the next level: a ring on the floor.
function landingMark() {
  const m = new THREE.Mesh(
    new THREE.RingGeometry(1.0, 1.4, 4, 1).rotateX(-Math.PI / 2).rotateY(Math.PI / 4),
    new THREE.MeshBasicMaterial({ color: 0xfff3b0, transparent: true, opacity: 0.6, depthWrite: false }),
  );
  m.renderOrder = 2;
  return m;
}
