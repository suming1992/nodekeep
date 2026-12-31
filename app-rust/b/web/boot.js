let assetDigest
// Optional files never enter the installer. Even uncontrolled first visits verify bytes.
const optionalFiles = '@OPTIONAL@'
const optionalRoot = new URL('./lazy/',import.meta.url)
const optionalPrefix = 'nodekeep-lazy:'+encodeURIComponent(new URL('../../../',optionalRoot).href)+':'
const optionalName = optionalPrefix + document.documentElement.dataset.release
const assetsPending = new Map()
let unlockAssets
function pinAssets() {
  if (!navigator.locks) return
  navigator.locks.request(optionalName,{mode:'shared'},()=>new Promise(resolve=>{unlockAssets=resolve})).catch(()=>{})
}
pinAssets()
addEventListener('pageshow',e=>{if(e.persisted)pinAssets()})
addEventListener('pagehide',()=>{unlockAssets?.(); window.nkAbortAssets(true)})
const globeProgram = file => file==='globe.js'||file==='earth.wasm'
window.nkAbortAssets = (all=false) => {
  for(const [file,task] of assetsPending){
    if(!all&&globeProgram(file))continue
    task.controller.abort()
    assetsPending.delete(file)
  }
}
window.nkAsset = file => {
  if(!Object.hasOwn(optionalFiles,file)) return Promise.reject(Error('Unknown asset'))
  if(assetsPending.has(file)) return assetsPending.get(file).promise
  const controller=new AbortController(),signal=controller.signal
  const task={controller}
  const url=new URL(file,optionalRoot).href
  const [length,hash]=optionalFiles[file]
  async function verified(response) {
    if(!response?.ok) throw Error('Missing asset')
    const bytes=await response.arrayBuffer()
    if(length!==bytes.byteLength)throw Error("Invalid asset length")
    const digest=crypto.subtle?await crypto.subtle.digest('SHA-256',bytes):assetDigest(new Uint8Array(bytes))
    if(Array.from(new Uint8Array(digest),v=>v.toString(16).padStart(2,'0')).join('')!==hash) throw Error('Invalid asset')
    signal.throwIfAborted()
    return bytes
  }
  task.promise=(async()=>{
    let cache
    try {
      cache=await caches.open(optionalName)
      const hit=await cache.match(url)
      if(hit) {
        try{return await verified(hit)}
        catch{signal.throwIfAborted();await cache.delete(url)}
      }
    } catch {signal.throwIfAborted()}
    const response=await fetch(url,{signal,credentials:'omit',redirect:'error',cache:'no-store'})
    const bytes=await verified(response)
    if(cache) await cache.put(url,new Response(bytes)).catch(()=>{})
    signal.throwIfAborted()
    return bytes
  })().finally(()=>{if(assetsPending.get(file)===task)assetsPending.delete(file)})
  assetsPending.set(file,task)
  return task.promise
}

// Remove login material before loading any dashboard modules. Never persist it.
const query = new URLSearchParams(location.search)
const fragment = new URLSearchParams(location.hash.split('?')[1])
for (const [k,v] of fragment) query.set(k,v)
const login = query.get('type') === 'singbox'
if (login || query.has('secret')) {
  history.replaceState(history.state, '', location.pathname + '#/setup')
}
const app = document.getElementById('app')
const recovery = document.getElementById('recovery')
// Installed settings refresh. Never unregister a working offline copy.
window.nkInstalled = matchMedia('(display-mode: standalone)').matches || !!navigator.standalone
let refreshing = false
async function refreshInstalled() {
  if (refreshing) return
  refreshing = true
  const button = document.getElementById('st-refresh')
  if (button) {
    button.disabled = true
    button.innerHTML = '<i class="ui-spin"></i>'
  }
  let timer
  try {
    if (navigator.onLine && navigator.serviceWorker) {
      const scope = new URL('./', location.href)
      const check = async () => {
        const registration = await navigator.serviceWorker.getRegistration(scope.href)
        if (registration?.scope !== scope.href) return
        const ours = ['sw.js', 'nodekeep-beta-sw.js'].map(path => new URL(path, scope).href)
        if (!registration.active || [registration.active, registration.installing, registration.waiting]
          .some(worker => worker && !ours.includes(worker.scriptURL))) return
        await registration.update()
        // The update promise can resolve before the worker finishes installation.
        const next = registration.installing ?? registration.waiting ?? registration.active
        if (next && !['activated', 'redundant'].includes(next.state)) {
          await new Promise(resolve => {
            const changed = () => {
              if (!['activated', 'redundant'].includes(next.state)) return
              next.removeEventListener('statechange', changed)
              resolve()
            }
            next.addEventListener('statechange', changed)
            changed()
          })
        }
      }
      await Promise.race([check(), new Promise(resolve => { timer = setTimeout(resolve, 5000) })])
    }
  } catch {
    // A failed update must still allow the current installation to reload.
  } finally {
    clearTimeout(timer)
    location.reload()
  }
}
window.addEventListener('pageshow', () => { refreshing = false })
document.addEventListener('click', event => {
  if (event.target.closest?.('#st-refresh')) void refreshInstalled()
})

