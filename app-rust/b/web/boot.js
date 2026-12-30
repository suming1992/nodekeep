// Browser stream / IndexedDB adapter. The WASM reader validates a staged
// generation before it becomes visible to subsequent page loads.
// The database is separate from settings and from the beta history store.
// Merge closed connections atomically across tabs. Keep IDs across clears.
let historyDomain,assetDigest,openCity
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
      const empty = (started, revision = 0, recent = []) => ({started, revision, recent, groups:[{}, {}, {}, {}, {}]})
      if (mode === 'expire') {
        const [before, now, ids] = JSON.parse(body)
        const cursor = store.openCursor()
        cursor.onsuccess = () => {
          const c = cursor.result
          if (!c) return
          if (c.key !== id && c.value.started <= before) {
            if (ids.includes(c.key)) c.update(empty(now, c.value.revision + 1, c.value.recent))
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
          const [rows,ready,started] = JSON.parse(body)
          const value = get.result ?? empty(Date.now())
          const recent = new Set(value.recent)
          function add(group,key,d,u,n){
            if(!Object.hasOwn(group,key))Object.defineProperty(group,key,{value:[0,0,0],enumerable:true,configurable:true,writable:true})
            const v=group[key];v[0]+=d;v[1]+=u;v[2]+=n
          }
          if(mode==='clear'){
            value.groups=empty(started).groups
            value.started=started
          }else if(ready){
            const hosts=value.groups[1]
            value.groups[1]={}
            for(const [host,totals] of Object.entries(hosts))add(value.groups[1],historyDomain(host),...totals)
          }
          for(const [key,names,d,u] of rows){
            if(recent.has(key))continue
            recent.add(key)
            if(mode!=='clear')names.forEach((name,i)=>add(value.groups[i],ready&&i===1?historyDomain(name):name,d,u,1))
          }
          value.recent=Array.from(recent).slice(-4000)
          value.groups.forEach((g,i)=>{
            const factor=i===1&&!ready?3:1
            const entries=Object.entries(g)
            if(entries.length>2000*factor)value.groups[i]=Object.fromEntries(entries.sort((a,b)=>b[1][0]-a[1][0]).slice(0,1500*factor))
          })
          value.revision++
          result=JSON.stringify(value)
          store.put(value, id)
        }
      }
    }
  }))
  historyQueue = job.catch(() => {})
  return job
}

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
    if(navigator.locks) await navigator.locks.request('geo:'+id,{ifAvailable:true},lock=>lock&&navigator.locks.request('city-reader:'+id,{ifAvailable:true},reader=>reader&&clean()))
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
async function download(url,city) {
  const report=city?()=>{}:downloadProgress()
  const db = await database()
  const previous = await transaction(db,'files',store => store.get(url))
  const id = Date.now()+'-'+Array.from(crypto.getRandomValues(new Uint32Array(4))).join('-')
  const abort = city?.abort || new AbortController()
  let timer
  function deadline(){clearTimeout(timer);timer=setTimeout(()=>abort.abort('network'),city?30000:120000)}
  deadline()
  try {
    if(navigator.locks) await new Promise((ok,no)=>{
      navigator.locks.request('geo:'+id,()=>new Promise(done=>{releases.set(id,done);ok()})).catch(no)
    })
    const r = await fetch(city?url.slice(6):url,{credentials:'omit',referrerPolicy:'no-referrer',signal:abort.signal})
    if (!r.ok || !r.body) throw Error()
    const total=r.headers.get("Content-Encoding") ? 0 : Number(r.headers.get("Content-Length"))
    let incoming=r.body,broken=false
    if(city){
      let received=0
      const source=r.body.getReader()
      incoming=new ReadableStream({
        async pull(controller){
          try{
            const {value,done}=await source.read()
            if(done){clearTimeout(timer);controller.close();return}
            if(value.byteLength){received+=value.byteLength;deadline();city.progress(received)}
            controller.enqueue(value)
          }catch(e){broken=true;controller.error(e)}
        },cancel(e){return source.cancel(e)}
      }).pipeThrough(new DecompressionStream('gzip'))
    }
    const stream = incoming.getReader()
    let size = 0, index = 0, used = 0, bytes = new Uint8Array(chunkSize), batch = []
    const flush = async () => {
      await transaction(db,'chunks',store => {
        for (const block of batch) store.put(block,[id,index++])
      },'readwrite')
      batch = []
    }
    for (;;) {
      const {value,done} = await stream.read().catch(e=>{if(city&&!broken&&!abort.signal.aborted)throw Error('decompress');throw e})
      if(city)abort.signal.throwIfAborted()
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
  if(url===cityKey){
    if(old)retireCity(db,old.id)
  }else if (old?.prior) await discard(db,old.prior)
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
  if (key.startsWith('local-image-rust-')) return picture(pictures,key,url)
  const own=localStorage.getItem('nodekeep-beta/config/custom-background-image')!==null
  return (await picture(own?'nodekeep-beta/base64':'base64','background-image'))?.value
}

// Per-card lifetime. The optional renderer, coast and images come only from
// this immutable release. The city stream is opened only by a button click.
let globeCard
const cityKey='earth:https://cdn.jsdelivr.net/npm/dbip-city-lite/dbip-city-lite.mmdb.gz'
// Shared leases outlive asynchronous lookups, even after the card has closed.
// A staged reader uses a separate lock from the exclusive download writer.
function retireCity(db,id){
  if(!navigator.locks)return
  navigator.locks.request('city-reader:'+id,{ifAvailable:true},async lock=>{
    if(!lock)return
    const current=await transaction(db,'files',s=>s.get(cityKey))
    if(current&&current.id!==id)await discard(db,id)
  }).catch(()=>{})
}
async function cityReader(file,staged=false){
  if(!navigator.locks)return openCity(file)
  let unlock
  await new Promise((ok,no)=>{
    navigator.locks.request('city-reader:'+file.id,{mode:'shared'},()=>new Promise(done=>{unlock=done;ok()})).catch(no)
  })
  try{
    if(!staged){
      const latest=await transaction(await database(),'files',s=>s.get(cityKey))
      if(latest&&latest.id!==file.id){unlock();return cityReader(latest)}
    }
    const reader=await openCity(file)
    return {
      locate:rows=>reader.locate(rows),stop:()=>reader.stop(),
      free(){try{reader.free()}finally{unlock();database().then(db=>retireCity(db,file.id)).catch(()=>{})}}
    }
  }catch(e){unlock();throw e}
}
const skyFiles=['earth-surface.webp','earth-day.webp','earth-night.webp','background.jpg']
// One import and compilation per document. Each mount owns its renderer and WASM instance.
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
function makeGlobe(root){
  const zh=document.documentElement.lang.startsWith('zh'),t=(en,cn)=>zh?cn:en
  const center=root.querySelector('#earth-center'),retry=root.querySelector('#ov-earth-retry')
  const flags=root.querySelector('#earth-flags'),card=root.parentElement
  let state={},renderer,db,disposed=false,staging,reading,again=false,losses=0
  let skyState='',skyId=0,lastRows,animationError=''
  const button=(key,label)=>'<button data-city="'+key+'">'+label+'</button>'
  const retryText=t('Retry','重试')
  const timers=new Map()
  function flag(key,text,action,label=retryText){
    clearTimeout(timers.get(key))
    flags.querySelector('[data-flag="'+key+'"]')?.remove()
    if(!text)return
    const item=document.createElement('div');item.dataset.flag=key;item.setAttribute('role','status')
    const bad=action&&label===retryText
    if(!action||bad)item.insertAdjacentHTML('afterbegin',bad?'<svg class=bad viewBox="0 0 24 24" fill=none stroke=currentColor stroke-width=1.5 stroke-linecap=round stroke-linejoin=round><path d="M12 9v3.75m-9.303 3.376c-.866 1.5.217 3.374 1.948 3.374h14.71c1.73 0 2.813-1.874 1.948-3.374L13.949 3.378c-.866-1.5-3.032-1.5-3.898 0L2.697 16.126ZM12 15.75h.007v.008H12v-.008Z"/></svg>':'<i class=ui-spin></i>')
    item.append(text)
    if(action)item.insertAdjacentHTML('beforeend',button(action,bad?retry.innerHTML:label))
    if(bad){const b=item.lastElementChild;b.title=label;b.setAttribute('aria-label',label);b.className='again'}
    flags.append(item)
  }
  function waiting(key,text){
    flag(key,'')
    timers.set(key,setTimeout(()=>flag(key,text),300))
  }
  const show=html=>{center.innerHTML=html;center.hidden=!html}
  function consent(bad){
    show('<strong>'+t('Download the local city database?','下载本地城市数据库？')+'</strong><p>'+t('All connection endpoints are looked up in this browser. DB-IP City Lite requires a 61.7 MB download and 130.2 MB of storage (260.4 MB during updates).','所有连接端点都只在此浏览器中查询。DB-IP City Lite 下载约需 61.7 MB，解压后约占 130.2 MB 本地存储空间，更新时两份约占 260.4 MB。')+'</p>'+(bad?'<p class=warn>'+t('Damaged cache. Download a fresh copy.','城市数据库缓存损坏，请下载完整副本以恢复定位。')+'</p>':'')+button('download',t('Download database','下载数据库'))+' <a href="https://db-ip.com/db/lite.php" target=_blank rel=noreferrer>'+t('About DB-IP City Lite','了解 DB-IP City Lite')+'</a>')
  }
  function updateView(){
    renderer?.update({...state,rotate:!card.querySelector('#ov-earth-spin').hasAttribute('data-off'),labels:!card.querySelector('#ov-earth-labels').hasAttribute('data-off')})
    state.points=null
  }
  // 正在查的库不能释放，会报错。查完再放
  const release=reader=>{if(reader&&reader!==reading)reader.free()}
  async function locate(){
    if(!db||!lastRows||disposed)return
    if(reading){again=true;return}
    again=false
    const [lang,origin,items,busy,empty]=lastRows
    retry.hidden=busy||!!origin
    let points=[]
    if(origin){
      const using=reading=db
      let failed=false
      try{points=JSON.parse(await using.locate(JSON.stringify([lang,origin,items])))}catch{failed=true}
      reading=null
      if(disposed||db!==using){using.free();return locate()}
      if(failed){flag('db',t('The city database could not be loaded.','无法加载城市数据库。'),'download');return}
    }
    if(again)queueMicrotask(locate)
    state.points=points;updateView()
    if(animationError)return
    let text=''
    if(busy)text=''
    else if(!origin&&empty)text=t('Automatic IP checks are off. Use the button at top left to check your IP.','自动检查 IP 已关闭，点左上角的按钮查询本机 IP')
    else if(!points.length)text=t('The local public IP could not be detected. Retry to locate connections.','无法探测本机公网 IP，请重试后再定位连接。')
    else if(!items.length)text=t('No active connections','暂无活跃连接')
    else if(points.length===1)text=t('No active connection endpoints could be located','无法定位当前活跃连接的端点')
    retry.hidden=busy||!!origin&&(!items.length||points.length>1)
    show(text)
    root.dataset.endpoints=String(points.length)
  }
  function replace(reader){
    const old=db;db=reader;release(old);flag('db','');locate()
  }
  async function cached(){
    try{
      const file=await nkGeoSource(cityKey,false)
      if(disposed||animationError)return
      if(!file){consent(false);return}
      show('<i class=ui-spin></i>'+t('Loading the cached city database…','正在加载缓存的城市数据库…'))
      const reader=await cityReader(file)
      if(disposed){reader.free();return}
      replace(reader)
      // 上次更新时别的标签页还在用旧的那份，现在没人用了就删
      if(file.prior)database().then(db=>retireCity(db,file.prior)).catch(()=>{})
      if(Date.now()-file.updated>=2592000000)flag('db',t('City database update (61.7 MB)','城市库有更新（61.7 MB）'),'download',t('Update','更新'))
    }catch{if(!disposed)consent(true)}
  }
  function retryLabel(failed){
    const label=failed?retryText:t('Check local IP','查询本机 IP')
    retry.title=label
    retry.setAttribute('aria-label',label)
    if(failed)retry.dataset.failed='1'
    else delete retry.dataset.failed
  }
  async function loadCity(){
    if(staging||disposed)return
    const controller=staging=new AbortController()
    retryLabel(false);if(lastRows?.[1])retry.hidden=true
    let staged,reader,kind='network'
    function progress(n){
      const size=(n?(n/1e6).toFixed(1)+' MB':'0 B')+' / 61.7 MB'
      if(db){
        let amount=flags.querySelector('[data-flag=db] [data-size]')
        if(!amount){
          flag('db',t('Updating city database ','正在更新城市库 '))
          amount=document.createElement('span')
          amount.dataset.size=''
          flags.querySelector('[data-flag=db]').append(amount)
        }
        amount.textContent=size
      }
      else{
        if(!center.querySelector('progress'))show('<strong>'+t('Downloading city database','正在下载城市数据库')+'</strong> <small></small><progress max=61700000></progress>'+button('cancel',t('Cancel','取消')))
        center.querySelector('small').textContent=size;center.querySelector('progress').value=n
      }
    }
    try{
      progress(0)
      if(typeof DecompressionStream==='undefined')throw Error('unsupported')
      const quota=await navigator.storage?.estimate?.()
      // One more copy and staging overhead. An existing copy is already in usage.
      if(quota&&quota.quota-quota.usage<146200000)throw Error('space')
      controller.signal.throwIfAborted()
      staged=await download(cityKey,{abort:controller,progress})
      controller.signal.throwIfAborted()
      kind='invalid';reader=await cityReader(staged,true)
      controller.signal.throwIfAborted()
      kind='storage';const other=await nkGeoCommit(cityKey,staged,true);staged=null
      if(other){reader.free();reader=null;reader=await cityReader(other)}
      if(disposed){reader.free();return}
      replace(reader);reader=null
    }catch(err){
      if(staged)await nkGeoCommit(cityKey,staged,false).catch(()=>{})
      reader?.free()
      if(disposed)return
      if(controller.signal.reason==='cancel'){consent(false);return}
      const errors={
        space:t('There is not enough browser storage for the city database.','浏览器可用存储空间不足，无法保存城市数据库。'),
        network:t('The city database could not be downloaded.','城市数据库下载失败。'),
        invalid:t('The downloaded city database is invalid.','下载的城市数据库无效。'),
        decompress:t('The city database could not be decompressed.','城市数据库解压失败。'),
        storage:t('The city database could not be saved in browser storage.','无法将城市数据库保存到浏览器存储。'),
        unsupported:t('This browser cannot decompress the city database.','当前浏览器无法解压城市数据库。'),
        unknown:t('The city database could not be loaded.','无法加载城市数据库。')
      }
      if(db)flag('db',t("Couldn't update city database","城市库更新失败"),'download')
      else retry.hidden=false,retryLabel(true),show('<span class=error>'+(errors[err?.message]||errors[err?.name==='QuotaExceededError'?'storage':kind])+'</span> '+button('download',retryText))
    }finally{staging=null}
  }
  async function sky(){
    if(!renderer||skyState==='ready')return
    if(!state.space){
      if(skyState==='loading'){skyId++;for(const file of skyFiles)assetsPending.get(file)?.controller.abort()}
      skyState='';flag('sky','');return
    }
    if(state.flat){flag('sky','');return}
    if(skyState==='error'){flag('sky',t("Couldn't load space textures","星空贴图加载失败"),'sky');return}
    waiting('sky',t('Loading space textures…','正在加载星空贴图…'))
    if(skyState==='loading')return
    skyState='loading'
    const id=++skyId
    try{
      const images=await Promise.all(skyFiles.map(nkAsset))
      if(disposed||skyId!==id)return
      await renderer.sky(images)
      if(id!==skyId)return
      skyState='ready';flag('sky','')
    }catch{if(!disposed&&id===skyId){skyState='error';if(!state.flat)flag('sky',t("Couldn't load space textures","星空贴图加载失败"),'sky')}}
  }
  async function mask(){
    waiting('mask',t('Loading map outline…','正在加载地图轮廓…'))
    try{const data=await nkAsset('land.webp');if(!disposed){await renderer.mask(data);flag('mask','')}}
    catch{if(!disposed)flag('mask',t("Couldn't load map outline","地图轮廓加载失败"),'mask')}
  }
  async function start(){
    if(disposed)return
    animationError=''
    if(!db)show('<i class=ui-spin></i>'+t('Checking the local city database…','正在检查本地城市数据库…'))
    try{
      const [mod,wasm]=await loadGlobe()
      if(disposed)return
      renderer=await mod.mount(root,wasm,null,()=>{})
      if(disposed){renderer.close();return}
      // 显卡上下文丢了就换一块画布重来，最多三次
      const canvas=root.querySelector('.earth-gl')
      canvas.addEventListener('webglcontextlost',()=>{
        if(disposed)return
        renderer.close();renderer=null;skyId++;skyState=''
        root.querySelector('.earth-names')?.remove()
        canvas.replaceWith(canvas.cloneNode())
        if(++losses<=3)setTimeout(start,1000)
        else{animationError='lost';show('<span class=error>'+t('Could not load globe','地球程序加载失败')+'</span> '+button('program',retryText))}
      },{once:true})
      updateView();mask();sky();if(db)locate();else cached()
    }catch(e){
      animationError=e.message||'load'
      if(!disposed)show('<span class=error>'+(animationError==='WebGL'?t('3D rendering is unavailable in this browser.','当前浏览器无法使用 3D 渲染。'):t('Could not load globe','地球程序加载失败')+'</span> '+button('program',retryText)))
    }
  }
  // Limit page pinch suppression to the map, including consent and overlays.
  // Canvas gestures are handled by the renderer. Overlays keep single-finger page scrolling.
  let distance=0
  function pinch(e){
    if(e.touches.length!==2){distance=0;return}
    e.preventDefault()
    const [a,b]=e.touches
    if(a.target===root.querySelector('.earth-overlay')&&b.target===a.target)return
    const next=Math.hypot(a.clientX-b.clientX,a.clientY-b.clientY)
    if(distance&&next&&e.type==='touchmove')renderer?.zoom(Math.log(distance/next)*2600)
    distance=next
  }
  for(const type of ['touchstart','touchmove','touchend','touchcancel']){
    root.addEventListener(type,pinch,{capture:true,passive:false})
  }
  for(const type of ['gesturestart','gesturechange']){
    root.addEventListener(type,e=>e.preventDefault(),{capture:true,passive:false})
  }
  root.addEventListener('click',e=>{
    const op=e.target.closest('[data-city]')?.dataset.city
    if(op==='download'||e.target.closest('#ov-earth-retry')&&retry.dataset.failed)loadCity()
    if(op==='cancel')staging?.abort('cancel')
    if(op==='program')start()
    if(op==='mask')mask()
    if(op==='sky'){skyState='';sky()}
  })
  const boot=setTimeout(start,400)
  return {root,update(payload,flat,space){
    const styleChanged=state.flat!==flat||state.space!==space
    state.flat=flat;state.space=space
    if(payload){lastRows=JSON.parse(payload);retry.hidden=(lastRows[3]||!!lastRows[1])&&!retry.dataset.failed;locate()}
    updateView();if(styleChanged)sky()
  },close(){
    disposed=true;skyId++;reading?.stop();clearTimeout(boot);for(const timer of timers.values())clearTimeout(timer)
    staging?.abort('cancel');renderer?.close();release(db)
    for(const [file,task] of assetsPending)if(file!=='public-suffix.txt'&&!globeProgram(file))task.controller.abort()
  }}
}
window.nkEarth=(payload,flat,space)=>{
  const root=document.getElementById('ov-earth')
  if(!root)return
  if(globeCard?.root!==root){const old=globeCard;globeCard=null;old?.close();globeCard=makeGlobe(root)}
  globeCard.update(payload,flat,space)
}
new MutationObserver(()=>{if(globeCard&&!globeCard.root.isConnected){const old=globeCard;globeCard=null;old.close()}}).observe(document.body,{childList:true,subtree:true})
document.addEventListener('keydown',e=>{if(e.key==='Escape')document.querySelector('.earth-card[data-full] #ov-earth-full')?.click()})

try {
  const { default: init, connect_setup, history_domain, asset_digest, open_city } = await import('./dashboard.js')
  historyDomain=history_domain;assetDigest=asset_digest;openCity=open_city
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
