// The browser owns GPU handles. Camera limits, point projection, mesh and shading
// are provided by the separate Rust module, instantiated directly without bindings.
export async function mount(root,wasm,outline,notify){
  const {instance:{exports:m}}=await WebAssembly.instantiate(wasm,{env:Math})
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
    canvas.style.background=stars?'linear-gradient(#ebebeb,#ebebeb),url('+skyUrl+')':'';canvas.style.backgroundBlendMode='color-burn,normal'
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
  // 两种颜色在线性空间里混，星空时再过一遍和着色程序相同的色调映射
  const linear=v=>v<=.04045?v/12.92:((v+.055)/1.055)**2.4,encode=v=>v<=.0031308?v*12.92:1.055*v**(1/2.4)-.055
  const rgb=s=>[1,3,5].map(i=>linear(parseInt(s.slice(i,i+2),16)/255)),cache=new Map()
  function mixed(a,b,v,stars,k,glow){
    const key=a+b+v+stars+k+glow
    if(cache.has(key))return cache.get(key)
    let c=rgb(a),e=rgb(b)
    c=c.map((x,i)=>x+(e[i]-x)*v)
    if(stars){
      const [r,g,h]=c.map(x=>x*1.75*k)
      const q=[.59719*r+.35458*g+.04823*h,.076*r+.90834*g+.01566*h,.0284*r+.13383*g+.83777*h].map(x=>(x*(x+.0245786)-.000090537)/(x*(.983729*x+.432951)+.238081))
      c=[1.60475*q[0]-.53108*q[1]-.07367*q[2],-.10208*q[0]+1.10813*q[1]-.00605*q[2],-.00327*q[0]-.07276*q[1]+1.07602*q[2]]
    }
    c=c.map(x=>encode(Math.min(1,Math.max(0,x))))
    const top=glow?Math.max(...c,.004):1,out='rgba('+c.map(x=>Math.round(255*x/top)).join()+','+top+')'
    cache.set(key,out);return out
  }
  const halos=new Map()
  function halo(color){
    if(halos.has(color))return halos.get(color)
    const image=document.createElement('canvas');image.width=image.height=128
    const c=image.getContext('2d'),g=c.createRadialGradient(64,64,0,64,64,64)
    for(let n=0;n<=10;n++){const u=n/10,f=Math.sqrt(1-u*u);g.addColorStop(u,mixed(color,color,0,true,.5*(.34*f**2.4+.5*f**9)**2,true))}
    c.fillStyle=g;c.fillRect(0,0,128,128);halos.set(color,image);return image
  }
  let point=new Float64Array(m.memory.buffer)
  function routes(az,tilt,d,stars,dark,now){
    const tone=(a,b=a,v=0,k=1,glow=false)=>mixed(a,b,v,stars,k,glow)
    hits=[]
    // 每条线 36 段，每 per 段一种颜色。同色的全部线并在一条路径里一次描完，描几次和城市多少无关
    const per=3
    const lines=[[],[]],flows=[new Path2D(),new Path2D()],dots=[],origin=points[0]
    const project=(pt,v)=>{
      const at=m.project(m.angle(pt.lng*rad-home),pt.lat*rad,homeLat,v,flat,az,tilt,d,width,height,panX,panY)
      if(point.buffer!==m.memory.buffer)point=new Float64Array(m.memory.buffer)
      return [point[at/8],point[at/8+1],point[at/8+2],point[at/8+3]]
    }
    const start=project(origin,0)
    for(const [index,pt] of points.entries()){
      const coords=index?project(pt,1):start
      if(coords[3]&&coords[0]>=0&&coords[0]<=width&&coords[1]>=0&&coords[1]<=height){
        const color=pt.direct?'#ff9f43':index?'#79d8ff':'#ffffff'
        const dot={pt,front:flat||(d-height/(.498656*coords[2]))*d>1.01,x:coords[0],y:coords[1],r:.011*coords[2]*(index?1:1.18),color,index}
        dots.push(dot);hits.push(dot)
      }
      if(!index)continue
      const lit=!reduced.matches&&phase>=0&&phase<1&&(pt.up||pt.down),track=lit?[start]:null
      const kind=pt.direct?1:0,paths=lines[kind]
      let last=start,pen=-1
      for(let j=1;j<=36;j++){
        const next=j===36?coords:project(pt,j/36)
        track?.push(next)
        if(last[3]||next[3]){
          let a=last,b=next
          if(!last[3]||!next[3]){
            let lo=(j-1)/36,hi=j/36,edge=last[3]?last:next
            for(let n=0;n<6;n++){
              const mid=(lo+hi)/2,q=project(pt,mid)
              if(q[3]===last[3])lo=mid;else hi=mid
              if(q[3])edge=q
            }
            if(last[3])b=edge;else a=edge
          }
          const slot=Math.floor((j-1)/per),path=paths[slot]??=new Path2D()
          if(a!==last||pen!==slot)path.moveTo(a[0],a[1])
          path.lineTo(b[0],b[1]);pen=b===next?slot:-1
        }else pen=-1
        last=next
      }
      // 亮段就在画出来的折线上取，不用再算投影
      if(track)for(const down of [false,true])if(down?pt.down:pt.up){
        const progress=phase*1.14,from=Math.max(0,progress-.14),to=Math.min(1,progress)
        let on=false
        const put=v=>{
          const s=Math.min(35,Math.floor(v*36)),f=v*36-s,a=track[s],b=track[s+1]
          if(!a[3]||!b[3]){on=false;return}
          const x=a[0]+(b[0]-a[0])*f,y=a[1]+(b[1]-a[1])*f
          if(on)flows[kind].lineTo(x,y);else flows[kind].moveTo(x,y)
          on=true
        }
        const lo=down?1-to:from,hi=down?1-from:to
        put(lo)
        for(let s=Math.floor(lo*36)+1;s/36<hi;s++)put(s/36)
        put(hi)
      }
    }
    ctx.lineJoin='round'
    const ends=[['#b8f7ff','#4f9dff'],['#ffd09a','#ff7a1a']],shine=[stars||dark?'#ffffff':'#5ad9ef','#ff9f43']
    // 细线不全透明，相邻两段各多描半个线宽才没有缝；光晕是相加的，正好对齐就没有缝
    function strokes(lit,w,opacity,add,k=1){
      ctx.globalCompositeOperation=add?'lighter':'source-over';ctx.globalAlpha=opacity;ctx.lineWidth=w;ctx.lineCap=lit?'round':add?'butt':'square'
      for(const i of [0,1]){
        if(lit){ctx.strokeStyle=tone(shine[i],shine[i],0,k,k<1);ctx.stroke(flows[i]);continue}
        lines[i].forEach((path,j)=>{ctx.strokeStyle=tone(ends[i][0],ends[i][1],(j+.5)*per/36,k,k<1);ctx.stroke(path)})
      }
    }
    if(stars)strokes(false,5.5,1,true,.037)
    strokes(false,stars?1.05:1.45,.96,false,1.12)
    if(stars)strokes(true,9,1,true,.06)
    strokes(true,2.6,.96,stars,1.26)
    ctx.globalCompositeOperation='source-over';ctx.globalAlpha=1
    for(const dot of dots){
      ctx.fillStyle=stars?tone(dot.color,'#ffffff',.22,1.45):dot.color;ctx.beginPath();ctx.arc(dot.x,dot.y,dot.r,0,pi*2);ctx.fill()
      if(stars){
        const radius=dot.r*2.91
        ctx.globalAlpha=.82+.18*Math.sin(.0021*now);ctx.globalCompositeOperation='lighter'
        ctx.drawImage(halo(!dot.index?'#a9e9ff':dot.pt.direct?'#ff7a1a':'#3fa8ff'),dot.x-radius,dot.y-radius,2*radius,2*radius);ctx.globalCompositeOperation='source-over';ctx.globalAlpha=1
      }
    }
    const scale=1-(flat?(d/base-.35)/.8:(d-2.65)/4.85)
    const max=Math.round(3+(Math.max(3,Math.min(64,Math.floor(width*height/5500)))-3)*scale*scale)
    const used=[]
    ctx.font='600 10px '+getComputedStyle(root).fontFamily
    if(labels)for(const dot of dots){
      const city=dot.pt.city
      if(!city||!dot.front||used.length>=max)continue
      const w=12+ctx.measureText(city).width,x=dot.x-w/2,y=dot.y-27
      if(used.some(b=>Math.abs(b.y-y)<22&&b.x<x+w+4&&x<b.x+b.w+4))continue
      let label=names.children[used.length]
      if(!label){label=document.createElement('span');names.append(label)}
      if(label.textContent!==city)label.textContent=city
      label.style.transform='translate('+x+'px,'+y+'px)'
      used.push({x,y,w})
    }
    while(names.children.length>used.length)names.lastChild.remove()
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
