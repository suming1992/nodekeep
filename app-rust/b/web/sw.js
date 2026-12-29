const release = '@RELEASE@'
const scope = self.registration.scope
const scopeURL = new URL(scope)
const prefix = `nodekeep-rust-b:${encodeURIComponent(scope)}:`
const verifiedPrefix = `${prefix}verified:`
const name = verifiedPrefix + release
const cacheLimit = 3
const index = new URL('./index.html', scope).href
const assetsPath = new URL('./assets/', scope).pathname
const rollover = new URL('./.offline-rollover', scope).href
const checksums = '@CHECKSUMS@'
const essentialTypes = {
  html: ['text/html'],
  js: ['text/javascript', 'application/javascript', 'application/x-javascript'],
  css: ['text/css'],
}

async function releaseCaches() {
  return (await caches.keys()).filter(
    (key) =>
      key.startsWith(prefix) && /^(?:verified:)?[0-9a-f]{20}$/.test(key.slice(prefix.length)),
  )
}

async function verify(path, response, expected) {
  const types = essentialTypes[path.split('.').pop()]
  const mime = response.headers.get('content-type')?.split(';')[0].trim().toLowerCase()
  if (response.status !== 200 || (types && !types.includes(mime))) {
    throw new Error(`NodeKeep release could not load ${path}`)
  }
  const digest = await crypto.subtle.digest('SHA-256', await response.clone().arrayBuffer())
  const hash = Array.from(new Uint8Array(digest), (byte) =>
    byte.toString(16).padStart(2, '0'),
  ).join('')
  if (hash !== expected) throw new Error(`NodeKeep release did not verify ${path}`)
}

async function install() {
  const registration = self.registration
  const { active, installing } = registration
  function checkInstallTurn() {
    if (
      registration.waiting ||
      (active && active.state !== 'activated') ||
      registration.active !== active ||
      registration.installing !== installing ||
      installing?.state !== 'installing'
    ) {
      throw new Error('NodeKeep is waiting for an earlier update')
    }
  }
  checkInstallTurn()

  const existing = await releaseCaches()
  if (existing.includes(prefix + release))
    throw new Error('NodeKeep release collides with a legacy cache')
  const incomplete = new Set(
    (
      await Promise.all(
        existing
          .filter((key) => key.startsWith(verifiedPrefix))
          .map(async (cacheName) =>
            (await caches.match(index, { cacheName })) ? null : cacheName,
          ),
      )
    ).filter(Boolean),
  )
  const others = existing.filter((key) => key !== name && !incomplete.has(key))

  // Check every network response and any existing entries before making changes.
  // A rollback may reuse identical entries, but cannot overwrite a live release.
  const files = new Map(
    await Promise.all(
      Object.entries(checksums).map(async ([path, hash]) => {
        const url = new URL(path, scope).href
        const response = await fetch(url, { cache: 'no-store', redirect: 'error' })
        await verify(path, response, hash)
        const cached = incomplete.has(name) ? null : await caches.match(url, { cacheName: name })
        if (cached) await verify(path, cached, hash)
        return [url, cached ? null : response]
      }),
    ),
  )

  const waitForClients =
    others.length >= cacheLimit ||
    (!incomplete.has(name) && (await caches.match(rollover, { cacheName: name })))

  // Install jobs for this registration are serialized by the browser. Keep an
  // actual waiting/activating worker intact and recheck after the async reads.
  checkInstallTurn()
  // Verified workers write the entry last. An entryless verified cache is an
  // abandoned write once the earlier worker can no longer be in transition.
  // A complete cache may still serve an old tab, even with a rollover marker.
  await Promise.all([...incomplete].map((key) => caches.delete(key)))
  const cache = await caches.open(name)
  try {
    if (waitForClients) await cache.put(rollover, new Response())
    for (const [url, response] of files) {
      if (url !== index && response) await cache.put(url, response)
    }
    const entry = files.get(index)
    if (entry) await cache.put(index, entry)
  } catch (error) {
    if (!existing.includes(name) || incomplete.has(name)) await caches.delete(name)
    throw error
  }
  if (!waitForClients) await self.skipWaiting()
}

self.addEventListener('install', (event) => event.waitUntil(install()))
self.addEventListener('activate', (event) => {
  event.waitUntil(
    (async () => {
      // A live document holds a shared lock even before its first optional fetch.
      const lazy = 'nodekeep-lazy:' + encodeURIComponent(scope) + ':'
      if (self.navigator.locks) {
        for (const key of await caches.keys()) {
          if (key.startsWith(lazy) && key !== lazy + release) {
            await self.navigator.locks.request(key,{ifAvailable:true},lock=>lock && caches.delete(key))
          }
        }
      }
      if (await caches.match(rollover, { cacheName: name })) {
        // With no skipWaiting, the browser waits for the outgoing worker's clients.
        // Leave uncontrolled documents alone, including old pages opened via bypass.
        await Promise.all(
          (await releaseCaches()).filter((key) => key !== name).map((key) => caches.delete(key)),
        )
        await (await caches.open(name)).delete(rollover)
      } else {
        // Claimed tabs may still request the immutable assets of earlier releases.
        await self.clients.claim()
      }
    })(),
  )
})

async function installedPage() {
  return (
    (await caches.match(index, { cacheName: name })) ??
    new Response('The installed NodeKeep files are unavailable. / 已安装的 NodeKeep 文件不可用。', {
      status: 503,
      headers: { 'content-type': 'text/plain; charset=utf-8' },
    })
  )
}

async function installedAsset(url, version) {
  const cacheName = verifiedPrefix + version
  if (version === release || (await caches.match(index, { cacheName }))) {
    return (await caches.match(url, { cacheName })) ?? new Response(null, { status: 404 })
  }
  // An already open pre-verification tab can still read its exact legacy URLs.
  return (
    (await caches.match(url, { cacheName: prefix + version })) ??
    new Response(null, { status: 404 })
  )
}

self.addEventListener('fetch', (event) => {
  const { request } = event
  if (request.method !== 'GET') return
  const url = new URL(request.url)
  if (url.origin !== scopeURL.origin) return
  const page = url.origin + url.pathname
  if (request.mode === 'navigate' && (page === scope || page === index)) {
    event.respondWith(installedPage())
  } else if (url.pathname.startsWith(assetsPath)) {
    if (/^[0-9a-f]{20}\/lazy\//.test(url.pathname.slice(assetsPath.length))) return
    // Optional unicode subsets use the browser HTTP cache and system fallback.
    if (/^[0-9a-f]{20}\/fonts\/[^/]+\.woff2$/.test(url.pathname.slice(assetsPath.length))) return
    const version = /^([0-9a-f]{20})\/.+/.exec(url.pathname.slice(assetsPath.length))?.[1]
    if (version) {
      url.search = ''
      event.respondWith(installedAsset(url.href, version))
    }
  }
})
