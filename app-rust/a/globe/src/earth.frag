#version 300 es
precision mediump float;
uniform sampler2D earth_day;
uniform sampler2D earth_night;
uniform sampler2D earth_surface;
uniform vec3 sun_direction;
uniform bool simple;
uniform bool dark;
uniform int layer;
in vec2 uv;
in vec3 direction;
in vec3 color;
out vec4 out_color;

void main() {
    if (layer == 2) {
        float edge = distance(gl_PointCoord, vec2(0.5));
        if (edge > 0.5) discard;
        out_color = vec4(mix(color, vec3(0.96), smoothstep(0.33, 0.46, edge)), 1.0);
    } else if (layer == 1) {
        out_color = vec4(color, 1.0);
    } else if (simple) {
        vec4 surface = texture(earth_surface, uv);
        float land = smoothstep(0.02, 0.16, surface.g - surface.b);
        vec3 ocean = dark ? vec3(0.14, 0.20, 0.25) : vec3(0.86, 0.90, 0.94);
        vec3 soil = dark ? vec3(0.55, 0.64, 0.73) : vec3(0.40, 0.47, 0.55);
        out_color = vec4(mix(ocean, soil, land), 1.0);
    } else {
        float day = smoothstep(-0.25, 0.5, dot(normalize(direction), sun_direction));
        vec3 sunlit = texture(earth_day, uv).rgb;
        vec3 night = max(texture(earth_night, uv).rgb, sunlit * 0.06);
        out_color = vec4(mix(night, sunlit, day), 1.0);
    }
}
