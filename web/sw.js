// Service worker: makes OpenInn's rulesets installable and playable offline. One worker serves
// the whole page (play/), so all three apps (The Gilded Mimic, The Slow Orbit, The Wheatsheaf)
// share it and its cache.
//
// On install it stores the page, its code, the engine, three.js, and everything tools/site.sh
// lists in offline.json: the rulesets, the models and the icons (about 12 MB), so every ruleset
// plays offline from the first visit. Code and data are fetched from the network first, so a
// new deploy shows up on the next load, and fall back to the cache when offline; models,
// textures and icons rarely change and are served from the cache first. Other sites (Google's
// fonts) and non-GET requests are never touched.

const BUILD = '__BUILD__';            // replaced with the commit id when deploying
const CACHE = `openinn-${BUILD}`;
const CORE = [
  './', 'index.html', 'style.css', 'openinn.wasm',
  'js/app.js', 'js/main.js', 'js/engine.js', 'js/view.js', 'js/cast.js', 'js/crew.js', 'js/walk.js', 'js/numbers.js', 'js/wavedash.js',
  'vendor/three.module.min.js', 'vendor/jsm/loaders/GLTFLoader.js',
  'vendor/jsm/utils/BufferGeometryUtils.js', 'vendor/jsm/utils/SkeletonUtils.js',
  'js/achievements.js', 'js/foundry.js', 'js/ofm-scene.js', 'vendor/openachievements/openachievements.js', 'vendor/openachievements/openachievements.wasm',
  ...['dungeon-inn', 'slow-orbit', 'village-inn'].flatMap(g => [
    `manifest-${g}.webmanifest`, `games/${g}/files.json`,
    ...['icon-192', 'icon-512', 'maskable-512', 'apple-touch-icon', 'favicon-32'].map(i => `icons/${g}/${i}.png`),
  ]),
];
const STATIC = /\.(glb|gltf|bin|png|jpg|jpeg)$/;

self.addEventListener('install', event => {
  event.waitUntil((async () => {
    const cache = await caches.open(CACHE);
    // Revalidated, so a new build never stores a stale copy from the browser's HTTP cache.
    const fresh = url => new Request(url, { cache: 'no-cache' });
    await cache.addAll(CORE.map(fresh));
    // The rest of the game: the rulesets' files and every model.
    try {
      const files = await (await fetch('offline.json', { cache: 'no-cache' })).json();
      await cache.addAll(files.filter(f => !CORE.includes(f)).map(f => fresh(encodeURI(f))));
    } catch { /* they will be cached as they are used */ }
    await self.skipWaiting();
  })());
});

self.addEventListener('activate', event => {
  event.waitUntil((async () => {
    for (const key of await caches.keys()) {
      if (key.startsWith('openinn-') && key !== CACHE) await caches.delete(key);
    }
    await self.clients.claim();
  })());
});

self.addEventListener('fetch', event => {
  const req = event.request;
  const url = new URL(req.url);
  const scope = new URL(self.registration.scope);
  if (req.method !== 'GET' || url.origin !== scope.origin || !url.pathname.startsWith(scope.pathname)) return;
  event.respondWith(STATIC.test(url.pathname) ? cacheFirst(req) : networkFirst(req));
});

async function cacheFirst(req) {
  const hit = await caches.match(req);
  return hit || refresh(req);
}

async function networkFirst(req) {
  try {
    return await refresh(req);
  } catch (err) {
    // The page is opened with query strings (?game=…, ?seed=…, ?mode=…); any copy of it will do.
    const hit = await caches.match(req, { ignoreSearch: req.mode === 'navigate' });
    if (hit) return hit;
    throw err;
  }
}

async function refresh(req) {
  const res = await fetch(req);
  if (res.ok && res.type === 'basic') {
    const copy = res.clone();
    caches.open(CACHE).then(c => c.put(req, copy));
  }
  return res;
}
