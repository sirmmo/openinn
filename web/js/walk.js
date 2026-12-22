// Where the crew can walk: a fine grid over one level of the inn (STEP units a node, CELL / STEP
// nodes along a cell's side), with the nodes that furniture stands on, or that are too close to a
// wall to stand at, taken out; and the shortest way between two points of it. The guests walk the
// engine's graph of cells; the crew walk this one, behind the counter and between the stations,
// so they go round the furniture instead of through it. No three.js here: the view gives it
// boxes, and the tests run it alone.

export const STEP = 0.5;

/**
 * A walk grid for one level.
 *   cells:  [{x, y, outdoor}] the dug cells of the level (outdoor: no walls of its own)
 *   walls:  [{x, y, side, door}] inner walls and doors on the level (side e or s)
 *   boxes:  [{x0, z0, x1, z1}] what stands on the floor, in world units
 *   cell:   a cell's size in world units; radius: how far a body keeps from walls and boxes
 *           walking past them; stand: how far, standing still (a spot to end a walk at)
 */
export function walkGrid({ cells, walls = [], boxes = [], cell = 4, radius = 0.3, stand = radius }) {
  const per = Math.round(cell / STEP);
  const dug = new Map(cells.map((c) => [`${c.x},${c.y}`, c]));
  let [x0, y0, x1, y1] = [Infinity, Infinity, -Infinity, -Infinity];
  for (const c of cells) {
    x0 = Math.min(x0, c.x); y0 = Math.min(y0, c.y);
    x1 = Math.max(x1, c.x); y1 = Math.max(y1, c.y);
  }
  if (!cells.length) [x0, y0, x1, y1] = [0, 0, -1, -1];
  const w = (x1 - x0 + 1) * per;
  const h = (y1 - y0 + 1) * per;
  const ox = x0 * cell;
  const oz = y0 * cell;
  // Edges a body cannot cross, as `x,y,side` of the cell on their west or north (sides e and s):
  // inner walls (not doors), and between a room indoors and one outdoors with no door on it.
  const shut = new Set();
  const doors = new Set();
  for (const wl of walls) (wl.door ? doors : shut).add(`${wl.x},${wl.y},${wl.side}`);
  const edgeKey = (x, y, dx, dy) => (dx > 0 ? `${x},${y},e` : dx < 0 ? `${x - 1},${y},e` : dy > 0 ? `${x},${y},s` : `${x},${y - 1},s`);
  const open = (x, y, dx, dy) => {
    const n = dug.get(`${x + dx},${y + dy}`);
    if (!n) return false;
    const k = edgeKey(x, y, dx, dy);
    if (doors.has(k)) return true;
    if (shut.has(k)) return false;
    return !!n.outdoor === !!dug.get(`${x},${y}`).outdoor;
  };
  const free = new Uint8Array(w * h);
  const roomy = new Uint8Array(w * h);
  for (let j = 0; j < h; j++) {
    for (let i = 0; i < w; i++) {
      const cx = x0 + Math.floor(i / per);
      const cy = y0 + Math.floor(j / per);
      const c = dug.get(`${cx},${cy}`);
      if (!c) continue;
      const px = ox + (i + 0.5) * STEP;
      const pz = oz + (j + 0.5) * STEP;
      // Too close to a closed edge of its cell.
      const lx = px - cx * cell;
      const lz = pz - cy * cell;
      const near = (d) => d < radius;
      if ((near(lz) && !open(cx, cy, 0, -1)) || (near(cell - lz) && !open(cx, cy, 0, 1))
        || (near(lx) && !open(cx, cy, -1, 0)) || (near(cell - lx) && !open(cx, cy, 1, 0))) continue;
      const clear = (r) => !boxes.some((b) => px > b.x0 - r && px < b.x1 + r && pz > b.z0 - r && pz < b.z1 + r);
      if (!clear(radius)) continue;
      free[j * w + i] = 1;
      const away = (d) => d < stand;
      if (clear(stand) && !((away(lz) && !open(cx, cy, 0, -1)) || (away(cell - lz) && !open(cx, cy, 0, 1))
        || (away(lx) && !open(cx, cy, -1, 0)) || (away(cell - lx) && !open(cx, cy, 1, 0)))) roomy[j * w + i] = 1;
    }
  }
  // Moving from one node to the next crosses a cell edge only where it is open.
  const cellOf = (i, j) => [x0 + Math.floor(i / per), y0 + Math.floor(j / per)];
  const passable = (i, j, di, dj) => {
    const [ax, ay] = cellOf(i, j);
    const [bx, by] = cellOf(i + di, j + dj);
    if (ax === bx && ay === by) return true;
    if (ax !== bx && ay !== by) return open(ax, ay, bx - ax, 0) && open(ax, ay, 0, by - ay) && open(bx, ay, 0, by - ay) && open(ax, by, bx - ax, 0);
    return open(ax, ay, bx - ax, by - ay);
  };
  return { w, h, ox, oz, free, roomy, passable, per, cell };
}

