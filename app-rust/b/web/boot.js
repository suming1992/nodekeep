// Browser stream / IndexedDB adapter. The WASM reader validates a staged
// generation before it becomes visible to subsequent page loads.
let opening
const chunkSize = 256 * 1024
function database() {
  return opening ??= new Promise((resolve, reject) => {
    const r = indexedDB.open('nodekeep-rust-b/geoip', 1)
    r.onupgradeneeded = () => {
      r.result.createObjectStore('files')
      r.result.createObjectStore('chunks')
    }
    r.onerror = () => reject(r.error)
    r.onsuccess = () => {
      r.result.onversionchange = () => { r.result.close(); opening = null }
      sweep(r.result).then(()=>resolve(r.result),()=>resolve(r.result))
    }
  }).catch(e => { opening = null; throw e })
}
function transaction(db, name, action, mode = 'readonly') {
  return new Promise((resolve, reject) => {
    const tx = db.transaction(name, mode)
    const request = action(tx.objectStore(name))
    tx.oncomplete = () => resolve(request?.result)
    tx.onabort = () => reject(tx.error)
  })
}
const discard = (db, id) => transaction(db, 'chunks', store =>
  store.delete(IDBKeyRange.bound([id,0],[id,Number.MAX_SAFE_INTEGER])), 'readwrite')
// Collect only abandoned generations. A second tab may still be staging a
// database, so use the writer's lock or, without Web Locks, a long grace period.
const downloads = new Map()
const keyRange = id => IDBKeyRange.bound([id,0],[id,Number.MAX_SAFE_INTEGER])
async function sweep(db) {
  const ids=new Set((await transaction(db,'chunks',s=>s.getAllKeys())).map(k=>k[0]))
  for(const id of ids) {
    const clean=async()=>{
      const files=await transaction(db,'files',s=>s.getAll())
      if(!files.some(f=>f.id===id||f.prior===id)) await discard(db,id)
    }
    if(navigator.locks) await navigator.locks.request('geo:'+id,{ifAvailable:true},lock=>lock&&clean())
    else if(Date.now()-Number(id.split('-')[0])>86400000) await clean()
  }
}
window.nkGeoSource = async (url, refresh) => {
  if(!refresh){
    const db=await database()
    const file=await transaction(db,'files',store=>store.get(url))
    if(!file)return null
    const count=await transaction(db,'chunks',store=>store.count(keyRange(file.id)))
    return count===Math.ceil(file.size/chunkSize)?file:null
  }
  if(!downloads.has(url)){
    const task=download(url).catch(e=>{downloads.delete(url);throw e})
    downloads.set(url,task)
  }
  return downloads.get(url)
}
const releases=new Map()
async function download(url) {
  const db = await database()
  const previous = await transaction(db,'files',store => store.get(url))
  const id = Date.now()+'-'+Array.from(crypto.getRandomValues(new Uint32Array(4))).join('-')
  const abort = new AbortController()
  const timer = setTimeout(() => abort.abort(), 120000)
  try {
    if(navigator.locks) await new Promise((ok,no)=>{
      navigator.locks.request('geo:'+id,()=>new Promise(done=>{releases.set(id,done);ok()})).catch(no)
    })
    const r = await fetch(url,{credentials:'omit',referrerPolicy:'no-referrer',signal:abort.signal})
    if (!r.ok || !r.body) throw Error()
    const stream = r.body.getReader()
    let size = 0, index = 0, used = 0, bytes = new Uint8Array(chunkSize), batch = []
    const flush = async () => {
      await transaction(db,'chunks',store => {
        for (const block of batch) store.put(block,[id,index++])
      },'readwrite')
      batch = []
    }
    for (;;) {
      const {value,done} = await stream.read()
      if (done) break
      size += value.length
      if (size > 512*1024*1024) throw Error()
      for (let pos=0;pos<value.length;) {
        const count=Math.min(chunkSize-used,value.length-pos)
        bytes.set(value.subarray(pos,pos+count),used)
        used+=count
        pos+=count
        if (used===chunkSize) {
          batch.push(bytes)
          bytes=new Uint8Array(chunkSize)
          used=0
          if (batch.length===8) await flush()
        }
      }
    }
    if (used) batch.push(bytes.slice(0,used))
    if (batch.length) await flush()
    return {id,size,updated:Date.now(),prior:previous?.id}
  } catch (e) {
    abort.abort()
    releases.get(id)?.(); releases.delete(id)
    await discard(db,id)
    throw e
  } finally { clearTimeout(timer) }
}
window.nkGeoCommit = async (url,file,valid) => {
  try { return await publish(url,file,valid) }
  finally {
    releases.get(file.id)?.()
    releases.delete(file.id)
    if(await downloads.get(url)?.catch(()=>null)===file)downloads.delete(url)
  }
}
async function publish(url,file,valid) {
  const db=await database()
  if (!valid) return discard(db,file.id)
  let old
  await transaction(db,'files',store => {
    const req=store.get(url)
    req.onsuccess=()=>{
      old=req.result
      if (old?.id===file.prior) store.put(file,url)
    }
  },'readwrite')
  if (old?.id===file.id) return
  if (old?.id!==file.prior) {
    await discard(db,file.id)
    return old
  }
  if (old?.prior) await discard(db,old.prior)
}
window.nkGeoRead = async (id,n) => transaction(await database(),'chunks',store=>store.get([id,n]))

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
        ? 'NodeKeep 加载失败。请重新加载或返回 Vue 版。'
        : 'NodeKeep could not load. Reload or return to the Vue version.'
      : chinese
        ? 'NodeKeep 运行异常。内存中的日志不保证恢复。请重新加载或返回 Vue 版。'
        : 'NodeKeep stopped working. In-memory logs may be lost. Reload or return to the Vue version.'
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

try {
  const { default: init, connect_setup } = await import('./dashboard.js')
  if (login) app.dataset.login = ''
  await init()
  if (login) {
    const local = !query.has('hostname')
    connect_setup(JSON.stringify({
      protocol: local ? location.protocol.slice(0,-1) : query.get('protocol') || 'http',
      host: local ? location.hostname : query.get('hostname'),
      port: local ? location.port || (location.protocol === 'https:' ? '443' : '80') : query.get('port') ?? '9090',
      path: query.get('secondaryPath') || '', password: query.get('secret') || '',
      label: query.get('label') || '', local,
    }))
    query.delete('secret')
    fragment.delete('secret')
  }
  app.hidden = false
  recovery.hidden = true
  const root = document.documentElement
  if (window.isSecureContext && 'serviceWorker' in navigator) {
    try {
      const registration = await navigator.serviceWorker.register('./sw.js', {
        scope: './',
        updateViaCache: 'none',
      })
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
