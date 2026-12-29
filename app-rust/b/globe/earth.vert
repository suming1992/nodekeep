#version 300 es
precision highp float;
uniform vec4 camera;
uniform vec4 scene;
uniform vec2 pan;
uniform float radius;
out vec2 uv;
out vec3 normal;
out vec3 view;
const float PI=3.14159265359;
void main(){
  int cell=gl_VertexID/6,i=gl_VertexID%6;
  vec2 grid=vec2(cell%384,cell/384)+vec2((i==1||i==2||i==4)?1:0,(i==2||i==4||i==5)?1:0);
  float lng=(grid.x/384.-.5)*2.*PI,lat=(grid.y/192.-.5)*PI;
  float r=lng+camera.x, c=cos(lat),s=sin(lat),a=sin(camera.y),b=cos(camera.y);
  normal=vec3(c*sin(r),s*b-c*cos(r)*a,s*a+c*cos(r)*b);
  vec3 flatPos=vec3(lng*2./PI+4.*scene.w,lat*2./PI,0.);
  vec3 p=mix(normal*radius,flatPos,camera.w);
  uv=vec2(.5+(lng+scene.y)/(2.*PI),.5-lat/PI);
  p.xy+=pan*camera.w;
  p.z-=camera.z;
  view=-p;
  gl_Position=vec4(p.x/scene.x,p.y,-p.z*1.002002-.2002002,-p.z*.249328);
  gl_Position.z*=.249328;
}
