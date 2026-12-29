#version 300 es
precision highp float;
in vec2 uv;
in vec3 normal;
in vec3 view;
out vec4 color;
uniform sampler2D outline;
uniform sampler2D surface;
uniform sampler2D dayMap;
uniform sampler2D nightMap;
uniform bool dark;
uniform bool space;
uniform vec3 sun;
uniform float radius;
uniform vec4 scene;
vec3 linearRGB(vec3 c){return pow((c+.055)/1.055,vec3(2.4));}
vec3 srgb(vec3 c){return max(vec3(0.),1.055*pow(max(c,vec3(0.)),vec3(1./2.4))-.055);}
void main(){
  if(abs(scene.w)>0.5&&abs((uv.x-.5-scene.y/6.2831853)+scene.w)>1.)discard;
  if(!space){
    vec3 sea=dark?vec3(36.,50.,65.):vec3(220.,230.,240.);
    vec3 land=dark?vec3(140.,162.,184.):vec3(101.,120.,141.);
    color=vec4(srgb(mix(linearRGB(sea/255.),linearRGB(land/255.),texture(outline,uv).r)),1.);
    return;
  }
  vec3 n=normalize(normal),v=normalize(view);
  float o=dot(n,sun),f=1.-abs(dot(v,n));
  vec3 air=mix(linearRGB(vec3(188.,73.,11.)/255.),linearRGB(vec3(77.,178.,255.)/255.),smoothstep(-.25,.75,o));
  float glow=smoothstep(-.5,1.,o);
  if(radius>1.){color=vec4(srgb(air),pow((1.-f)/.27,3.)*glow);return;}
  vec3 tex=texture(surface,uv).rgb;
  float clouds=smoothstep(.2,1.,tex.b),bump=max(tex.r,clouds);
  vec3 albedo=mix(linearRGB(texture(dayMap,uv).rgb),vec3(1.),2.*clouds);
  float rough=mix(.25,.38,max(tex.g,step(.01,clouds)));
  vec3 perturbed=normalize(n-vec3(dFdx(bump),dFdy(bump),0.)*.16);
  vec3 halfV=normalize(v+sun);
  float spec=.04*pow(max(dot(perturbed,halfV),0.),2./pow(rough,4.))*8.;
  vec3 lit=(albedo/3.141593+spec)*2.*max(dot(perturbed,sun),0.);
  vec3 c=mix(linearRGB(texture(nightMap,uv).rgb),lit,smoothstep(-.25,.5,o));
  c=mix(c,air,glow*f*f)*1.05;
  color=vec4(srgb(clamp(c*(2.51*c+.03)/(c*(2.43*c+.59)+.14),0.,1.)),1.);
}
