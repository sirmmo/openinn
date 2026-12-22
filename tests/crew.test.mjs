// The crew in the view: the walk grid (web/js/walk.js) keeps them out of furniture and walls and
// finds their way round, and the look's crew lines (web/js/crew.js) read as documented.
//   node --test tests/
import test from 'node:test';
import assert from 'node:assert/strict';
import { walkGrid, route, nearestFree, sight, length, STEP } from '../web/js/walk.js';
import { readCrew, readSpot, frontSpot } from '../web/js/crew.js';

const CELL = 4;
// A counter of four cells at y = 1 with a bar along its south side (as Nagori's counter seats),
// a kitchen behind at y = 2 with a station in each cell backing onto the south wall, and a table
// room at (1, 2) west of the kitchen, open to it.
const cells = [
  ...[2, 3, 4, 5].map((x) => ({ x, y: 1 })),
  ...[2, 3, 4, 5].map((x) => ({ x, y: 2 })),
  { x: 1, y: 2 },
];
const bar = (x) => ({ x0: x * CELL - 2 + 2, z0: 1 * CELL + 2 + 0.45, x1: x * CELL + 2 + 2, z1: 1 * CELL + 2 + 1.95 });
const station = (x) => ({ x0: x * CELL + 2 - 0.9, z0: 2 * CELL + 2 - 0.83, x1: x * CELL + 2 + 0.9, z1: 2 * CELL + 2 + 0.83 });
const boxes = [...[2, 3, 4, 5].map(bar), ...[3, 4, 5].map(station)];

const free = (g, x, z) => {
  const i = Math.floor((x - g.ox) / STEP);
  const j = Math.floor((z - g.oz) / STEP);
  return g.free[j * g.w + i] === 1;
};

test('nobody stands in furniture or against a wall', () => {
  const g = walkGrid({ cells, boxes, cell: CELL, radius: 0.38 });
  // The middle of the bar, of a station, just inside the back wall: not to stand on.
  assert.equal(free(g, 3 * CELL + 2, CELL + 2 + 1.2), false);
  assert.equal(free(g, 4 * CELL + 2, 2 * CELL + 2), false);
  assert.equal(free(g, 4 * CELL + 2.75, 3 * CELL - 0.2), false);
  // The aisle between the bar and the stations, and the guests' side of the bar: free.
  assert.equal(free(g, 4 * CELL + 2.25, 2 * CELL + 0.75), true);
  assert.equal(free(g, 4 * CELL + 2.25, CELL + 0.75), true);
});

test('behind the counter, the crew walk the aisle; across it they cannot', () => {
  const g = walkGrid({ cells, boxes, cell: CELL, radius: 0.38 });
  const aisle = (x) => ({ x: x * CELL + 2, z: 2 * CELL + 0.75 });
  const r = route(g, aisle(5), aisle(3));
  assert.ok(r.length >= 2);
  for (let k = 1; k < r.length; k++) assert.ok(sight(g, r[k - 1], r[k]), 'every leg in plain sight');
  assert.ok(Math.abs(length(r) - 2 * CELL) < 1.5, `a straight walk: ${length(r)}`);
  // A guest on a stool across the bar: the walk ends at the aisle, the nearest place to them.
  const stool = { x: 4 * CELL + 2, z: CELL + 2 - 1.36 };
  const end = route(g, aisle(5), stool).pop();
  assert.ok(end.z > 2 * CELL, `stays behind the bar: ${JSON.stringify(end)}`);
  assert.ok(Math.abs(end.x - stool.x) < 1.01);
});

test('round the station into the table room', () => {
  const g = walkGrid({ cells, boxes, cell: CELL, radius: 0.38 });
  const from = { x: 4 * CELL + 2, z: 2 * CELL + 0.75 };
  const table = { x: 1 * CELL + 2, z: 2 * CELL + 2 };
  const r = route(g, from, table);
  const end = r[r.length - 1];
  assert.ok(Math.hypot(end.x - table.x, end.z - table.z) < 0.5, JSON.stringify(end));
  for (let k = 1; k < r.length; k++) assert.ok(sight(g, r[k - 1], r[k]));
});

test('walls and doors: a wall shuts a way, a door opens it', () => {
  const two = [{ x: 0, y: 0 }, { x: 1, y: 0 }];
  const a = { x: 2, z: 2 };
  const b = { x: 6, z: 2 };
  const walled = walkGrid({ cells: two, walls: [{ x: 0, y: 0, side: 'e', door: false }], cell: CELL });
  assert.ok(route(walled, a, b).pop().x < CELL, 'stops at the wall');
  const door = walkGrid({ cells: two, walls: [{ x: 0, y: 0, side: 'e', door: true }], cell: CELL });
  assert.ok(Math.abs(route(door, a, b).pop().x - b.x) < 0.5, 'through the door');
  // Indoors to outdoors only through a door.
  const out = [{ x: 0, y: 0 }, { x: 1, y: 0, outdoor: true }];
  assert.ok(route(walkGrid({ cells: out, cell: CELL }), a, b).pop().x < CELL);
});

test('two never take the same spot', () => {
  const g = walkGrid({ cells, boxes, cell: CELL, radius: 0.38 });
  const spot = { x: 4 * CELL + 2, z: 2 * CELL + 0.75 };
  const first = route(g, { x: 3 * CELL + 2, z: 2 * CELL + 0.75 }, spot).pop();
  const second = route(g, { x: 5 * CELL + 2, z: 2 * CELL + 0.75 }, spot, [{ ...first, r: 1 }]).pop();
  assert.ok(Math.hypot(first.x - second.x, first.z - second.z) >= 1, JSON.stringify([first, second]));
  assert.ok(nearestFree(g, spot.x, spot.z));
});

test('the crew look lines', () => {
  const c = readCrew({
    crew: 'character-male-a character-female-b',
    'work-grill': '0:0.45:180',
    'serve-counter_seat': '-0.22:0.62:180 0.22:0.62:180',
    'post-owner': 'counter_seat:0:0.62:180',
    'post-cook': 'grill fryer',
    pass: 'coldboard grill:0:0.5',
    carry: 'tray torso 0:0.08:0.27:0:1',
  });
  assert.deepEqual(c.models, ['character-male-a', 'character-female-b']);
  assert.deepEqual(c.work.grill, { x: 0, z: 0.45, rot: Math.PI });
  assert.equal(c.serve.counter_seat.length, 2);
  assert.equal(c.serve.counter_seat[1].x, 0.22);
  assert.deepEqual(c.post.owner, [{ unit: 'counter_seat', spot: { x: 0, z: 0.62, rot: Math.PI } }]);
  assert.deepEqual(c.post.cook.map((p) => [p.unit, p.spot]), [['grill', null], ['fryer', null]]);
  assert.deepEqual(c.pass.map((p) => p.unit), ['coldboard', 'grill']);
  assert.equal(c.pass[1].spot.z, 0.5);
  assert.equal(c.carry.model, 'tray');
  assert.equal(c.carry.bone, 'torso');
  assert.equal(c.carry.z, 0.27);
  assert.equal(readSpot('0.1:0.2').rot, null);
  assert.equal(frontSpot(0.2).rot, Math.PI);
  assert.equal(readCrew({}).carry, null);
});
