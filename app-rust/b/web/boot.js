// Browser stream / IndexedDB adapter. The WASM reader validates a staged
// generation before it becomes visible to subsequent page loads.
// The database is separate from settings and from the beta history store.
// Serialize local switches, compare revisions in the same read/write transaction.
let historyQueue = Promise.resolve()
window.nkHistory = (id, mode, body) => {
  const job = historyQueue.then(() => new Promise((resolve, reject) => {
    const req = indexedDB.open('nodekeep-rust-b/connection-history-v1', 1)
    req.onupgradeneeded = () => req.result.createObjectStore('byBackend')
    req.onerror = () => reject(req.error)
    req.onsuccess = () => {
      const db = req.result
      const tx = db.transaction('byBackend', 'readwrite')
      const store = tx.objectStore('byBackend')
      let result = ''
      tx.oncomplete = () => { db.close(); resolve(result) }
      tx.onabort = () => { db.close(); reject(tx.error || Error('History changed in another tab')) }
      const empty = (started, revision = 0) => ({started, revision, groups:[{}, {}, {}, {}, {}]})
      if (mode === 'expire') {
        const [before, now, ids] = JSON.parse(body)
        const cursor = store.openCursor()
        cursor.onsuccess = () => {
          const c = cursor.result
          if (!c) return
          if (c.key !== id && c.value.started <= before) {
            if (ids.includes(c.key)) c.update(empty(now, c.value.revision + 1))
            else c.delete()
          }
          c.continue()
        }
        return
      }
      const get = store.get(id)
      get.onsuccess = () => {
        if (mode === 'open') {
          const value = get.result ?? empty(Date.now())
          if (!get.result) store.add(value, id)
          result = JSON.stringify(value)
        } else {
          const value = JSON.parse(body)
          if (get.result?.revision !== value.revision) return tx.abort()
          value.revision++
          store.put(value, id)
        }
      }
    }
  }))
  historyQueue = job.catch(() => {})
  return job
}

