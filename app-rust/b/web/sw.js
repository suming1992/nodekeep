const release = '@RELEASE@'
const scope = self.registration.scope
const scopeURL = new URL(scope)
const prefix = `nodekeep-rust-b:${encodeURIComponent(scope)}:`
const verifiedPrefix = `${prefix}verified:`
const name = verifiedPrefix + release
const index = new URL('./index.html', scope).href
const assetsPath = new URL('./assets/', scope).pathname
const checksums = @CHECKSUMS@
const essentialTypes = {
  html: ['text/html'],
  wasm: ['application/wasm'],
  js: ['text/javascript', 'application/javascript', 'application/x-javascript'],
  css: ['text/css'],
}

async function checkFile(path, expected) {
  const url = new URL(path, scope).href
  const response = await fetch(url, { cache: 'no-store', redirect: 'error' })
  const types = essentialTypes[path.split('.').pop()]
  const mime = response.headers.get('content-type')?.split(';')[0].trim().toLowerCase()
  if (response.status !== 200 || (types && !types.includes(mime))) {
    throw new Error(`NodeKeep release could not load ${path}`)
  }
  const digest = await crypto.subtle.digest('SHA-256', await response.clone().arrayBuffer())
  const hash = Array.from(new Uint8Array(digest), byte => byte.toString(16).padStart(2, '0')).join('')
  if (hash !== expected) throw new Error(`NodeKeep release did not verify ${path}`)
  return [url, response]
}

self.addEventListener('install', event => {
  event.waitUntil((async () => {
    // Validate every response before touching Cache Storage. The verified
    // index is written last and makes the release available as a unit.
    const files = new Map(await Promise.all(Object.entries(checksums).map(([path, hash]) => checkFile(path, hash))))
    if (!(await caches.match(index, { cacheName: name }))) {
      const cache = await caches.open(name)
      try {
        for (const [url, response] of files) {
          if (url !== index) await cache.put(url, response)
        }
        await cache.put(index, files.get(index))
      } catch (error) {
        await caches.delete(name)
        throw error
      }
    }
    await self.skipWaiting()
  })())
})

self.addEventListener('activate', event => {
  // Claimed tabs may still request the immutable assets of earlier releases.
  event.waitUntil(self.clients.claim())
})

async function installedPage() {
  return await caches.match(index, { cacheName: name }) ?? new Response(
    'The installed NodeKeep files are unavailable. / 已安装的 NodeKeep 文件不可用。',
    { status: 503, headers: { 'content-type': 'text/plain; charset=utf-8' } },
  )
}

async function installedAsset(url, version) {
  const cacheName = verifiedPrefix + version
  if (version === release || await caches.match(index, { cacheName })) {
    return await caches.match(url, { cacheName }) ?? new Response(null, { status: 404 })
  }
  // An already open pre-verification tab can still read its exact legacy URLs.
  return await caches.match(url, { cacheName: prefix + version }) ?? new Response(null, { status: 404 })
}

self.addEventListener('fetch', event => {
  const { request } = event
  if (request.method !== 'GET') return
  const url = new URL(request.url)
  if (url.origin !== scopeURL.origin) return
  const page = url.origin + url.pathname
  if (request.mode === 'navigate' && (page === scope || page === index)) {
    event.respondWith(installedPage())
  } else if (url.pathname.startsWith(assetsPath)) {
    const version = /^([0-9a-f]{20})\/.+/.exec(url.pathname.slice(assetsPath.length))?.[1]
    if (version) {
      url.search = ''
      event.respondWith(installedAsset(url.href, version))
    }
  }
})
