const release = '@RELEASE@'
const scope = self.registration.scope
const scopeURL = new URL(scope)
const prefix = `nodekeep-rust-b:${encodeURIComponent(scope)}:`
const verifiedPrefix = `${prefix}verified:`
const name = verifiedPrefix + release
const optionalFiles = '@OPTIONAL@'
const lazy = 'nodekeep-lazy:' + encodeURIComponent(scope) + ':'
const legacy = ['nodekeep-beta','workbox'].map(id => id + '-precache-v2-' + scope)
const uncached = { cache: 'no-store', redirect: 'error', referrerPolicy: 'no-referrer' }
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

// Only an older worker ignores the release handshake. Never displace a
// verified worker waiting for earlier windows to finish a cache rollover.
function recognizesRelease(worker) {
  return new Promise(resolve => {
    const {port1, port2} = new MessageChannel()
    const finish = value => { clearTimeout(timer); port1.close(); resolve(value) }
    const timer = setTimeout(() => finish(false), 500)
    port1.onmessage = event => finish(/^[0-9a-f]{20}$/.test(event.data))
    try { worker.postMessage({type:'NODEKEEP_RELEASE'}, [port2]) }
    catch { finish(false) }
  })
}

async function cleanLegacy(client) {
  const windows = await self.clients.matchAll({type:'window', includeUncontrolled:true})
  if (windows.length !== 1 || windows[0].id !== client?.id) return
  const url = new URL(client.url)
  if (![scope, index].includes(url.origin + url.pathname)) return
  await Promise.all(legacy.map(key => caches.delete(key)))
}

self.addEventListener('message', event => {
  if (event.data?.type === 'NODEKEEP_RELEASE') event.ports[0]?.postMessage(release)
  if (event.data?.type === 'NODEKEEP_STARTED' && event.data.release === release)
    event.waitUntil(cleanLegacy(event.source))
})

// Optional assets are not part of the installation download. Only carry
// forward bytes matching this release; keep the old cache on storage errors.
async function carryForward(key) {
  const version = key.slice(lazy.length)
  if (!/^[0-9a-f]{20}$/.test(version) || version === release) return
  const target = await caches.open(lazy + release)
  for (const [file, [size, hash]] of Object.entries(optionalFiles)) {
    const path = id => new URL('./assets/' + id + '/lazy/' + file, scope).href
    const hit = await caches.match(path(version), {cacheName:key})
    if (!hit || hit.status !== 200) continue
    const bytes = await hit.arrayBuffer()
    if (bytes.byteLength !== size) continue
    const digest = new Uint8Array(await crypto.subtle.digest('SHA-256', bytes))
    if (Array.from(digest, b => b.toString(16).padStart(2,'0')).join('') === hash)
      await target.put(path(release), new Response(bytes))
  }
}

async function install() {
  const registration = self.registration
  const { active, installing, waiting } = registration
  const replaceable = waiting && !(await recognizesRelease(waiting)) ? waiting : null
  function checkInstallTurn() {
    if (
      (registration.waiting && registration.waiting !== replaceable) ||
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
        const response = await fetch(url === index ? scope : url, uncached)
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
      for (const key of await caches.keys()) {
        if (!key.startsWith(lazy) || key === lazy + release ||
            !/^[0-9a-f]{20}$/.test(key.slice(lazy.length))) continue
        try {
          if (self.navigator.locks) {
            await self.navigator.locks.request(key, {ifAvailable:true}, async lock => {
              await carryForward(key)
              if (lock) await caches.delete(key)
            })
          } else await carryForward(key)
        } catch { /* Optional storage cannot prevent activation. */ }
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

async function currentPage() {
  if (!self.navigator.onLine) return installedPage()
  try {
    const options = {...uncached, signal: AbortSignal.timeout(2000)}
    const response = await fetch(scope, options)
    const mime = r => r.headers.get('content-type')?.split(';')[0].trim().toLowerCase()
    if (response.status !== 200 || mime(response) !== 'text/html') return installedPage()
    const html = await response.clone().text()
    if (/\bdata-release\b/i.test(html) || !html.includes('<title>NodeKeep</title>'))
      return installedPage()
    const script = /<script\b[^>]*\btype="module"[^>]*\ssrc="(\.\/assets\/[\w.-]+\.js)"/i.exec(html)?.[1]
    if (!script) return installedPage()
    const main = await fetch(new URL(script, scope), options)
    if (main.status !== 200 || !essentialTypes.js.includes(mime(main))) return installedPage()
    // The first bytes are enough. The whole old script is 2 MB and would miss the limit on a slow link.
    const reader = main.body.getReader()
    const { value } = await reader.read()
    void reader.cancel().catch(() => {})
    if (!value?.length) return installedPage()
    self.registration.waiting?.postMessage({type:'SKIP_WAITING'})
    return response
  } catch { return installedPage() }
}

async function legacyAsset(request) {
  const response = await fetch(request, {referrerPolicy:'no-referrer'}).catch(() => null)
  if (response?.ok && !response.headers.get('content-type')?.startsWith('text/html')) return response
  for (const cacheName of legacy) {
    const hit = await caches.match(request, {cacheName, ignoreSearch:true})
    if (hit) return hit
  }
  return response ?? Response.error()
}

async function installedPage() {
  return (
    (await caches.match(index, { cacheName: name })) ??
    new Response('The installed NodeKeep files are unavailable. / 已安装的 NodeKeep 文件不可用。', {
      status: 503,
      headers: { 'content-type': 'text/plain; charset=utf-8' },
    })
  )
}

async function installedAsset(url, version, request) {
  const cacheName = verifiedPrefix + version
  if (version === release || (await caches.match(index, { cacheName }))) {
    return (await caches.match(url, { cacheName })) ?? new Response(null, { status: 404 })
  }
  // An already open pre-verification tab can still read its exact legacy URLs.
  return (
    (await caches.match(url, { cacheName: prefix + version })) ??
    legacyAsset(request)
  )
}

self.addEventListener('fetch', (event) => {
  const { request } = event
  if (request.method !== 'GET') return
  const url = new URL(request.url)
  if (url.origin !== scopeURL.origin) return
  const page = url.origin + url.pathname
  if (request.mode === 'navigate' && (page === scope || page === index)) {
    event.respondWith(currentPage())
  } else if (url.pathname.startsWith(assetsPath)) {
    if (/^[0-9a-f]{20}\/lazy\//.test(url.pathname.slice(assetsPath.length))) return
    // Optional font sheets and binaries use the HTTP cache and system fallback.
    if (/^[0-9a-f]{20}\/fonts\/[^/]+\.(?:css|woff2?|ttf)$/.test(url.pathname.slice(assetsPath.length))) return
    const version = /^([0-9a-f]{20})\/.+/.exec(url.pathname.slice(assetsPath.length))?.[1]
    if (version) {
      url.search = ''
      event.respondWith(installedAsset(url.href, version, request))
    } else event.respondWith(legacyAsset(request))
  }
})
