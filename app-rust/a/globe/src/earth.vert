#version 300 es
layout(location=0) in vec3 position;
layout(location=1) in vec3 vertex_color;
uniform vec2 scale;
uniform vec2 center;
uniform float world;
uniform float point_size;
uniform bool planar;
out vec2 uv;
out vec3 direction;
out vec3 color;

void main() {
    const float pi = 3.14159265359;
    float lon = position.x - center.x;
    float lat = position.y;
    float radius = position.z;
    uv = vec2(position.x / (2.0 * pi) + 0.5, 0.5 - lat / pi);
    direction = vec3(sin(position.x) * cos(lat), sin(lat), cos(position.x) * cos(lat));
    color = vertex_color;
    if (planar) {
        gl_Position = vec4(vec2(lon + world, lat - center.y) * (2.0 / pi) * scale,
                           (1.0 - radius) * 0.5, 1.0);
    } else {
        vec3 local = vec3(sin(lon) * cos(lat), sin(lat), cos(lon) * cos(lat)) * radius;
        float c = cos(center.y);
        float s = sin(center.y);
        gl_Position = vec4(vec2(local.x, local.y * c - local.z * s) * scale,
                           -(local.y * s + local.z * c) * 0.5, 1.0);
    }
    gl_PointSize = point_size;
}
