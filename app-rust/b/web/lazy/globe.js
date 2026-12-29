// The browser owns GPU handles. Camera limits, point projection, mesh and shading
// are provided by the separate Rust module, instantiated directly without bindings.
export async function mount(root,wasm,outline,notify){
  const {instance:{exports:m}}=await WebAssembly.instantiate(wasm,{env:Math})
  const canvas=root.querySelector('.earth-gl'),overlay=root.querySelector('.earth-overlay')
  const gl=canvas.getContext('webgl2',{alpha:true,antialias:true,premultipliedAlpha:false})
  if(!gl)throw Error('WebGL')
  const p=gl.createProgram()
  for(const i of [0,1]){
    const s=gl.createShader(i?gl.FRAGMENT_SHADER:gl.VERTEX_SHADER)
    gl.shaderSource(s,new TextDecoder().decode(new Uint8Array(m.memory.buffer,m.shader(i),m.length(i))))
    gl.compileShader(s)
    if(!gl.getShaderParameter(s,gl.COMPILE_STATUS))throw Error(gl.getShaderInfoLog(s))
    gl.attachShader(p,s);gl.deleteShader(s)
  }
  gl.linkProgram(p)
  if(!gl.getProgramParameter(p,gl.LINK_STATUS))throw Error(gl.getProgramInfoLog(p))
  gl.useProgram(p)
  const u=Object.fromEntries(['scene','camera','pan','radius','dark','sun','space','surface','dayMap','nightMap','outline'].map(k=>[k,gl.getUniformLocation(p,k)]))
  const textures=[]
  function texture(slot,data){
    gl.activeTexture(gl.TEXTURE0+slot)
    if(!textures[slot])textures[slot]=gl.createTexture()
    gl.bindTexture(gl.TEXTURE_2D,textures[slot])
    gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_T,gl.CLAMP_TO_EDGE)
    gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,gl.LINEAR_MIPMAP_LINEAR)
    if(data instanceof ImageBitmap)gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA,gl.RGBA,gl.UNSIGNED_BYTE,data)
    else gl.texImage2D(gl.TEXTURE_2D,0,gl.R8,data?2048:1,data?1024:1,0,gl.RED,gl.UNSIGNED_BYTE,data||new Uint8Array(1))
    gl.generateMipmap(gl.TEXTURE_2D)
  }
  for(const [i,k] of ['outline','surface','dayMap','nightMap'].entries()){gl.uniform1i(u[k],i);texture(i,null)}
  let dead=false,visible=false,raf,timer,old=0,rotation=0,yaw=-.713,pitch=.307,dist=5.1315,panX=0,panY=0
  let targetYaw=yaw,targetPitch=pitch,flat=root.dataset.map==='2d',mix=Number(flat),mapDistance=0,base=0
  let rotating=false,labels=true,space=false,ready=false,skyUrl,points=[],updated=0,home=0,homeLat=0,haveHome=false
  let width=0,height=0,ratio=1,phase=0
  const reduced=matchMedia('(prefers-reduced-motion:reduce)'),ctx=overlay.getContext('2d'),pi=Math.PI,rad=pi/180
  async function mask(bytes){
    const stream=new Blob([bytes]).stream().pipeThrough(new DecompressionStream('deflate'))
    const data=new Uint8Array(await new Response(stream).arrayBuffer())
    if(data.length!==262144)throw Error('mask')
    if(dead)return
    const view=new Uint8Array(m.memory.buffer,m.reserve(),2097152)
    view.set(data);m.expand();texture(0,view);request()
  }
  function request(){
    if(!raf&&!dead&&!document.hidden&&visible)raf=requestAnimationFrame(draw)
  }
  function resize(){
    const w=root.clientWidth,h=root.clientHeight
    if(!w||!h)return
    ratio=devicePixelRatio;width=w;height=h
    for(const e of [canvas,overlay]){e.width=w*ratio;e.height=h*ratio}
    ctx.setTransform(ratio,0,0,ratio,0,0)
    gl.viewport(0,0,canvas.width,canvas.height)
    const next=m.distance(w,h)
    mapDistance=next*(base?mapDistance/base:1/1.2);base=next;request()
  }
  function draw(now){
    raf=0
    if(!width||dead||!visible||document.hidden||!root.isConnected)return
    const dt=old?Math.min(.05,(now-old)/1000):0;old=now
    if(rotating&&!flat)rotation=m.step(rotation,dt)
    const delta=Number(flat)-mix
    mix+=Math.sign(delta)*Math.min(Math.abs(delta),reduced.matches?1:dt/.8)
    const k=m.ease(mix),moving=k>0&&k<1
    const drag=Math.abs(targetYaw-yaw)+Math.abs(targetPitch-pitch)>.00001
    yaw+=(targetYaw-yaw)*(drag?.05:1);pitch+=(targetPitch-pitch)*(drag?.05:1)
    const az=(yaw+rotation)*(1-k),tilt=pitch*(1-k),d=dist*(1-k)+mapDistance*k
    const dark=getComputedStyle(root).colorScheme==='dark'
    const stars=space&&ready&&!k&&!flat
    root.toggleAttribute('data-sky',stars)
    canvas.style.backgroundImage=stars?'url('+skyUrl+')':''
    gl.clear(gl.COLOR_BUFFER_BIT|gl.DEPTH_BUFFER_BIT)
    gl.uniform4f(u.camera,az,tilt,d,k);gl.uniform2f(u.pan,panX,panY)
    gl.uniform1i(u.dark,dark);gl.uniform1i(u.space,stars)
    if(stars){
      const date=new Date(),day=(date-Date.UTC(date.getUTCFullYear(),0,0))/86400000
      const g=2*pi/365*(day-1.5)
      const eq=229.18*(.000075+.001868*Math.cos(g)-.032077*Math.sin(g)-.014615*Math.cos(2*g)-.040849*Math.sin(2*g))
      const dec=.006918-.399912*Math.cos(g)+.070257*Math.sin(g)-.006758*Math.cos(2*g)+.000907*Math.sin(2*g)-.002697*Math.cos(3*g)+.00148*Math.sin(3*g)
      const lon=pi-(date.getUTCHours()*60+date.getUTCMinutes()+eq)*pi/720-home+az
      const y=Math.sin(dec),z=Math.cos(dec)*Math.cos(lon)
      gl.uniform3f(u.sun,Math.cos(dec)*Math.sin(lon),y*Math.cos(tilt)-z*Math.sin(tilt),y*Math.sin(tilt)+z*Math.cos(tilt))
    }
    gl.enable(gl.DEPTH_TEST);gl.enable(gl.CULL_FACE);gl.cullFace(gl.BACK)
    gl.uniform1f(u.radius,1)
    for(const side of k===1?[0,-1,1]:[0]){
      gl.uniform4f(u.scene,width/height,home,0,side)
      gl.drawArrays(gl.TRIANGLES,0,384*192*6)
    }
    if(stars){
      gl.cullFace(gl.FRONT);gl.enable(gl.BLEND);gl.blendFunc(gl.SRC_ALPHA,gl.ONE_MINUS_SRC_ALPHA)
      gl.uniform1f(u.radius,1.045);gl.drawArrays(gl.TRIANGLES,0,384*192*6);gl.disable(gl.BLEND)
    }
    ctx.clearRect(0,0,width,height)
    phase=(now-updated)/850
    if(!moving&&points.length)routes(az,tilt,d,stars,dark,now)
    if(drag||mix!==Number(flat)||rotating&&!flat||stars||points.length&&phase<1)request()
  }
  function routes(){}
  function zoom(delta){
    if(mix!==Number(flat))return
    if(flat)mapDistance=m.zoom(mapDistance,delta,base)
    else dist=m.zoom(dist,delta,0)
    request()
  }
  const listeners=new AbortController(),signal=listeners.signal
  function on(el,event,cb){el.addEventListener(event,cb,{signal,passive:false})}
  on(overlay,'wheel',e=>{
    e.preventDefault()
    if(e.ctrlKey||e.metaKey)zoom(e.deltaY*(e.ctrlKey&&Math.abs(e.deltaY)<20?10:1))
    else{root.setAttribute('data-hint','');clearTimeout(timer);timer=setTimeout(()=>root.removeAttribute('data-hint'),1200)}
  })
  const fingers=new Map()
  const span=()=>{const [a,b]=fingers.values();return b?Math.hypot(a.clientX-b.clientX,a.clientY-b.clientY):0}
  on(overlay,'pointerdown',e=>{overlay.setPointerCapture(e.pointerId);fingers.set(e.pointerId,e)})
  on(overlay,'pointermove',e=>{
    const last=fingers.get(e.pointerId)
    if(!last||mix!==Number(flat))return
    const prev=span();fingers.set(e.pointerId,e)
    if(prev&&span())zoom(Math.log(prev/span())*2600)
    const dx=e.clientX-last.clientX,dy=e.clientY-last.clientY
    if(flat){panX+=dx*.498656*mapDistance/height;panY-=dy*.498656*mapDistance/height}
    else{targetYaw+=dx*2*pi*.55/height;targetPitch=Math.min(pi/2,Math.max(-pi/2,targetPitch+dy*2*pi*.55/height))}
    request()
  })
  for(const type of ['pointerup','pointercancel','lostpointercapture'])on(overlay,type,e=>fingers.delete(e.pointerId))
  const io=new IntersectionObserver(([e])=>{visible=e.isIntersecting;old=0;request()})
  const ro=new ResizeObserver(resize)
  const theme=new MutationObserver(request)
  theme.observe(document.documentElement,{attributes:true,attributeFilter:['data-theme','style']})
  on(document,'visibilitychange',()=>{old=0;request()})
  io.observe(root);ro.observe(root);resize()
  if(outline)mask(outline).catch(()=>notify('mask'))
  return {mask,zoom,
    update(data){
      flat=data.flat;space=data.space;rotating=data.rotate;labels=data.labels
      if(data.points){
        points=data.points;updated=performance.now()
        if(points.length){
          const lng=points[0].lng*rad,lat=points[0].lat*rad
          if(!haveHome||lng!==home||lat!==homeLat){
            home=lng;homeLat=lat;haveHome=true;rotation=yaw=targetYaw=0;pitch=targetPitch=Math.max(-pi/12,Math.min(pi/12,lat))
          }
        }
      }
      request()
    },
    async sky(buffers){
      const images=await Promise.all(buffers.slice(0,3).map(b=>createImageBitmap(new Blob([b]))))
      if(!dead){images.forEach((img,i)=>texture(i+1,img));skyUrl=URL.createObjectURL(new Blob([buffers[3]],{type:'image/jpeg'}));ready=true;request()}
      images.forEach(img=>img.close())
    },
    close(){dead=true;listeners.abort();clearTimeout(timer);cancelAnimationFrame(raf);ro.disconnect();io.disconnect();theme.disconnect();if(skyUrl)URL.revokeObjectURL(skyUrl);gl.getExtension('WEBGL_lose_context')?.loseContext()}
  }
}
