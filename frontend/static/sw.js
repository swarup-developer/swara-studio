// Swara Studio — Lightweight Offline-Friendly Service Worker
const CACHE_NAME = 'swara-studio-v5';
const APP_SHELL = [
	'/',
	'/studio/',
	'/help/',
	'/accessibility/',
	'/manifest.webmanifest',
	'/icon.svg'
];

self.addEventListener('install', (event) => {
	event.waitUntil(
		caches
			.open(CACHE_NAME)
			.then((cache) => cache.addAll(APP_SHELL))
			.catch(() => {})
			.then(() => self.skipWaiting())
	);
});

self.addEventListener('activate', (event) => {
	event.waitUntil(
		caches
			.keys()
			.then((keys) => Promise.all(keys.filter((k) => k.startsWith("swara-studio-") && k !== CACHE_NAME).map((k) => caches.delete(k))))
			.then(() => self.clients.claim())
	);
});

self.addEventListener('fetch', (event) => {
	const req = event.request;
	if (req.method !== 'GET') return;
	const url = new URL(req.url);

	// Always hit the network for live API routes and external audio samples
	if (url.origin !== self.location.origin || url.search || req.headers.has('authorization') ||
		!APP_SHELL.includes(url.pathname) && !url.pathname.startsWith('/_app/immutable/')) {
		return;
	}

	// Network-first for HTML navigations; cache fallback when offline
	if (req.mode === 'navigate') {
		event.respondWith(
			fetch(req)
				.then((res) => {
					if (!res.ok || /no-store|private/i.test(res.headers.get('cache-control') || '')) return res;
					const clone = res.clone();
					caches.open(CACHE_NAME).then((c) => c.put(req, clone)).catch(() => {});
					return res;
				})
				.catch(() => caches.match(req).then((r) => r || new Response('Swara Studio is unavailable offline.', { status: 503, headers: { 'Content-Type': 'text/plain' } })))
		);
		return;
	}

	// Cache-first for static assets
	event.respondWith(
		caches.match(req).then(
			(cached) =>
				cached ||
				fetch(req).then((res) => {
					if (res.ok && !/no-store|private/i.test(res.headers.get('cache-control') || '')) {
						const clone = res.clone();
						caches.open(CACHE_NAME).then((c) => c.put(req, clone)).catch(() => {});
					}
					return res;
				})
		)
	);
});
