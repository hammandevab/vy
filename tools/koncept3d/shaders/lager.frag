#version 330
uniform sampler2D u_tex;
uniform bool u_has_tex;
uniform vec3 u_tint;
uniform float u_gloss;
uniform bool u_unlit;
uniform bool u_receive;
uniform vec3 u_sun_dir;
uniform vec3 u_sun;
uniform vec3 u_sky;
uniform vec3 u_ground;
uniform vec3 u_eye;
uniform vec3 u_fog;
uniform float u_fog_start;
uniform float u_fog_full;
uniform float u_fog_most;
uniform sampler2D u_shadow;
uniform mat4 u_light;
in vec3 v_world;
in vec3 v_norm;
in vec2 v_uv;
in vec3 v_col;
in float v_depth;
out vec4 f_color;

// Rule 8: the shadow map read at 3 x 3 points and averaged; outside the area, no shadow.
float shadow(vec3 n) {
    vec3 s = (u_light * vec4(v_world + n * 0.035, 1.0)).xyz * 0.5 + 0.5;
    if (s.x < 0.0 || s.y < 0.0 || s.x > 1.0 || s.y > 1.0 || s.z > 1.0 || s.z < 0.0) {
        return 1.0;
    }
    ivec2 size = textureSize(u_shadow, 0);
    ivec2 at = ivec2(floor(s.xy * vec2(size)));
    float lit = 0.0;
    for (int dy = -1; dy <= 1; dy++) {
        for (int dx = -1; dx <= 1; dx++) {
            ivec2 q = clamp(at + ivec2(dx, dy), ivec2(0), size - 1);
            lit += (s.z - 0.0005 <= texelFetch(u_shadow, q, 0).r) ? 1.0 : 0.0;
        }
    }
    return lit / 9.0;
}

void main() {
    vec3 n = normalize(v_norm);
    vec3 base = v_col * u_tint;
    if (u_has_tex) {
        base *= texture(u_tex, v_uv).rgb;
    }
    vec3 c;
    if (u_unlit) {
        c = base;
    } else {
        // Rule 7.
        vec3 l = normalize(u_sun_dir);
        vec3 v = normalize(u_eye - v_world);
        vec3 h = normalize(l + v);
        float nl = dot(n, l);
        float sh = nl > 0.0 ? (u_receive ? shadow(n) : 1.0) : 0.0;
        vec3 ambient = u_sky * (0.5 + 0.5 * n.y) + u_ground * (0.5 - 0.5 * n.y);
        c = base * (ambient + u_sun * max(nl, 0.0) * sh);
        if (nl > 0.0) {
            c += u_sun * u_gloss * pow(max(dot(n, h), 0.0), 8.0 + 120.0 * u_gloss) * sh;
        }
    }
    // Rule 9.
    float t = clamp((v_depth - u_fog_start) / (u_fog_full - u_fog_start), 0.0, 1.0) * u_fog_most;
    c = mix(c, u_fog, t);
    f_color = vec4(clamp(c, 0.0, 1.0), 1.0);
}