const SQRT2 = Math.SQRT2;
const MOVES = [[1, 0, 1], [-1, 0, 1], [0, 1, 1], [0, -1, 1], [1, 1, SQRT2], [1, -1, SQRT2], [-1, 1, SQRT2], [-1, -1, SQRT2]];

function nodeAt(g, x, z) {
  const i = Math.floor((x - g.ox) / STEP);
  const j = Math.floor((z - g.oz) / STEP);
  return i >= 0 && j >= 0 && i < g.w && j < g.h ? [i, j] : null;
}

function centre(g, i, j) {
  return { x: g.ox + (i + 0.5) * STEP, z: g.oz + (j + 0.5) * STEP };
}

function isFree(g, i, j) {
  return i >= 0 && j >= 0 && i < g.w && j < g.h && g.free[j * g.w + i] === 1;
}

function step(g, i, j, di, dj) {
  if (!isFree(g, i + di, j + dj) || !g.passable(i, j, di, dj)) return false;
  // No cutting corners round a box or a wall.
  if (di && dj) return isFree(g, i + di, j) && isFree(g, i, j + dj) && g.passable(i, j, di, 0) && g.passable(i, j, 0, dj);
  return true;
}

/** The free node nearest a point (by straight distance), within `reach` units; or null. */
export function nearestFree(g, x, z, reach = 6, avoid = []) {
  const at = nodeAt(g, x, z);
  const r = Math.ceil(reach / STEP);
  const [ci, cj] = at || [Math.floor((x - g.ox) / STEP), Math.floor((z - g.oz) / STEP)];
  let best = null;
  for (let j = cj - r; j <= cj + r; j++) {
    for (let i = ci - r; i <= ci + r; i++) {
      if (!isFree(g, i, j)) continue;
      const c = centre(g, i, j);
      if (avoid.some((a) => (a.x - c.x) ** 2 + (a.z - c.z) ** 2 < (a.r || 0.8) ** 2)) continue;
      const d = (c.x - x) ** 2 + (c.z - z) ** 2;
      if (!best || d < best.d) best = { i, j, d, x: c.x, z: c.z };
    }
  }
  return best;
}

/**
 * Every free node reachable from a point, with its walking distance (Dijkstra over the grid):
 * a Float64Array (Infinity: not reachable) and the node the walk came from.
 */
export function reach(g, x, z) {
  const start = nearestFree(g, x, z, 3);
  const n = g.w * g.h;
  const dist = new Float64Array(n).fill(Infinity);
  const prev = new Int32Array(n).fill(-1);
  if (!start) return { dist, prev, start: -1 };
  const s = start.j * g.w + start.i;
  dist[s] = 0;
  // A binary heap of [distance, node].
  const heap = [[0, s]];
  const push = (e) => {
    heap.push(e);
    let k = heap.length - 1;
    while (k > 0) {
      const p = (k - 1) >> 1;
      if (heap[p][0] <= heap[k][0]) break;
      [heap[p], heap[k]] = [heap[k], heap[p]];
      k = p;
    }
  };
  const pop = () => {
    const top = heap[0];
    const last = heap.pop();
    if (heap.length) {
      heap[0] = last;
      let k = 0;
      for (;;) {
        const l = 2 * k + 1;
        const r = l + 1;
        let m = k;
        if (l < heap.length && heap[l][0] < heap[m][0]) m = l;
        if (r < heap.length && heap[r][0] < heap[m][0]) m = r;
        if (m === k) break;
        [heap[m], heap[k]] = [heap[k], heap[m]];
        k = m;
      }
    }
    return top;
  };
  while (heap.length) {
    const [d, u] = pop();
    if (d > dist[u]) continue;
    const i = u % g.w;
    const j = (u - i) / g.w;
    for (const [di, dj, c] of MOVES) {
      if (!step(g, i, j, di, dj)) continue;
      const v = (j + dj) * g.w + i + di;
      const nd = d + c;
      if (nd < dist[v]) {
        dist[v] = nd;
        prev[v] = u;
        push([nd, v]);
      }
    }
  }
  return { dist, prev, start: s };
}