// Active-time deadlines. A response received while hidden is delivered on resume.
const checking = new Map()
window.nkCancel = key => checking.get(key)?.cancel()
window.nkCheck = (key, url, image) => new Promise((resolve,reject) => {
  const controller = new AbortController()
  const img = image ? new Image() : null
  let remaining = 5000, started, timer, done = false, sent = false, pending
  const finish = (ok,value) => {
    if (done) return
    done = true
    checking.delete(key)
    clearTimeout(timer)
    document.removeEventListener('visibilitychange', visibility)
    if (img) { img.onload = img.onerror = null; img.removeAttribute('src') }
    controller.abort()
    if (ok) resolve(value)
    else reject(Error('Check failed'))
  }
  const receive = (ok,value) => {
    if (document.hidden) pending = [ok,value]
    else finish(ok,value)
  }
  const visibility = () => {
    if (document.hidden) {
      if (timer !== undefined) remaining -= performance.now() - started
      clearTimeout(timer)
      timer = undefined
      return
    }
    if (pending) return finish(...pending)
    started = performance.now()
    timer = setTimeout(() => finish(false), Math.max(0,remaining))
    if (sent) return
    sent = true
    if (img) {
      img.referrerPolicy = 'no-referrer'
      img.onload = () => receive(true,5000-remaining+(document.hidden ? 0 : performance.now()-started))
      img.onerror = () => receive(false)
      img.src = url
    } else {
      fetch(url,{cache:'no-store',credentials:'omit',redirect:'error',referrerPolicy:'no-referrer',signal:controller.signal})
        .then(r => { if (!r.ok) throw Error(); return r.text() })
        .then(t => receive(true,t),()=>receive(false))
    }
  }
  checking.set(key,{cancel:()=>finish(false)})
  document.addEventListener('visibilitychange',visibility)
  visibility()
})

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
addEventListener('pagehide',()=>{unlockAssets?.(); window.nkAbortAssets()})
window.nkAbortAssets = () => {
  for(const task of assetsPending.values()) task.controller.abort()
  assetsPending.clear()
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
    const digest=await crypto.subtle.digest('SHA-256',bytes)
    if(length!==bytes.byteLength||Array.from(new Uint8Array(digest),v=>v.toString(16).padStart(2,'0')).join('')!==hash) throw Error('Invalid asset')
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
// Share progress only within the current notice. Late chunks cannot write
// into a replacement notice after navigation, a URL change or a failure.
const geoProgress = new WeakMap()
function downloadProgress() {
  const label=document.querySelector('#ui-messages .info[data-key="geo"] span')
  if (!label) return ()=>{}
  if (!geoProgress.has(label)) geoProgress.set(label,{title:label.textContent,files:[],percent:-1})
  const state=geoProgress.get(label)
  const file={size:0,total:0}
  state.files.push(file)
  return (size,total)=>{
    if (!label.isConnected) return
    file.size=size
    file.total=total
    const known=state.files.every(f=>f.total>0 && f.size<=f.total)
    const sum=k=>state.files.reduce((n,f)=>n+f[k],0)
    const percent=known?Math.floor(100*sum('size')/sum('total')):-1
    if (percent===state.percent) return
    state.percent=percent
    label.textContent=state.title+(percent<0?'':' '+percent+'%')
  }
}
const releases=new Map()
async function download(url) {
  const report=downloadProgress()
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
    const total=r.headers.get("Content-Encoding") ? 0 : Number(r.headers.get("Content-Length"))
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
      report(size,total)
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

// Keep inherited pictures read-only. New uploads use their own immutable key
// so a failed settings save never replaces the user's previous picture.
const pictures = 'nodekeep-rust-b/base64'
async function picture(dbName, key, value) {
  const db = await new Promise((resolve,reject)=>{
    const r=indexedDB.open(dbName)
    r.onupgradeneeded=()=>dbName===pictures ? r.result.createObjectStore(dbName) : r.transaction.abort()
    r.onsuccess=()=>resolve(r.result)
    r.onerror=()=>reject(r.error)
  })
  try {
    return await transaction(db,dbName,store=>value===undefined ? store.get(key) :
      value===null ? store.delete(key) : store.put(value,key),value===undefined?'readonly':'readwrite')
  } finally { db.close() }
}
window.nkDropPicture = key => { if(key.startsWith('local-image-rust-')) return picture(pictures,key,null).catch(()=>{}) }
window.nkStorePicture = async (key,url) => {
  const img = new Image()
  img.src=url
  await img.decode()
  const canvas=document.createElement('canvas')
  canvas.width=canvas.height=48
  const ctx=canvas.getContext('2d')
  ctx.drawImage(img,0,0,48,48)
  const {data}=ctx.getImageData(0,0,48,48)
  let total=0,count=0
  for(let i=0;i<data.length;i+=4) {
    total+=(.299*data[i]+.587*data[i+1]+.114*data[i+2])*data[i+3]
    count+=data[i+3]
  }
  await picture(pictures,key,url)
  return total < count*140 ? 'dark' : 'light'
}
let currentPicture
async function displayPicture(key) {
  if(key===currentPicture)return
  currentPicture=key
  const root=document.documentElement
  root.removeAttribute('data-wall')
  root.style.removeProperty('background-image')
  if(!key)return
  try {
    let src
    if(key.startsWith('local-image-')) {
      if(key.startsWith('local-image-rust-'))src=await picture(pictures,key)
      else {
        const own=localStorage.getItem('nodekeep-beta/config/custom-background-image')!==null
        src=(await picture(own?'nodekeep-beta/base64':'base64','background-image'))?.value
      }
      if(!/^data:image\/[a-z0-9.+-]+;base64,/i.test(src))return
    } else {
      const u=new URL(key,location.href)
      if(!/^https?:$/.test(u.protocol)||u.username||u.password)return
      const d=new Date()
      u.searchParams.append('v',[d.getFullYear(),String(d.getMonth()+1).padStart(2,'0'),String(d.getDate()).padStart(2,'0')].join('-'))
      src=u.href
    }
    const img=new Image()
    img.referrerPolicy='no-referrer'
    img.src=src
    await img.decode()
    if(key!==currentPicture)return
    root.style.backgroundImage='url('+JSON.stringify(src)+')'
    root.setAttribute('data-wall','')
  } catch { if(currentPicture===key)currentPicture=null }
}
const colors='base-100 base-200 base-300 base-content primary primary-content secondary secondary-content accent accent-content neutral neutral-content info info-content success success-content warning warning-content error error-content'.split(' ')
const dimensions='radius-box radius-field radius-selector size-field size-selector border'.split(' ')
const themeVar=k=>k==='--border'?'--line-width':k
window.nkHex=value=>{
  if(/^#[a-f\d]{6}$/i.test(value))return value
  if(!/^oklch\([0-9.% +e-]+\)$/i.test(value)||!CSS.supports('color',value))return ''
  const ctx=document.createElement('canvas').getContext('2d')
  ctx.fillStyle=value
  ctx.fillRect(0,0,1,1)
  return '#'+Array.from(ctx.getImageData(0,0,1,1).data.slice(0,3),c=>c.toString(16).padStart(2,'0')).join('')
}
window.nkPaint=(name,custom,font,emoji,background,opacity,blur)=>{
  const root=document.documentElement
  const values=JSON.parse(custom||'null')||{}
  const style=root.style
  for(const k of [...colors.map(k=>'--color-'+k),...dimensions.map(k=>'--'+k),'--depth','--noise','color-scheme']) {
    const v=values[k]
    const ok=typeof v==='string' && (k.startsWith('--color-') ? nkHex(v) :
      k==='color-scheme'? /^(dark|light)$/.test(v) : k==='--depth'||k==='--noise'? /^[01]$/.test(v) :
      /^([0-9]*\.)?[0-9]+(rem|em|px|%)$|^0$/.test(v))
    if(name==='custom'&&ok)style.setProperty(themeVar(k),v)
    else style.removeProperty(themeVar(k))
  }
  root.dataset.theme=name
  const fonts=new Map([['MiSans','MiSans-VF'],['SarasaUi','SarasaUiSC-Regular'],['PingFang','"PingFang SC"'],['FiraSans','"Fira Sans"'],['SystemUI','system-ui']])
  style.fontFamily=(fonts.get(font)||'MiSans-VF')+','+(emoji==='twemoji'?'Twemoji':'"Noto Color Emoji"')+',system-ui'
  style.setProperty('--wall-opacity',opacity+'%')
  style.setProperty('--wall-blur',blur+'px')
  document.querySelector('meta[name=theme-color]').content=getComputedStyle(root).getPropertyValue('--background').trim()
  displayPicture(background)
}
window.nkThemePreset=name=>{
  const sample=document.createElement('div')
  sample.dataset.swatch=name
  document.body.append(sample)
  const cs=getComputedStyle(sample),values={}
  for(const k of [...colors.map(k=>'--color-'+k),...dimensions.map(k=>'--'+k),'--depth','--noise','color-scheme']){
    let v=cs.getPropertyValue(themeVar(k)).trim()
    if(k.startsWith('--color-')&&!/^#[a-f\d]{6}$/i.test(v)){
      sample.style.color=v
      const ctx=document.createElement('canvas').getContext('2d')
      ctx.fillStyle=cs.color
      ctx.fillRect(0,0,1,1)
      v='#'+Array.from(ctx.getImageData(0,0,1,1).data.slice(0,3),x=>x.toString(16).padStart(2,'0')).join('')
    }
    values[k]=v||'.25rem'
  }
  sample.remove()
  return JSON.stringify(values)
}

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
