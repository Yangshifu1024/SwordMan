// Only game files under this installation. Never intercept saves, API calls
// or another game served from a different subdirectory on the same origin.
const root = self.registration.scope;
const name = 'swordman:' + root;
const index = root + 'index.html';
self.addEventListener('install', event => event.waitUntil(self.skipWaiting()));
self.addEventListener('activate', event => event.waitUntil(self.clients.claim()));
self.addEventListener('fetch', event => {
  const request = event.request;
  if (request.method !== 'GET') return;
  const url = new URL(request.url);
  url.search = '';
  if (request.mode === 'navigate' && (url.href === root || url.href === index)) {
    // A new deployment is visible immediately. The offline shell is
    // replaced only after the page has successfully started that build.
    event.respondWith(fetch(request, {cache: 'no-cache'}).catch(async () =>
      (await caches.open(name)).match(index)));
  } else if (url.href.startsWith(root) &&
             /^[a-f0-9]{20}\.(js|png|wasm\.pack)$/.test(url.href.slice(root.length))) {
    event.respondWith(caches.open(name).then(cache => cache.match(request))
      .catch(() => null).then(hit => hit || fetch(request)));
  }
});