/**
 * The way from one point to another, as points {x, z} to walk through in turn (the first where
 * the walk starts, the last where it ends). When the goal cannot be reached (across a counter),
 * the walk ends at the reachable node nearest it. Straight runs are merged: the walker cuts
 * across open floor instead of following the grid.
 */
export function route(g, from, to, avoid = []) {
  const r = reach(g, from.x, from.z);
  if (r.start < 0) return [{ x: to.x, z: to.z }];
  // The goal: the free, reachable node nearest the point asked for (clear of the others' spots).
  // A spot with room to stand in first, clear of the others'; then any.
  const goal = pickGoal(g, r, to, avoid, true) ?? pickGoal(g, r, to, avoid, false) ?? pickGoal(g, r, to, [], false);
  if (goal === null) return [{ x: from.x, z: from.z }];
  const nodes = [];
  for (let v = goal; v >= 0; v = r.prev[v]) nodes.push(v);
  nodes.reverse();
  const pts = nodes.map((v) => centre(g, v % g.w, Math.floor(v / g.w)));
  // String pulling: from each point, on to the farthest one in plain sight.
  const out = [{ x: from.x, z: from.z }];
  let k = 0;
  while (k < pts.length - 1) {
    let far = k + 1;
    for (let m = pts.length - 1; m > k + 1; m--) {
      if (sight(g, pts[k], pts[m])) { far = m; break; }
    }
    out.push(pts[far]);
    k = far;
  }
  if (pts.length === 1) out.push(pts[0]);
  return out;
}

function pickGoal(g, r, to, avoid, roomy) {
  let best = null;
  let bestD = Infinity;
  const at = nodeAt(g, to.x, to.z);
  // Search outwards from the point asked for, ring by ring, for the nearest reachable node.
  const [ci, cj] = at || [Math.floor((to.x - g.ox) / STEP), Math.floor((to.z - g.oz) / STEP)];
  const maxR = Math.max(g.w, g.h);
  for (let rad = 0; rad <= maxR; rad++) {
    for (let j = cj - rad; j <= cj + rad; j++) {
      for (let i = ci - rad; i <= ci + rad; i++) {
        if (Math.max(Math.abs(i - ci), Math.abs(j - cj)) !== rad) continue;
        if (i < 0 || j < 0 || i >= g.w || j >= g.h) continue;
        const v = j * g.w + i;
        if (r.dist[v] === Infinity || (roomy && !g.roomy[v])) continue;
        const c = centre(g, i, j);
        if (avoid.some((a) => (a.x - c.x) ** 2 + (a.z - c.z) ** 2 < (a.r || 0.8) ** 2)) continue;
        const d = (c.x - to.x) ** 2 + (c.z - to.z) ** 2;
        if (d < bestD) { bestD = d; best = v; }
      }
    }
    // Nothing nearer can turn up in a ring further out than the best found.
    if (best !== null && (rad * STEP - STEP) ** 2 > bestD) break;
  }
  return best;
}

/** Whether a straight walk from a to b stays on free nodes and crosses no closed edge. */
export function sight(g, a, b) {
  const len = Math.hypot(b.x - a.x, b.z - a.z);
  const n = Math.max(1, Math.ceil(len / (STEP * 0.25)));
  let last = nodeAt(g, a.x, a.z);
  if (!last) return false;
  for (let k = 1; k <= n; k++) {
    const t = k / n;
    const at = nodeAt(g, a.x + (b.x - a.x) * t, a.z + (b.z - a.z) * t);
    if (!at || !isFree(g, at[0], at[1])) return false;
    if (at[0] !== last[0] || at[1] !== last[1]) {
      const di = Math.sign(at[0] - last[0]);
      const dj = Math.sign(at[1] - last[1]);
      if (Math.abs(at[0] - last[0]) > 1 || Math.abs(at[1] - last[1]) > 1 || !step(g, last[0], last[1], di, dj)) return false;
      last = at;
    }
  }
  return true;
}

/** The length of a walk through these points. */
export function length(pts) {
  let d = 0;
  for (let k = 1; k < pts.length; k++) d += Math.hypot(pts[k].x - pts[k - 1].x, pts[k].z - pts[k - 1].z);
  return d;
}

