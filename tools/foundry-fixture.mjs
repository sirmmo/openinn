// Writes tests/fixtures/foundry-<ruleset>.json for tests/foundry.test.mjs: the engine's view and
// catalog of an inn built from the start of the ruleset's bot.plan (its first `lines` lines), with
// only what the export reads. Needs the engine built as WebAssembly first:
//   cargo build --profile wasm --target wasm32-unknown-unknown -p openinn-web
//   node tools/foundry-fixture.mjs village-inn 40
import { readFileSync, readdirSync, writeFileSync } from 'node:fs';

const [id = 'village-inn', lines = '40'] = process.argv.slice(2);
const root = new URL('..', import.meta.url).pathname;
const wasm = readFileSync(`${root}target/wasm32-unknown-unknown/wasm/openinn_web.wasm`);
const { instance } = await WebAssembly.instantiate(wasm, {});
const w = instance.exports;
const call = (req) => {
  const bytes = new TextEncoder().encode(JSON.stringify(req));
  const ptr = w.inn_alloc(bytes.length);
  new Uint8Array(w.memory.buffer, ptr, bytes.length).set(bytes);
  const out = w.inn_call(ptr, bytes.length);
  return JSON.parse(new TextDecoder().decode(new Uint8Array(w.memory.buffer, out, w.inn_out_len())));
};
const dir = `${root}games/${id}/`;
const files = readdirSync(dir).filter((f) => /\.(inn|gbx|idle|toml)$/.test(f)).map((f) => [f, readFileSync(dir + f, 'utf8')]);
// A plan first (as a Dwellings import is): the day-one rooms, an inner wall with a door between
// the common room and the kitchen, and a room upstairs by a stair.
const PLAN = {
  do: 'plan',
  cells: [[6, 1, 0, 'porch'], [6, 2, 0, 'porch'], [5, 1, 0, 'taproom'], [5, 2, 0, 'taproom'], [4, 1, 0, 'taproom'], [4, 2, 0, 'taproom'],
    [3, 1, 0, 'kitchen'], [2, 1, 0, 'kitchen'], [3, 2, 0, 'cellar'], [7, 1, 0, 'yard'], [8, 1, 0, 'yard'], [6, 2, 1, 'chamber'], [5, 2, 1, 'chamber']]
    .map(([x, y, z, room]) => ({ x, y, z, room })),
  walls: [{ x: 3, y: 1, z: 0, side: 'e', door: true }, { x: 3, y: 2, z: 0, side: 'e', door: false }],
  stairs: [{ x: 6, y: 2, z: 0 }],
};
let res = call({ op: 'start', files, seed: 'foundry', commands: id === 'village-inn' ? [PLAN] : null, mode: 'season' });
if (res.error && id === 'village-inn') res = call({ op: 'start', files, seed: 'foundry', commands: null, mode: 'season' });
if (res.error) throw new Error(res.error);
const plan = readFileSync(`${dir}bot.plan`, 'utf8').split('\n').map((l) => l.replace(/#.*/, '').trim()).filter(Boolean).slice(0, +lines);
let done = 0;
for (const l of plan) {
  const [what, x, y, ...rest] = l.split(/\s+/);
  const z = rest.length > 1 ? +rest[0] : 0;
  const arg = rest[rest.length - 1];
  const cmd = what === 'dig' ? { do: 'dig', x: +x, y: +y, z, room: arg } : what === 'build' ? { do: 'build', x: +x, y: +y, z, unit: arg } : null;
  if (!cmd) continue;
  const r = call({ op: 'apply', command: cmd });
  if (!r.error) { res = { ...res, ...r }; done++; }
}
const v = res.view;
const catalog = res.catalog ?? call({ op: 'start', files, seed: 'foundry', commands: null, mode: 'season' }).catalog;
const out = {
  ruleset: id,
  view: {
    name: v.name, grid: v.grid,
    cells: v.cells.map(({ x, y, z, room, finish }) => ({ x, y, z, room, finish })),
    walls: v.walls, units: v.units.map(({ x, y, z, unit, model, rot }) => ({ x, y, z, unit, model, rot })),
  },
  catalog: {
    inn: catalog.inn, look: catalog.look,
    rooms: catalog.rooms.map(({ id: rid, name, colour, floor, outdoor, covered, finishes }) => ({ id: rid, name, colour, floor, outdoor, covered, finishes })),
    units: catalog.units.map(({ id: uid, name, model, stairs }) => ({ id: uid, name, model, stairs })),
  },
};
writeFileSync(`${root}tests/fixtures/foundry-${id}.json`, JSON.stringify(out) + '\n');
console.log(`${id}: ${done} of ${plan.length} commands, ${out.view.cells.length} cells, ${out.view.units.length} units, ${out.view.walls.length} walls`);
