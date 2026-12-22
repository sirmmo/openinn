// The view's varied guests (web/js/cast.js): the same seed and guest id always look the same,
// different guests differ, pinned kinds never change, and the rulesets' casts name models and
// parts that exist.   node --test tests/
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, existsSync, readdirSync } from 'node:fs';
import { readCast, pickLook, parseDress, covers, castModels, wearModels, rolesOf } from '../web/js/cast.js';

const root = new URL('..', import.meta.url).pathname;
const dressFile = JSON.parse(readFileSync(`${root}web/models/guests/dress.json`, 'utf8'));

// A ruleset's look block and guest kinds, read as the engine does (key, then the rest of the line).
function ruleset(id) {
  const text = readFileSync(`${root}games/${id}/inn.inn`, 'utf8');
  const look = {};
  const kinds = [];
  let block = null;
  for (const raw of text.split('\n')) {
    const line = raw.replace(/#.*$/, '').trim();
    if (!line) continue;
    const [k, ...rest] = line.split(/\s+/);
    if (!raw.startsWith(' ') && !raw.startsWith('\t')) {
      block = k === 'end' ? null : { kind: k, name: rest[0] };
      if (block?.kind === 'guest') kinds.push({ id: rest[0], model: null });
      continue;
    }
    if (block?.kind === 'look') look[k] = rest.join(' ');
    if (block?.kind === 'guest' && k === 'model') kinds[kinds.length - 1].model = rest[0];
  }
  return { look, kinds };
}

const LOOK = {
  dress: 'dress.json',
  'pool-young': 'character-male-e character-female-b',
  'cast-student': '@young character-female-c',
  'palette-skin': 'f6d5bd c68a63 5c3825',
  'palette-hair': '1f1b1a dcbf86',
  'palette-top': '2e3a59 7a2e35 e6e3dc 2f5a46',
  'palette-top-office': '23252b 3a3d45',
  'palette-bottom': '3b5577 26272b',
  'wear-glasses': 'aid-glasses head 0:0.1:0.08 0.5 student office !character-male-e',
  'pin-midori': 'top:5e7f6e',
  'pin-ottavio': '',
};
const KINDS = [
  { id: 'student', model: 'character-male-e' },
  { id: 'office', model: 'character-male-d' },
  { id: 'midori', model: 'character-female-b' },
  { id: 'ottavio', model: 'character-male-b' },
];

test('the same seed and guest id give the same look; another guest or seed another', () => {
  const cast = readCast(LOOK, KINDS, dressFile);
  const a = pickLook(cast, 'pratello-2026', { id: 7, kind: 'student' });
  const again = pickLook(readCast(LOOK, KINDS, dressFile), 'pratello-2026', { id: 7, kind: 'student' });
  assert.deepEqual(again, a);
  const keys = new Set();
  for (let id = 1; id <= 40; id++) keys.add(pickLook(cast, 'pratello-2026', { id, kind: 'student' }).key);
  assert.ok(keys.size >= 30, `40 students, only ${keys.size} looks`);
  const other = new Set();
  for (let id = 1; id <= 20; id++) {
    const x = pickLook(cast, 'pratello-2026', { id, kind: 'student' });
    const y = pickLook(cast, 'binario-11', { id, kind: 'student' });
    if (x.key !== y.key || x.height !== y.height) other.add(id);
  }
  assert.ok(other.size >= 18, 'another seed, other people');
});

test('looks come from the cast, the palettes and the sizes asked for', () => {
  const cast = readCast(LOOK, KINDS, dressFile);
  const models = new Set();
  for (let id = 1; id <= 200; id++) {
    const l = pickLook(cast, 's', { id, kind: 'student' });
    models.add(l.model);
    assert.ok(['character-male-e', 'character-female-b', 'character-female-c'].includes(l.model));
    assert.ok(['f6d5bd', 'c68a63', '5c3825'].includes(l.colours.skin));
    if (l.colours.top) assert.ok(['2e3a59', '7a2e35', 'e6e3dc', '2f5a46'].includes(l.colours.top));
    assert.ok(Math.abs(l.height - 1) <= 0.06 + 1e-9 && Math.abs(l.width - 1) <= 0.1);
    assert.ok(Math.abs(l.pace - 1) <= 0.08 + 1e-9);
    // Glasses never on a model that has its own.
    if (l.model === 'character-male-e') assert.equal(l.wear.length, 0);
    // Top and trousers differ.
    if (l.colours.top && l.colours.bottom) assert.notEqual(l.colours.top, l.colours.bottom);
  }
  assert.equal(models.size, 3);
  // A kind's own palette first.
  for (let id = 1; id <= 50; id++) {
    const l = pickLook(cast, 's', { id, kind: 'office' });
    assert.ok(['23252b', '3a3d45'].includes(l.colours.top));
  }
  const glasses = [...Array(200).keys()].filter((id) => pickLook(cast, 's', { id, kind: 'student' }).wear.length).length;
  assert.ok(glasses > 30 && glasses < 120, `glasses ${glasses}/200`);
});

test('named guests (pinned kinds) look the same in every game', () => {
  const cast = readCast(LOOK, KINDS, dressFile);
  const looks = new Set();
  for (const seed of ['a', 'b', 'c']) for (let id = 1; id < 30; id++) looks.add(JSON.stringify(pickLook(cast, seed, { id, kind: 'midori' })));
  assert.equal(looks.size, 1);
  const m = pickLook(cast, 'a', { id: 3, kind: 'midori' });
  assert.deepEqual([m.model, m.colours, m.height, m.width, m.wear], ['character-female-b', { top: '5e7f6e' }, 1, 1, []]);
  const o = pickLook(cast, 'x', { id: 9, kind: 'ottavio' });
  assert.deepEqual([o.model, o.colours, o.height], ['character-male-b', {}, 1]);
});

test('a ruleset without variety lines: each kind its own model, sizes only', () => {
  const cast = readCast({}, KINDS, null);
  const l = pickLook(cast, 's', { id: 1, kind: 'office' });
  assert.equal(l.model, 'character-male-d');
  assert.deepEqual(l.colours, {});
  assert.deepEqual(l.wear, []);
});

test('dress maps: cells, bones and regions', () => {
  const [a, b, c] = parseDress('hair:7:3@head!face top:5:2@torso,arm skin:=Skin');
  assert.deepEqual(a, { role: 'hair', x: 7, y: 3, bones: ['head'], unless: ['face'] });
  assert.deepEqual(b.bones, ['torso', 'arm']);
  assert.equal(c.material, 'Skin');
  const regions = { face: [-0.1, 0.4, 0.15, 0.1, 0.5, 0.2] };
  assert.ok(covers(a, 'head', [0, 0.6, 0.16], regions));
  assert.ok(!covers(a, 'head', [0, 0.45, 0.16], regions), 'the mouth keeps its colour');
  assert.ok(!covers(a, 'torso', [0, 0.6, 0.16], regions));
  assert.ok(covers(b, 'arm-left', [0, 0, 0], regions), 'arm covers arm-left');
  assert.ok(!covers(b, 'leg-left', [0, 0, 0], regions));
});

test('every built-in ruleset casts models that exist, with parts to colour', () => {
  const have = new Set(readdirSync(`${root}web/models/guests`).filter((f) => f.endsWith('.glb')).map((f) => f.slice(0, -4)));
  for (const id of readdirSync(`${root}games`)) {
    const { look, kinds } = ruleset(id);
    const cast = readCast(look, kinds, dressFile);
    for (const m of [...castModels(cast), ...wearModels(cast)]) assert.ok(have.has(m), `${id}: no model ${m}`);
    for (const k of kinds) {
      assert.ok(cast.casts[k.id].length, `${id}: ${k.id} has no model`);
      const looks = new Set();
      for (let gid = 1; gid <= 30; gid++) {
        const l = pickLook(cast, 'seed', { id: gid, kind: k.id });
        looks.add(`${l.key}|${l.height.toFixed(3)}`);
        for (const role of rolesOf(cast, l.model)) {
          if (cast.palettes[`${role}-${k.id}`] || cast.palettes[role]) assert.ok(l.colours[role], `${id}: ${k.id} ${role}`);
        }
      }
      assert.ok(looks.size >= 10, `${id}: ${k.id} has only ${looks.size} looks in 30 guests`);
    }
    assert.ok(existsSync(`${root}web/models/guests/${look.dress}`));
  }
});
