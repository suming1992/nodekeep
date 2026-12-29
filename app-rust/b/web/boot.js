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

// Retain only mounted graphs. Each sample builds one path per visible series.
const plots=new Map()
let chartSeries=[],chartLive=false
const darkCharts=()=>getComputedStyle(document.documentElement).colorScheme==='dark'
const chartUnits=(n,i,axis=false)=>{
  if(i===3)return String(n)
  const mem=i===2,b=mem?1024:1000,labels=mem?['B','KiB','MiB','GiB','TiB']:['B','kB','MB','GB','TB','PB','EB']
  let k=0
  while(n>=b&&k+1<labels.length){k++;n/=b}
  return (axis?Math.trunc(n*(mem?1:10))/(mem?1:10):n>=100?Math.round(n):Number(n.toPrecision(3))).toLocaleString('en-US')+' '+labels[k]+(mem?'':'/s')
}
// Modified from Apache ECharts 6.1.0 (Apache-2.0). See THIRD_PARTY_NOTICES.md.
function chartPath(points) {
  const path=new Path2D()
  let last=points[0]
  path.moveTo(...last)
  for(let i=1;i<points.length;i++){
    const a=points[i-1],p=points[i],b=points[i+1]||p
    const la=Math.hypot(p[0]-a[0],p[1]-a[1]),lb=Math.hypot(p[0]-b[0],p[1]-b[1])
    const bound=(x,l,h)=>Math.max(Math.min(l,h),Math.min(Math.max(l,h),x))
    const pre=p.map((v,j)=>{
      if(!la||!lb)return v
      const out=bound(v+(b[j]-a[j])*.5*lb/(lb+la),v,b[j])
      return bound(v-(out-v)*la/lb,a[j],v)
    })
    if(la*la>=.5)path.bezierCurveTo(...last,...pre,...p)
    last=p.map((v,j)=>la?v+(v-pre[j])*lb/la:v)
  }
  return path
}
function drawChart(el,animate=false){
  const state=plots.get(el)
  if(!state)return
  cancelAnimationFrame(state.frame)
  if(document.hidden||!el.isConnected||!state.visible||el.closest('[data-paused]')||!el.offsetWidth||!chartSeries.length)return
  const ctx=el.getContext('2d')
  if(!ctx)return
  const side=!!el.closest('#ov-side'),ids=el.dataset.series.split(',').map(Number)
  const w=el.clientWidth,h=el.clientHeight,d=devicePixelRatio
  if(!w||!h)return
  if(el.width!==Math.round(w*d)||el.height!==Math.round(h*d)){el.width=w*d;el.height=h*d}
  ctx.setTransform(d,0,0,d,0,0)
  ctx.font='9px '+getComputedStyle(el).fontFamily
  const dark=darkCharts(),fg=dark?'245,245,247':'29,29,31'
  const max=Math.max(ids[0]===3?(side?100:10):ids[0]===2?104857600:60000,...ids.flatMap(i=>chartSeries[i].map(p=>p[1])))
  const x=max/(side?3:2),e=10**Math.floor(Math.log10(x)),f=x/e,step=e*(f<1.5?1:f<2.5?2:f<4?3:f<7?5:10)
  const ticks=[],lines0=[0]
  for(let t=step;t<=max;t+=step)ticks.push(t)
  const bottom=side?h-8:h
  if((max-(ticks.at(-1)||0))/max*(bottom-(side?12:0))>=9)ticks.push(max)
  lines0.push(...ticks);if(lines0.at(-1)<max)lines0.push(max)
  const top=Math.max(side?12:0,bottom-(bottom-4.5)*max/ticks.at(-1))
  const label=t=>chartUnits(t,ids[0],true)
  const widest=Math.max(...ticks.map(t=>ctx.measureText(label(t)).width))
  const left=side?Math.max(42,11+widest):0,right=side?w-10:w-Math.max(30,7+widest)
  const y=n=>bottom-(bottom-top)*n/max
  const end=chartSeries[ids[0]].at(-1)[0]-1000
  if(ticks.length>1&&y(ticks.at(-2))-y(ticks.at(-1))<9)ticks.pop()
  const dx=(right-left)/58
  // 纵轴跟着一起滑：记住上一次每单位几像素，1 秒内匀速过去
  const k=(bottom-top)/max
  if(animate&&state.k){state.from=state.k;state.had=state.ticks}else state.from=k
  state.k=k;state.ticks=ticks
  const lines=ids.map(i=>{
    const points=chartSeries[i].map(([t,n])=>[right+(t-end)*dx/1000,y(n)])
    const stroke=chartPath(points),area=new Path2D(stroke)
    area.lineTo(points.at(-1)[0],bottom);area.lineTo(points[0][0],bottom);area.closePath()
    const color=i===0?(dark?'148,163,184':'81,104,139'):fg
    const fill=ctx.createLinearGradient(0,Math.min(...points.map(p=>p[1])),0,bottom)
    fill.addColorStop(0,'rgba('+color+','+(i===0?(dark?.78:.75):.6)+')')
    fill.addColorStop(1,'rgba('+(i===0?(dark?'148,163,184,.32':'71,85,105,.28'):fg+',.3')+')')
    return {stroke,area,fill,color:'rgba('+color+','+(i===0?(dark?.78:.75):.6)+')'}
  })
  state.hit={left,right,top,bottom,end,ids,dx,series:chartSeries}
  const start=performance.now()
  const paint=now=>{
    if(!el.isConnected||document.hidden||!state.visible||el.closest('[data-paused]'))return
    const late=Date.now()-chartSeries[ids[0]].at(-1)[0]-250
    const progress=chartLive&&!matchMedia('(prefers-reduced-motion:reduce)').matches?Math.min(1,Math.max(-.25,late/1000,(now-start)/1000)):1
    const scale=(state.from+(k-state.from)*Math.max(0,progress))/k,at=t=>state.had?.includes(t)?bottom-(bottom-y(t))*scale:y(t)
    state.shift=dx*(1-progress)
    ctx.clearRect(0,0,w,h)
    ctx.fillStyle='rgba('+fg+',.6)';ctx.textBaseline='middle';ctx.textAlign=side?'right':'left'
    if(side){
      ctx.strokeStyle='rgba('+fg+',.1)';ctx.lineWidth=1;ctx.setLineDash([4,2]);ctx.beginPath()
      for(const t of lines0){const h=Math.floor(at(t))+.5;ctx.moveTo(left,h);ctx.lineTo(right,h)}
      ctx.stroke();ctx.setLineDash([])
    }
    for(const t of ticks)ctx.fillText(label(t),side?left-8:right+4,at(t))
    ctx.save();ctx.beginPath();ctx.rect(left-1,top-.75,Math.max(0,right-left)+2.5,bottom-top+1.5);ctx.clip()
    const move={a:1,d:scale,e:state.shift,f:bottom*(1-scale)}
    for(const l of lines){
      ctx.save();ctx.transform(1,0,0,scale,move.e,move.f);ctx.fillStyle=l.fill;ctx.globalAlpha=.7;ctx.fill(l.area);ctx.restore()
      const p=new Path2D();p.addPath(l.stroke,move)
      ctx.strokeStyle=l.color;ctx.lineWidth=side?1:1.5;ctx.stroke(p)
    }
    ctx.restore()
    if(state.mouse)hintAt(el,state)
    if(progress<1)state.frame=requestAnimationFrame(paint)
  }
  paint(start)
}
const inView=new IntersectionObserver(entries=>{
  for(const {target,isIntersecting} of entries){
    const s=plots.get(target);if(!s)continue
    s.visible=isIntersecting;drawChart(target)
  }
})
const sizeView=new ResizeObserver(entries=>{
  for(const {target} of entries){
    const s=plots.get(target);if(!s)continue
    clearTimeout(s.resize);s.resize=setTimeout(()=>drawChart(target),100)
  }
})
function hintAt(el,s){
  const {right,top,bottom,end,ids,dx,series}=s.hit,[mx,my]=s.mouse,box=el.parentNode
  const at=n=>right+(series[ids[0]][n][0]-end)*dx/1000+s.shift
  const n=series[ids[0]].reduce((a,_,i)=>Math.abs(at(i)-mx)<Math.abs(at(a)-mx)?i:a,0)
  const line=s.line??=Object.assign(document.createElement('i'),{className:'ov-cross'})
  line.style.cssText=`left:${Math.floor(at(n))}px;top:${top}px;height:${bottom-top}px`
  if(!line.isConnected)box.append(line)
  const points=ids.map(i=>series[i][n])
  if(points[0][2]){s.hint?.remove();return}
  const hint=s.hint??=Object.assign(document.createElement('div'),{className:'ov-hint'}),fresh=!hint.isConnected
  const head=box.closest('.ov-unit')?.querySelector('.ov-title')??box.parentNode.querySelector('header')
  const names=ids.length>1?[...head.querySelectorAll('span')].map(e=>e.textContent):[head.firstChild.textContent]
  hint.replaceChildren(...points.map((p,j)=>{
    const row=document.createElement('div'),dot=document.createElement('i')
    dot.dataset.series=ids[j]
    row.append(dot,`${names[j]} (${new Date(p[0]).toTimeString().slice(0,8)}): ${chartUnits(p[1],ids[j])}`)
    return row
  }))
  if(fresh){hint.style.transition='none';box.append(hint)}
  const w=hint.offsetWidth,h=hint.offsetHeight,W=el.clientWidth,H=el.clientHeight
  let x=mx+20,y=my+20
  if(x+w>W)x=mx-w-20
  if(y+h>H)y=my-h-20
  const edge=box.closest('.ov-card,#ov-side').getBoundingClientRect().right-el.getBoundingClientRect().left-4
  hint.style.left=Math.min(edge-w,Math.max(0,Math.min(W-w,x)))+'px';hint.style.top=Math.max(0,Math.min(H-h,y))+'px'
  if(fresh){hint.offsetWidth;hint.style.transition=''}
}
function chartHint(e){
  const el=e.currentTarget,s=plots.get(el)
  if(!s?.hit)return
  const r=el.getBoundingClientRect(),x=e.clientX-r.left
  clearTimeout(s.leave)
  if(e.type==='pointerleave'||e.type==='pointercancel'||(e.type==='pointerup'&&e.pointerType==='touch')||x<s.hit.left||x>s.hit.right){
    s.mouse=null;s.line?.remove()
    s.leave=setTimeout(()=>{s.hint?.classList.add('gone');s.leave=setTimeout(()=>{s.hint?.remove();s.hint=null},200)},100)
    return
  }
  s.hint?.classList.remove('gone');s.mouse=[x,e.clientY-r.top];hintAt(el,s)
}
window.nkCurves=(json,live)=>{
  if(json)chartSeries=JSON.parse(json)
  chartLive=live
  for(const [el,s] of plots)if(!el.isConnected){
    cancelAnimationFrame(s.frame);clearTimeout(s.resize);inView.unobserve(el);sizeView.unobserve(el)
    s.hint?.remove();s.line?.remove();plots.delete(el)
  }
  for(const el of document.querySelectorAll('canvas[data-series]')){
    if(!plots.has(el)){
      plots.set(el,{visible:false})
      for(const type of ['pointermove','pointerdown','pointerleave','pointercancel','pointerup'])el.addEventListener(type,chartHint)
      inView.observe(el);sizeView.observe(el)
    }else drawChart(el,!!json)
  }
}
document.addEventListener('visibilitychange',()=>window.nkCurves('',chartLive))
new MutationObserver(()=>window.nkCurves('',chartLive)).observe(document.documentElement,{attributes:true,attributeFilter:['data-theme']})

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
// Add each optional sheet at most once per document, including on failure.
// The browser only requests the font ranges used by the current text.
const fontSheets = new Map([
  ['MiSans', 'MiSans-VF-CLK-r3pe.css'],
  ['SarasaUi', 'SarasaUiSC-Regular-BpZRJMzz.css'],
  ['FiraSans', 'fira-sans-CYjKTHss.css'],
  ['flags', 'flags.css'],
])
function loadFontSheet(key) {
  const file = fontSheets.get(key)
  if (!file) return
  fontSheets.delete(key)
  const link = document.createElement('link')
  link.rel = 'stylesheet'
  link.href = new URL('./fonts/' + file, import.meta.url).href
  document.head.append(link)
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
  const selected = fonts.has(font) ? font : 'MiSans'
  loadFontSheet(selected)
  loadFontSheet('flags')
  style.fontFamily=(emoji==='twemoji'?'Twemoji':'NotoEmoji')+','+fonts.get(selected)+',system-ui,sans-serif'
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

// Canvas layout uses the same 32 alternating relaxation passes as the design fixture.
// Modified from Apache ECharts 6.1.0 (Apache-2.0). See THIRD_PARTY_NOTICES.md.
function flowLayout(rows,w,h){
  const nodes=[],edges=[],ids=new Map(),counts=new Map()
  function node(layer,name){
    const key=layer+':'+name
    if(!ids.has(key)){
      const n={layer,name,in:[],out:[],id:nodes.length}
      ids.set(key,n);nodes.push(n)
    }
    return ids.get(key)
  }
  function link(a,b){
    const key=a.id+':'+b.id
    if(!counts.has(key)){
      const edge={a,b,count:0}
      counts.set(key,edge);edges.push(edge);a.out.push(edge);b.in.push(edge)
    }
    counts.get(key).count++
  }
  for(const [src,rule,entry,exit] of rows){
    const a=node(0,src),b=node(1,rule),d=node(3,exit)
    link(a,b)
    if(entry===exit)link(b,d)
    else{const c=node(2,entry);link(b,c);link(c,d)}
  }
  nodes.sort((a,b)=>a.layer-b.layer||a.name.localeCompare(b.name))
  const cols=[],sum=arr=>arr.reduce((t,e)=>t+e.value,0)
  for(const e of edges)e.value=10*Math.log10(e.count+1)
  for(const n of nodes){
    n.depth=n.in.reduce((d,e)=>Math.max(d,e.a.depth+1),0)
    n.value=Math.max(sum(n.in),sum(n.out))
    ;(cols[n.depth]??=[]).push(n)
  }
  const height=h*.9,gap=Math.min(4,...cols.map(c=>height*.75/c.length))
  const scale=Math.min(...cols.map(c=>(height-gap*(c.length-1))/sum(c)))
  const dx=(w*.75-15)/(cols.length-1)
  for(const col of cols)col.forEach((n,i)=>{n.y=i;n.h=n.value*scale;n.x=.05*w+n.depth*dx})
  function separate(){
    for(const col of cols){
      col.sort((a,b)=>a.y-b.y)
      let end=0
      for(const n of col){n.y=Math.max(end,n.y);end=n.y+n.h+gap}
      if(end-gap>height){
        end=height
        for(let i=col.length-1;i>=0;i--){const n=col[i];n.y=Math.min(n.y,end-n.h);end=n.y-gap}
      }
    }
  }
  const mid=n=>n.y+n.h/2
  separate()
  for(let i=0,alpha=1;i<32;i++){
    alpha*=.99
    for(const [list,side,to] of [[cols.slice().reverse(),'out','b'],[cols,'in','a']]){
      for(const col of list)for(const n of col){
        const links=n[side]
        if(links.length)n.y+=alpha*(links.reduce((v,e)=>v+e.value*mid(e[to]),0)/sum(links)-mid(n))
      }
      separate()
    }
  }
  for(const n of nodes)n.y+=h*.05
  for(const n of nodes){
    for(const [links,to,key] of [[n.in,'a','end'],[n.out,'b','start']]){
      let y=n.y
      for(const e of links.sort((a,b)=>a[to].y-b[to].y)){e[key]=y;y+=e.value*scale}
    }
  }
  for(const e of edges){
    const x=e.a.x+15,r=e.b.x,m=(x+r)/2,y=e.start,z=e.end,t=Math.max(1,e.value*scale)
    const p=e.path=new Path2D()
    p.moveTo(x,y);p.bezierCurveTo(m,y,m,z,r,z);p.lineTo(r,z+t);p.bezierCurveTo(m,z+t,m,y+t,x,y+t);p.closePath()
  }
  return {nodes,edges,cols,dx}
}
let flowView
window.nkTopology=(json,labels)=>{
  const el=document.getElementById('ov-sankey')
  if(!el)return
  if(flowView?.el!==el){
    flowView?.close()
    const frame=el.parentElement,tip=frame.lastElementChild,card=frame.parentElement
    const ctx=el.getContext('2d'),colors=['#6a6fc5','#a8d4a0','#fddb8a','#f2a0a0'],light=['#747ad8','#b8e9b0','#fff097','#ffb0b0']
    const words=labels.split('|')
    let selected,graph,pending,current,raf,since=0,fade
    const seen=new WeakMap()
    function draw(){
      cancelAnimationFrame(fade)
      if(!graph||document.hidden)return
      const part=matchMedia('(prefers-reduced-motion:reduce)').matches?1:Math.min(1,(performance.now()-since)/300)
      const eased=(o,to)=>{const s=seen.get(o)??{from:to,to};if(s.to!==to){s.from=s.now??s.to;s.to=to}s.now=s.from+(to-s.from)*part;seen.set(o,s);return s.now}
      if(part<1)fade=requestAnimationFrame(draw)
      const {nodes,edges,cols,dx}=graph
      const w=el.clientWidth,h=el.clientHeight
      const font=innerWidth<=768?10:12,limit=card.hasAttribute('data-full')?45:font===10?20:30
      const keep=new Set()
      function walk(n,side,key){
        keep.add(n)
        for(const e of n[side])if(!keep.has(e)){keep.add(e);walk(e[key],side,key)}
      }
      if(selected){keep.add(selected);walk(selected.a||selected,'in','a');walk(selected.b||selected,'out','b')}
      const color=n=>(n===selected||selected?.a===n||selected?.b===n?light:colors)[n.layer]
      ctx.clearRect(0,0,w,h)
      for(const e of edges){
        const g=ctx.createLinearGradient(e.a.x+15,0,e.b.x,0)
        g.addColorStop(0,color(e.a));g.addColorStop(1,color(e.b))
        ctx.fillStyle=g;ctx.globalAlpha=eased(e,selected===e ? .5 : selected&&!keep.has(e) ? .02 : .2)
        ctx.fill(e.path)
      }
      for(const n of nodes){
        ctx.globalAlpha=eased(n,selected&&!keep.has(n)?.1:1)
        ctx.fillStyle=color(n);ctx.beginPath();ctx.rect(n.x,n.y,15,n.h);ctx.fill()
      }
      ctx.font=font+'px '+getComputedStyle(el).fontFamily;ctx.textBaseline='middle'
      ctx.fillStyle=darkCharts()?'#f5f5f7':'#1d1d1f'
      for(const col of cols){
        const ys=[]
        for(const n of col.slice().sort((a,b)=>b.h-a.h||a.y-b.y)){
          const y=n.y+n.h/2
          if(ys.some(v=>Math.abs(y-v)<font))continue
          ys.push(y)
          const max=col===cols.at(-1)?w*.2-7:dx-24
          const chars=Array.from(n.name),part=()=>(n.layer<2?chars.slice(-k):chars.slice(0,k)).join('')
          let text=n.name,k=Math.min(chars.length,limit)
          while(k&&part().length>limit)k--
          while(k&&(k<chars.length&&text===n.name||ctx.measureText(text).width>max)){
            text=n.layer<2?'...'+part():part()+'...';k--
          }
          ctx.globalAlpha=seen.get(n).now
          if(ctx.measureText(text).width<=max)ctx.fillText(text,n.x+20,y)
        }
      }
      ctx.globalAlpha=1
    }
    function refresh(){
      if(!el.isConnected||document.hidden||!el.clientWidth||!el.clientHeight)return
      if(!selected&&pending!==undefined){current=pending;pending=undefined}
      const w=el.clientWidth,h=el.clientHeight,d=devicePixelRatio
      el.width=w*d;el.height=h*d;ctx.setTransform(d,0,0,d,0,0)
      frame.toggleAttribute('data-empty',!current?.length)
      const first=!graph
      graph=current?.length?flowLayout(current,w,h):null;draw()
      if(first&&graph)for(const a of el.getAnimations()){a.cancel();a.play()}
    }
    function pointer(e){
      const x=e.offsetX,y=e.offsetY,old=selected
      selected=null
      if(graph&&['pointermove','pointerdown'].includes(e.type)){
        selected=graph.nodes.find(n=>x>=n.x&&x<n.x+15&&y>=n.y&&y<=n.y+n.h)||graph.edges.findLast(v=>ctx.isPointInPath(v.path,x*devicePixelRatio,y*devicePixelRatio))
      }
      if(old!==selected){since=performance.now();if(!selected&&pending)refresh();else draw()}
      tip.hidden=!selected
      if(!selected)return
      const n=selected
      tip.textContent=n.a?n.a.name+' → '+n.b.name+'\n'+words[5]+': '+n.count:n.name+'\n'+words[4]+': '+words[n.layer]
      tip.style.left=Math.max(0,x+(x+20+tip.offsetWidth>el.clientWidth?-20-tip.offsetWidth:20))+'px'
      tip.style.top=Math.max(0,y+(y+20+tip.offsetHeight>el.clientHeight?-20-tip.offsetHeight:20))+'px'
    }
    for(const type of ['pointermove','pointerdown','pointercancel','pointerleave','pointerup'])el.addEventListener(type,pointer)
    const observer=new ResizeObserver(()=>{selected=null;tip.hidden=true;refresh()})
    observer.observe(el)
    const theme=new MutationObserver(()=>draw())
    theme.observe(document.documentElement,{attributes:true,attributeFilter:['data-theme','style']})
    document.fonts.addEventListener('loadingdone',draw)
    flowView={el,close(){observer.disconnect();theme.disconnect();document.fonts.removeEventListener('loadingdone',draw);cancelAnimationFrame(raf);cancelAnimationFrame(fade)},set(rows){pending=rows;if(!selected){cancelAnimationFrame(raf);raf=requestAnimationFrame(refresh)}}}
  }
  flowView.set(JSON.parse(json))
}
document.addEventListener('keydown',e=>{if(e.key==='Escape')document.querySelector('#ov-flow[data-full] #ov-full')?.click()})
new MutationObserver(()=>{if(flowView&&!flowView.el.isConnected){flowView.close();flowView=null}}).observe(document.body,{subtree:true,childList:true})

try {
  const { default: init, connect_setup, history_domain, asset_digest, open_city } = await import('./dashboard.js')
  historyDomain=history_domain;assetDigest=asset_digest;openCity=open_city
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
