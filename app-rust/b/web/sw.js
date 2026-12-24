const release = '@RELEASE@'
const scope = self.registration.scope
const prefix = `nodekeep-rust-b:${encodeURIComponent(scope)}:`
const name = prefix + release
const index = new URL('./index.html', scope).href
const assetURLs = new Set(@ASSETS@.map(path => new URL(path, scope).href))

self.addEventListener('install', event => {
  event.waitUntil((async () => {
    const response = await fetch(index, { cache: 'reload' })
    if (!response.ok || !(await response.clone().text()).includes(`data-release="${release}"`)) {
      throw new Error('NodeKeep release is incomplete')
    }
    const cache = await caches.open(name)
    try {
      await cache.addAll([...assetURLs].map(url => new Request(url, { cache: 'reload' })))
      await cache.put(index, response)
    } catch (error) {
      await caches.delete(name)
      throw error
    }
    await self.skipWaiting()
  })())
})

self.addEventListener('activate', event => {
  event.waitUntil((async () => {
    const outdated = (await caches.keys()).filter(key => key.startsWith(prefix) && key !== name)
    await Promise.all(outdated.map(key => caches.delete(key)))
    await self.clients.claim()
  })())
})

self.addEventListener('fetch', event => {
  const { request } = event
  if (request.method !== 'GET') return
  const url = new URL(request.url)
  const page = url.origin + url.pathname
  if (request.mode === 'navigate' && (page === scope || page === index)) {
    event.respondWith((async () => {
      try { return await fetch(request, { cache: 'no-store' }) }
      catch { return (await caches.open(name)).match(index) }
    })())
  } else if (assetURLs.has(request.url)) {
    event.respondWith((async () => (await (await caches.open(name)).match(request)) ?? fetch(request))())
  }
})
