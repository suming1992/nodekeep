// The browser owns GPU handles. Camera limits, point projection, mesh and shading
// are provided by the separate Rust module, instantiated directly without bindings.
export async function mount(root,wasm,outline,notify){
  const {exports:m}=await WebAssembly.instantiate(wasm,{env:Math})
  const canvas=root.querySelector('.earth-gl'),overlay=root.querySelector('.earth-overlay')
  const gl=canvas.getContext('webgl2',{alpha:true,antialias:true})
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
  const textures=[],sharp=gl.getExtension('EXT_texture_filter_anisotropic')
  function texture(slot,data){
    gl.activeTexture(gl.TEXTURE0+slot)
    if(!textures[slot])textures[slot]=gl.createTexture()
    gl.bindTexture(gl.TEXTURE_2D,textures[slot])
    gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_T,gl.CLAMP_TO_EDGE)
    gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,gl.LINEAR_MIPMAP_LINEAR)
    if(sharp)gl.texParameteri(gl.TEXTURE_2D,sharp.TEXTURE_MAX_ANISOTROPY_EXT,8)
    if(data instanceof ImageBitmap)gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA,gl.RGBA,gl.UNSIGNED_BYTE,data)
    else gl.texImage2D(gl.TEXTURE_2D,0,gl.R8,data?2048:1,data?1024:1,0,gl.RED,gl.UNSIGNED_BYTE,data||new Uint8Array(1))
    gl.generateMipmap(gl.TEXTURE_2D)
  }
  for(const [i,k] of ['outline','surface','dayMap','nightMap'].entries()){gl.uniform1i(u[k],i);texture(i,null)}
  let dead=false,visible=false,raf,timer,old=0,rotation=0,yaw=.713,pitch=.307,dist=5.1315,panX=0,panY=0
  let targetYaw=yaw,targetPitch=pitch,flat=root.dataset.map==='2d',mix=Number(flat),mapDistance=0,base=0
  let rotating=false,labels=true,space=false,ready=false,skyUrl,points=[],updated=0,home=0,homeLat=0,haveHome=false
  let width=0,height=0,ratio=1,phase=0
  const reduced=matchMedia('(prefers-reduced-motion:reduce)'),ctx=overlay.getContext('2d'),pi=Math.PI,rad=pi/180
  async function mask(bytes){
    const image=await createImageBitmap(new Blob([bytes],{type:'image/webp'}))
    if(!dead)texture(0,image)
    image.close();request()
  }
  function request(){
    if(!raf&&!dead&&!document.hidden&&visible)raf=requestAnimationFrame(draw)
  }
  function resize(){
    const w=root.clientWidth,h=root.clientHeight
    if(!w||!h)return
    ratio=Math.min(devicePixelRatio,2);width=w;height=h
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
    if(rotating&&!flat&&!reduced.matches)rotation=m.step(rotation,dt)
    const delta=Number(flat)-mix
    mix+=Math.sign(delta)*Math.min(Math.abs(delta),reduced.matches?1:dt/.8)
    const k=m.ease(mix),moving=k>0&&k<1
    const drag=Math.abs(targetYaw-yaw)+Math.abs(targetPitch-pitch)>.00001
    yaw+=(targetYaw-yaw)*(drag&&!reduced.matches?.05:1);pitch+=(targetPitch-pitch)*(drag&&!reduced.matches?.05:1)
    const az=(yaw+rotation)*(1-k),tilt=pitch*(1-k),d=dist*(1-k)+mapDistance*k
    const dark=getComputedStyle(root).colorScheme==='dark'
    const stars=space&&ready&&!k&&!flat
    root.toggleAttribute('data-sky',stars)
    canvas.style.background=stars?'linear-gradient(#f8f8f8,#f8f8f8),url('+skyUrl+')':'';canvas.style.backgroundBlendMode='color-burn,normal'
    if(stars){
      const f=height/.498656
      canvas.style.backgroundSize=2*pi*f+'px '+pi*f+'px'
      canvas.style.backgroundPosition=width/2+yaw*f+'px '+(height/2-(pi/2+pitch)*f)+'px'
    }
    gl.clear(gl.COLOR_BUFFER_BIT|gl.DEPTH_BUFFER_BIT)
    gl.uniform4f(u.camera,az,tilt,d,k);gl.uniform2f(u.pan,panX,panY)
    gl.uniform1i(u.dark,dark);gl.uniform1i(u.space,stars)
    if(stars){
      const date=new Date(),day=(date-Date.UTC(date.getUTCFullYear(),0,0))/86400000
      const at=m.sun(day,date.getUTCHours()*60+date.getUTCMinutes(),home,az,tilt)
      const sun=new Float64Array(m.memory.buffer,at,3)
      gl.uniform3f(u.sun,sun[0],sun[1],sun[2])
    }
    gl.enable(gl.DEPTH_TEST);gl.enable(gl.CULL_FACE);gl.cullFace(gl.BACK)
    gl.uniform1f(u.radius,1)
    for(const side of k===1?[0,-1,1]:[0]){
      gl.uniform4f(u.scene,width/height,home,0,side)
      gl.drawArrays(gl.TRIANGLES,0,384*192*6)
    }
    if(stars){
      gl.cullFace(gl.FRONT);gl.enable(gl.BLEND);gl.blendFunc(gl.ONE,gl.ONE_MINUS_SRC_ALPHA)
      gl.uniform1f(u.radius,1.045);gl.drawArrays(gl.TRIANGLES,0,384*192*6);gl.disable(gl.BLEND)
    }
    ctx.clearRect(0,0,width,height)
    phase=(now-updated)/850
    names.hidden=moving||points.length<2
    if(names.hidden){hits=[];if(tip)tip.hidden=true;pin=false}
    if(!moving&&points.length>1)routes(az,tilt,d,stars,dark,now)
    if(drag||mix!==Number(flat)||!reduced.matches&&(rotating&&!flat||stars||points.length&&phase<1))request()
  }
  const names=document.createElement('div')
  names.className='earth-names';overlay.after(names)
  const tip=root.querySelector('#earth-tip'),zh=document.documentElement.lang.startsWith('zh')
  const t=(en,cn)=>zh?cn:en
  const wheel=root.querySelector('.earth-wheel')
  if(wheel)wheel.textContent=t('Hold {k} and scroll to zoom the map','按住 {k} 并滚动以缩放地图').replace('{k}',/Mac/.test(navigator.platform)?'⌘':'Ctrl')
  let hits=[],pin=false,down
  const cache=new Map()
  function mixed(stars,dark){
    const key=Number(stars)*2+Number(dark)
    if(cache.has(key))return cache.get(key)
    const colors=new Float64Array(m.memory.buffer,m.palette(stars,dark),88*4)
    const out=Array.from({length:88},(_,i)=>'rgba('+colors.subarray(i*4,i*4+4).join()+')')
    cache.set(key,out);return out
  }
  const halos=new Map()
  function halo(color,tone){
    if(halos.has(color))return halos.get(color)
    const image=document.createElement('canvas');image.width=image.height=128
    const c=image.getContext('2d'),g=c.createRadialGradient(64,64,0,64,64,64)
    for(let n=0;n<=10;n++)g.addColorStop(n/10,tone[55+color*11+n])
    c.fillStyle=g;c.fillRect(0,0,128,128);halos.set(color,image);return image
  }
  let point,font,source
  function routes(az,tilt,d,stars,dark,now){
    const tone=mixed(stars,dark),n=points.length
    hits=[]
    ctx.font='600 10px '+getComputedStyle(root).fontFamily
    if(source!==points||font!==ctx.font){
      const at=m.reserve(n)
      if(!at)return
      point=new Float64Array(m.memory.buffer,at)
      for(const [i,pt] of points.entries())point.set([pt.lng,pt.lat,pt.city?ctx.measureText(pt.city).width:0,pt.up||0,pt.down||0,+pt.direct],i*6)
      source=points;font=ctx.font
    }
    const length=m.routes(n,home,homeLat,flat,az,tilt,d,width,height,panX,panY,base,reduced.matches?-1:phase)
    const paths=[],dots=hits
    for(let i=n*11,end=i+length;i<end;i+=3){
      const id=point[i],path=paths[Math.abs(id)-1]??=new Path2D()
      if(id<0)path.moveTo(point[i+1],point[i+2])
      else path.lineTo(point[i+1],point[i+2])
    }
    for(let index=0,i=n*6;index<n;index++,i+=5){
      if(!point[i+2])continue
      const pt=points[index]
      dots.push({pt,index,x:point[i],y:point[i+1],r:point[i+2],lx:point[i+3],ly:point[i+4],color:pt.direct?2:index?1:0})
    }
    ctx.lineJoin='round'
    // 细线不全透明，相邻两段各多描半个线宽才没有缝；光晕是相加的，正好对齐就没有缝
    function strokes(lit,w,opacity,add,offset=0){
      ctx.globalCompositeOperation=add?'lighter':'source-over';ctx.globalAlpha=opacity;ctx.lineWidth=w;ctx.lineCap=lit?'round':add?'butt':'square'
      for(const i of [0,1]){
        for(let j=i*13+(lit?12:0),end=i*13+(lit?13:12);j<end;j++){
          if(paths[j]){ctx.strokeStyle=tone[offset+j];ctx.stroke(paths[j])}
        }
      }
    }
    if(stars)strokes(false,5.5,1,true,26)
    strokes(false,stars?1.05:1.45,.96,false)
    if(stars)strokes(true,9,1,true,26)
    strokes(true,2.6,.96,stars)
    ctx.globalCompositeOperation='source-over';ctx.globalAlpha=1
    for(const dot of dots){
      ctx.fillStyle=tone[52+dot.color];ctx.beginPath();ctx.arc(dot.x,dot.y,dot.r,0,pi*2);ctx.fill()
      if(stars){
        const radius=dot.r*3.4
        ctx.globalAlpha=.82+.18*Math.sin(.0021*now);ctx.globalCompositeOperation='lighter'
        ctx.drawImage(halo(!dot.index?0:dot.color,tone),dot.x-radius,dot.y-radius,2*radius,2*radius);ctx.globalCompositeOperation='source-over';ctx.globalAlpha=1
      }
    }
    let used=0
    if(labels)for(const dot of dots){
      const city=dot.pt.city,x=dot.lx,y=dot.ly
      if(!Number.isFinite(x))continue
      let label=names.children[used++]
      if(!label){label=document.createElement('span');names.append(label)}
      if(label.textContent!==city)label.textContent=city
      label.style.transform='translate('+x+'px,'+y+'px)'
    }
    while(names.children.length>used)names.lastChild.remove()
  }
  function details(e){
    if(!tip)return
    const x=e.offsetX,y=e.offsetY,dot=hits.find(a=>Math.hypot(a.x-x,a.y-y)<=Math.max(6,a.r))
    overlay.style.cursor=dot?'pointer':''
    tip.hidden=!dot
    if(!dot)return
    const {pt,index}=dot
    const title=document.createElement('strong')
    title.textContent=[pt.city,pt.country].filter(Boolean).join(', ')||t('Unknown','未知')
    const info=document.createElement('p')
    info.textContent=t('Role: ','角色: ')+(index?t('Destination','目的地'):t('Local device','本机'))+'\n'+t('Connection count: ','连接数: ')+pt.count
    tip.replaceChildren(title,info)
    if(index&&pt.hosts?.length){
      const list=document.createElement('div'),head=document.createElement('small')
      head.textContent=t('Top 5 hosts by download','下载量 Top 5 Host');list.append(head)
      for(const [host,n] of pt.hosts){
        const line=document.createElement('div'),name=document.createElement('code'),size=document.createElement('small')
        let v=n,i=0;while(v>=1000&&i<6){v/=1000;i++}
        name.textContent=host;size.textContent=Number(v.toPrecision(3))+' '+['B','kB','MB','GB','TB','PB','EB'][i]
        line.append(name,size);list.append(line)
      }
      tip.append(list)
    }
    tip.popover='manual';if(!tip.matches(':popover-open'))tip.showPopover()
    const place=(x,n,w)=>Math.max(8,Math.min(w-n-8,x+n+20>w?x-n-12:x+12))
    tip.style.left=place(e.clientX,tip.offsetWidth,innerWidth)+'px';tip.style.top=place(e.clientY,tip.offsetHeight,innerHeight)+'px'
  }

  function zoom(delta){
    if(mix!==Number(flat))return
    if(flat)mapDistance=m.zoom(mapDistance,delta,base)
    else dist=m.zoom(dist,delta,0)
    request()
  }
  const listeners=new AbortController(),signal=listeners.signal
  function on(el,event,cb){el.addEventListener(event,cb,{signal,passive:false})}
  on(overlay,'pointerdown',e=>{down=[e.clientX,e.clientY]})
  on(overlay,'pointermove',e=>{if(!pin&&!fingers.size)details(e)})
  on(overlay,'pointerleave',()=>{if(!pin&&tip)tip.hidden=true})
  document.addEventListener('scroll',()=>{if(tip)tip.hidden=true;pin=false},{capture:true,passive:true,signal})
  on(overlay,'pointerup',e=>{if(tip&&down&&Math.hypot(e.clientX-down[0],e.clientY-down[1])<5){details(e);pin=!tip.hidden}})
  on(overlay,'wheel',e=>{
    e.preventDefault()
    if(e.ctrlKey||e.metaKey||root.parentElement.hasAttribute('data-full')){root.removeAttribute('data-hint');zoom(e.deltaY*(e.ctrlKey&&Math.abs(e.deltaY)<20?10:1))}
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
