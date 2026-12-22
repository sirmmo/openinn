// How the crew are drawn: the `look` block's lines for the people who work the inn (docs/RULES.md,
// The crew in the view). The engine says who of the crew on shift is doing what (the snapshot's
// `staff`: at a station, serving a guest, clearing a seat, idle); these lines say where in a cell
// each of those is done, and what a server carries. No three.js here, so it can be tested alone.

const words = (v) => String(v ?? '').split(/\s+/).filter(Boolean);

// `x:z[:degrees]`, in cells from the unit's centre before it turns (as a model hint's parts and the
// seats' anchors): where a hand stands, and the way they face (null: towards the unit's centre).
export function readSpot(t) {
  const [x, z, deg] = String(t).split(':');
  const rot = deg === undefined || deg === '' || Number.isNaN(+deg) ? null : (+deg * Math.PI) / 180;
  return { x: +x || 0, z: +z || 0, rot };
}

// `<unit>[:x:z[:degrees]]`: a unit kind, and optionally a spot at it.
function readAt(t) {
  const [unit, ...rest] = String(t).split(':');
  return { unit, spot: rest.length ? readSpot(rest.join(':')) : null };
}

/**
 * The crew's look lines:
 *   crew <model>...                   the models a kind of crew without its own cast is drawn from
 *   work-<unit> x:z[:deg]             where a hand stands to work at the unit (default: in front)
 *   serve-<unit> x:z[:deg]...         where a hand stands to serve a guest there, one per seat anchor
 *   post-<staff> <unit>[:x:z[:deg]]...  where an idle hand of that kind waits, with no station tonight
 *   pass <unit>[:x:z[:deg]]...        where a server picks up what they carry, on the way to a guest
 *   carry <model> <bone> x:y:z:deg:scale   what a server carries, on a bone
 */
export function readCrew(raw = {}) {
  const work = {};
  const serve = {};
  const post = {};
  for (const [k, v] of Object.entries(raw)) {
    if (k.startsWith('work-')) work[k.slice(5)] = readSpot(words(v)[0] || '0:0');
    else if (k.startsWith('serve-')) serve[k.slice(6)] = words(v).map(readSpot);
    else if (k.startsWith('post-')) post[k.slice(5)] = words(v).map(readAt);
  }
  const pass = words(raw.pass).map(readAt);
  const [model, bone, place = '', ...rest] = words(raw.carry);
  const [x, y, z, deg, s] = place.split(':').map(Number);
  const carry = model ? { model, bone: bone || 'torso', x: x || 0, y: y || 0, z: z || 0, rot: ((deg || 0) * Math.PI) / 180, scale: s || 1, only: rest } : null;
  return { models: words(raw.crew), work, serve, post, pass, carry };
}

// The default spot to work at a unit: in front of it (towards +z, away from the wall behind),
// facing it. `front` is how far its front reaches from the centre, in cells.
export function frontSpot(front = 0.3) {
  return { x: 0, z: Math.min(0.62, front + 0.14), rot: Math.PI };
}
