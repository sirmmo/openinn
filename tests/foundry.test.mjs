// Export to Foundry (web/js/foundry.js): a level of an inn as an ofm-scene/1 description, with
// its 3d block. The inns are the engine's own (tests/fixtures/foundry-*.json, made by
// tools/foundry-fixture.mjs).   node --test tests/
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, existsSync } from 'node:fs';
import { toFoundryScene, modelFile, lookOf, parts, MARGIN } from '../web/js/foundry.js';
import { sceneCode, readSceneCode } from '../web/js/ofm-scene.js';

const root = new URL('..', import.meta.url).pathname;
const fixture = (id) => JSON.parse(readFileSync(`${root}tests/fixtures/foundry-${id}.json`, 'utf8'));
const BASE = 'https://ingmmo.com/openinn/play/';

test('a level of the inn as an ofm-scene/1 description of 5-foot squares', () => {
  const { view, catalog } = fixture('village-inn');
  const d = toFoundryScene(view, catalog, { level: 0, base: BASE });
  assert.equal(d.format, 'ofm-scene/1');
  assert.equal(d.source, 'openinn');
  assert.deepEqual(d.grid, { type: 'square', distance: 5, units: 'ft' });
  assert.deepEqual(d.size, [view.grid[0] + 2 * MARGIN, view.grid[1] + 2 * MARGIN]);
  const cells = view.cells.filter((c) => c.z === 0);
  assert.equal(d.floors.length, cells.length);
  for (const w of d.walls) assert.ok(w.c.every((v) => v >= 0 && v <= Math.max(...d.size)) && ['wall', 'door'].includes(w.kind));
  // the inner door between the common room and the kitchen, and the front door
  assert.ok(d.walls.some((w) => w.kind === 'door' && w.c.join() === [5, 2, 5, 3].join()), 'the kitchen door (cell 3,1 east)');
  const [ex, ey] = catalog.inn.entrance;
  assert.ok(d.walls.some((w) => w.kind === 'door' && w.c[1] === ey + MARGIN && w.c[3] === ey + MARGIN && w.c[0] <= ex + MARGIN && w.c[2] >= ex + 1 + MARGIN), 'the front door');
  // the yard is outdoors: no wall between the porch and it, nor round it
  assert.ok(d.notes.some((n) => /yard/i.test(n.text)));
  assert.ok(d.lights.some((l) => l.kind === 'fire'), 'the kitchen range is lit');
  assert.equal(d.props.length, view.units.filter((u) => u.z === 0).length);
});

test('the other level: its own cells, walls and models, its floor above', () => {
  const { view, catalog } = fixture('village-inn');
  const up = toFoundryScene(view, catalog, { level: 1, base: BASE });
  assert.equal(up.floors.length, view.cells.filter((c) => c.z === 1).length);
  assert.match(up.title, /Floor 2/);
  const t = up['3d'];
  assert.equal(t.level, 1);
  assert.ok(t.levels[1].floor > t.levels[0].floor, 'the floor above is higher');
  assert.throws(() => toFoundryScene(view, catalog, { level: 5, base: BASE }), /Nothing is dug/);
});

test('the 3d block: the floors and the furniture as the ruleset\'s models, all with an open licence', async () => {
  for (const id of ['village-inn', 'dungeon-inn', 'slow-orbit']) {
    const { view, catalog } = fixture(id);
    const d = toFoundryScene(view, catalog, { level: 0, base: BASE });
    const t = d['3d'];
    assert.ok(t, `${id} has 3d`);
    assert.equal(t.base, BASE);
    assert.ok(t.models.length >= view.cells.filter((c) => c.z === 0).length, `${id}: a floor a cell at least`);
    for (const m of t.models) {
      assert.ok(existsSync(`${root}web/${m.src}`), `${id}: ${m.src} is in web/`);
      const c = t.credits[m.credit];
      assert.ok(c && ['CC0', 'CC-BY-4.0'].includes(c.licence) && c.text, `${id}: ${m.src} credited`);
      assert.ok(m.x > 0 && m.y > 0 && m.x < d.size[0] && m.y < d.size[1], `${id}: ${m.src} inside`);
      assert.ok(m.scale > 0);
    }
    assert.equal(t.left, undefined, `${id}: every model has a licence line`);
    assert.deepEqual((await readSceneCode(await sceneCode(d)))['3d'], t);
  }
});

