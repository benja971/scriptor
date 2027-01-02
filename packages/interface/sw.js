// Service worker du téléphone : ouvre l'app sans réseau et reçoit les partages.
import { flush, share } from './phone.js';

// Le serveur y met l'empreinte des fichiers : voir `packages/app-version`.
const VERSION = 'dev';
const FILES = [
  '/',
  '/app.css',
  '/app.js',
  '/app-state.js',
  '/dates.js',
  '/devices.js',
  '/pairing.js',
  '/parts.js',
  '/status.js',
  '/tidy.js',
  '/settings.js',
  '/sends.js',
  '/share-sheet.js',
  '/route.js',
  '/filters.js',
  '/notes.js',
  '/viewer.js',
  '/quick-actions.js',
  '/finder.js',
  '/profile.js',
  '/card.js',
  '/library.js',
  '/dom.js',
  '/entry.js',
  '/actions.js',
  '/ai-page.js',
  '/assistants.js',
  '/relay-page.js',
  '/detail.js',
  '/reread.js',
  '/pictures.js',
  '/seek.js',
  '/search.js',
  '/laptop.js',
  '/phone.js',
  '/relay.js',
  '/motion.js',
  '/scan.js',
  '/adder.js',
  '/drop.js',
  '/vendor/snowball.js',
  '/manifest.webmanifest',
  '/fonts/inter.woff2',
  '/icons/favicon.svg',
  '/icons/icon.svg',
  '/icons/mnesie.svg',
];

const worker = /** @type {WorkerScope} */ (/** @type {unknown} */ (self));

self.addEventListener('install', (event) => {
  const requests = FILES.map((file) => new Request(file, { cache: 'reload' }));
  event.waitUntil(caches.open(VERSION).then((cache) => cache.addAll(requests)).then(() => worker.skipWaiting()));
});

self.addEventListener('activate', (event) => {
  event.waitUntil(
    caches
      .keys()
      .then((names) => Promise.all(names.filter((name) => name !== VERSION).map((name) => caches.delete(name))))
      .then(() => worker.clients.claim()),
  );
});

// Le partage est écrit sur le téléphone avant toute réponse, puis envoyé.
const receiveShare = async (event) => {
  try {
    const form = await event.request.formData();
    const text = ['text', 'url', 'title'].map((name) => form.get(name)).filter(Boolean).join('\n');
    const id = await share(text);
    await worker.registration.sync?.register('outbox').catch(() => {});
    event.waitUntil(flush().catch(() => {}));
    return Response.redirect(`/#/partage/${id}`, 303);
  } catch (error) {
    return Response.redirect(`/#/partage-refuse/${encodeURIComponent(error.message)}`, 303);
  }
};

self.addEventListener('fetch', (event) => {
  const { request } = event;
  const url = new URL(request.url);
  if (url.origin !== location.origin) return;
  if (request.method === 'POST' && url.pathname === '/partage') {
    event.respondWith(receiveShare(event));
    return;
  }
  if (request.method !== 'GET' || url.pathname.startsWith('/v1/')) return;
  // Tout le reste vient du relais, dont l'APK.
  if (!FILES.includes(url.pathname)) return;
  event.respondWith(
    caches
      .open(VERSION)
      .then((cache) => cache.match(url.pathname))
      .then((known) => known ?? fetch(request)),
  );
});

self.addEventListener('sync', (event) => {
  if (event.tag === 'outbox') event.waitUntil(flush());
});