const reload = document.getElementById('reload')
reload.href = location.href
reload.addEventListener('click', (event) => {
  event.preventDefault()
  location.reload()
})

function fail(phase) {
  app.hidden = true
  recovery.hidden = false
  recovery.dataset.failure = phase
  const chinese = document.documentElement.lang.startsWith('zh')
  document.getElementById('recovery-message').textContent =
    phase === 'load'
      ? chinese
        ? 'NodeKeep 加载失败。请重新加载。'
        : 'NodeKeep could not load. Reload.'
      : chinese
        ? 'NodeKeep 运行异常。内存中的日志不保证恢复。请重新加载。'
        : 'NodeKeep stopped working. In-memory logs may be lost. Reload.'
}

// Other page scripts and browser diagnostics share these global events.
// Only attribute failures to this release's modules. Rust panics also have
// their own hook, and module/WASM loading is guarded below.
const sources = [
  import.meta.url,
  new URL('./dashboard.js', import.meta.url).href,
  new URL('./dashboard_bg.wasm', import.meta.url).href,
]
function reportFailure(filename, error) {
  if (
    sources.includes(filename) ||
    (typeof error?.stack === 'string' &&
      error.stack
        .split('\n')
        .some((line) =>
          sources.some(
            (url) =>
              line.includes(' ' + url + ':') ||
              line.includes('(' + url + ':') ||
              line.includes('@' + url + ':'),
          ),
        ))
  ) {
    fail(app.hasAttribute('data-running') ? 'runtime' : 'load')
  }
}
window.addEventListener('error', (event) => reportFailure(event.filename, event.error))
window.addEventListener('unhandledrejection', (event) => reportFailure(null, event.reason))

const skyFiles=['earth-surface.webp','earth-day.webp','earth-night.webp','background.jpg']
// One shared WASM instance per document. Each mount owns its renderer state.
let globeModule,earthModule
async function importGlobe(js){
  const url=URL.createObjectURL(new Blob([js],{type:'text/javascript'}))
  try{return await import(url)}finally{URL.revokeObjectURL(url)}
}
function loadGlobe(){
  globeModule??=nkAsset('globe.js').then(importGlobe).catch(e=>{globeModule=null;throw e})
  earthModule??=nkAsset('earth.wasm').then(bytes=>WebAssembly.compile(bytes)).catch(e=>{earthModule=null;throw e})
  return Promise.all([globeModule,earthModule])
}
window.nkEarth={loadGlobe,assetsPending,skyFiles}

try {
  const { default: init, connect_setup, asset_digest } = await import('./dashboard.js')
  assetDigest=asset_digest
  if (login) app.dataset.login = ''
  await init()
  if (login) {
    connect_setup(query)
    query.delete('secret')
    fragment.delete('secret')
  }
  app.hidden = false
  recovery.hidden = true
  const root = document.documentElement
  if (window.isSecureContext && 'serviceWorker' in navigator) {
    try {
      const scope = new URL('./', location.href).href
      const previous = await navigator.serviceWorker.getRegistration(scope)
      const worker = previous?.scope === scope && (previous.active ?? previous.waiting ?? previous.installing)
      const script = worker?.scriptURL === new URL('sw.js', scope).href ? './sw.js' : './nodekeep-beta-sw.js'
      const registration = await navigator.serviceWorker.register(script, {
        scope: './',
        updateViaCache: 'none',
      })
      navigator.serviceWorker.controller?.postMessage({type:'NODEKEEP_STARTED', release:root.dataset.release})
      if (registration.active) void registration.update().catch(() => {})
      root.dataset.offline = 'registered'
    } catch {
      root.dataset.offline = 'registration-failed'
    }
  } else {
    root.dataset.offline = 'unavailable'
  }
} catch {
  fail('load')
}