test('the credits come out whole, addresses and all', () => {
  for (const id of ['village-inn', 'dungeon-inn', 'slow-orbit']) {
    const { view, catalog } = fixture(id);
    const { credits } = toFoundryScene(view, catalog, { level: 0, base: BASE })['3d'];
    assert.ok(Object.keys(credits).length > 0, `${id} has credits`);
    for (const [k, c] of Object.entries(credits)) {
      assert.match(c.text, /\(https:\/\/[^ ]+\)/, `${id}: ${k} keeps its address`);
      assert.match(c.text, /CC0$/, `${id}: ${k} is not cut short`);
    }
  }
  const { view, catalog } = fixture('village-inn');
  const { credits } = toFoundryScene(view, catalog, { level: 0, base: BASE })['3d'];
  assert.equal(credits.kaykit.text, "KayKit Dungeon Pack by Kay Lousberg (https://www.kaylousberg.com), CC0; its mushrooms from Kenney's Nature Kit (https://kenney.nl), CC0");
  // model-base, read from the look as the engine gives it
  assert.equal(lookOf({ 'model-base': 'https://ingmmo.com/nagori/' }).base, 'https://ingmmo.com/nagori/');
});

test('the furniture stands where the view stands it: turned with the unit, its back to a wall', () => {
  const look = { models: 'kaykit gltf', furniture: '1', 'licence-kaykit': 'CC0 KayKit' };
  const catalog = {
    inn: { id: 'x', name: 'X', entrance: [0, 0], down: false }, look,
    rooms: [{ id: 'r', name: 'Room', colour: '#aa8866', floor: '' }],
    units: [{ id: 'table', name: 'Table', model: 'table chair:0:-0.32:0' }],
  };
  const view = { grid: [3, 3, 1], cells: [{ x: 1, y: 1, z: 0, room: 'r' }], walls: [], units: [{ x: 1, y: 1, z: 0, unit: 'table', model: 'table chair:0:-0.32:0', rot: 1 }] };
  const d = toFoundryScene(view, catalog, { base: BASE });
  const [table, chair] = d['3d'].models;
  // undug all round: its back to the north (yaw 0), then a quarter turn clockwise
  assert.deepEqual([table.x, table.y, table.rot], [2.5, 2.5, 90]);
  // the chair 0.32 north of the table before the turn: east of it after a clockwise quarter
  assert.deepEqual([chair.x, chair.y], [2.82, 2.5]);
  assert.equal(chair.scale, 0.25, 'a cell is 4 of the models\' units');
  assert.equal(d.walls.length, 4, 'a lone room walled all round');
});

test('no licence line, no model: bought or unmarked art never leaves the game', () => {
  const L = lookOf({ models: 'kaykit gltf', 'licence-kaykit': 'CC0 KayKit', 'licence-rifugio/range': 'CC-BY-4.0 3D models by vinish.dev (https://vinish.dev/free-3d-models/), CC BY 4.0' });
  assert.equal(modelFile('table', L).licence, 'CC0');
  assert.equal(modelFile('rifugio/range', L).licence, 'CC-BY-4.0');
  assert.match(modelFile('rifugio/range', L).text, /vinish\.dev/);
  assert.equal(modelFile('rifugio/bunk', L), null, 'its folder has no line');
  assert.equal(modelFile('nagori/lantern', L), null);
  assert.equal(modelFile('sprites/guttykreum.png', L), null, 'pictures are not models');
  // the most precise line wins
  const M = lookOf({ 'licence-rifugio': 'CC0 made for Rifugio', 'licence-rifugio/range': 'CC-BY-4.0 vinish.dev' });
  assert.equal(modelFile('rifugio/range', M).licence, 'CC-BY-4.0');
  assert.equal(modelFile('rifugio/dryrack', M).licence, 'CC0');
  // a ruleset without licence lines exports its scene, without models
  const { view, catalog } = fixture('village-inn');
  const look = Object.fromEntries(Object.entries(catalog.look).filter(([k]) => !k.startsWith('licence-')));
  const d = toFoundryScene(view, { ...catalog, look }, { base: BASE });
  assert.equal(d['3d'], undefined);
  assert.ok(d.walls.length > 0);
  assert.deepEqual(parts('a b:1:2:90:0.5:0.1')[1], { name: 'b', x: 1, z: 2, y: 0.1, deg: 90, scale: 0.5 });
});
