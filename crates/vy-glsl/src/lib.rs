//! The programs of the 3D layer on the GPU (SPEC-D.7.7), as text: the rules
//! of SPEC-D.7 and of the appendices after it as a graphics card runs them.
//! `vy_render`'s `gl3d.rs` puts them together, compiles them and gives them
//! their numbers; its tests hold the numbers in here to `vy_abi::m3`, and
//! `vy-shell`'s GL tests hold the picture to the reference's.
#![no_std]
#![allow(rustdoc::broken_intra_doc_links)]

/// SPEC-L.3.1: a vertex bent by its joints, in each program that draws a
/// model. `u_bend` is the texel of the joints' texture where the model's
/// first joint starts, counted along its rows, or -1 for a model that is
/// not bent. The joints are bytes as floats, the weights bytes
/// over 255; `B` is the sum of the weighted matrices, the position
/// `B · (p, 1)` and the normal `B`'s cofactor matrix times `n`, negated
/// when its determinant is negative and divided by its length.
pub const BEND: &str = r#"
const int JOINT_TEXELS = 768;
uniform int u_bend;
uniform highp sampler2D u_joints;
in vec4 in_joints;
in vec4 in_weights;
void bend(inout vec3 p, inout vec3 n) {
    if (u_bend < 0) {
        return;
    }
    vec4 r0 = vec4(0.0);
    vec4 r1 = vec4(0.0);
    vec4 r2 = vec4(0.0);
    for (int i = 0; i < 4; i++) {
        float w = in_weights[i];
        if (w == 0.0) {
            continue;
        }
        int x = u_bend + 3 * int(in_joints[i] + 0.5);
        r0 += w * texelFetch(u_joints, ivec2(x % JOINT_TEXELS, x / JOINT_TEXELS), 0);
        r1 += w * texelFetch(u_joints, ivec2((x + 1) % JOINT_TEXELS, (x + 1) / JOINT_TEXELS), 0);
        r2 += w * texelFetch(u_joints, ivec2((x + 2) % JOINT_TEXELS, (x + 2) / JOINT_TEXELS), 0);
    }
    vec4 q = vec4(p, 1.0);
    p = vec3(dot(r0, q), dot(r1, q), dot(r2, q));
    vec3 c0 = vec3(r0.x, r1.x, r2.x);
    vec3 c1 = vec3(r0.y, r1.y, r2.y);
    vec3 c2 = vec3(r0.z, r1.z, r2.z);
    vec3 m = n.x * cross(c1, c2) + n.y * cross(c2, c0) + n.z * cross(c0, c1);
    m = dot(c0, cross(c1, c2)) < 0.0 ? -m : m;
    // Divided by its length, first by its largest magnitude so that no
    // square overflows; 0 stays 0 (granskning 0150, fynd 5).
    float big = max(max(abs(m.x), abs(m.y)), abs(m.z));
    n = big > 0.0 ? normalize(m / big) : vec3(0.0);
}
"#;

/// What is drawn in one call (SPEC-L.17.1 says each instance of a `MANY` is
/// a `MESH`; how the GPU draws them is the client's): each instance's
/// matrix, row by row, its normal matrix, column by column, and its tint, six
/// texels of a texture of 32-bit floats. `u_first` is the first of the call's
/// instances there.
pub const INSTANCE: &str = r#"
const int INSTANCE_ROW = 128;
uniform int u_first;
uniform highp sampler2D u_instances;
vec4 instance(int k) {
    int i = u_first + gl_InstanceID;
    return texelFetch(u_instances, ivec2(6 * (i % INSTANCE_ROW) + k, i / INSTANCE_ROW), 0);
}
mat4 instance_model() {
    return transpose(mat4(instance(0), instance(1), instance(2), vec4(0.0, 0.0, 0.0, 1.0)));
}
mat3 instance_normal() {
    vec4 a = instance(3);
    vec4 b = instance(4);
    return mat3(a.xyz, vec3(a.w, b.xy), vec3(b.zw, instance(5).x));
}
"#;

/// SPEC-L.29.1: a `WIND`'s sway of a vertex in the world, `u_wind` its
/// `x`, `z` and `phase` and 1 when the drawn has one, 0 when not; `m` the
/// model's matrix, whose translation is the foot the height is from. No
/// branch and no division by 0: a still wind, a drawn without one and a
/// vertex below its foot move by 0, and nothing on the way is NaN, which
/// a GPU that runs both sides of a branch would carry into the vertex
/// (the web view's SwiftShader drew nothing).
pub const WIND: &str = r#"
uniform vec4 u_wind;
vec4 swayed(mat4 m, vec4 wp) {
    float h = max(wp.y - m[3].y, 0.0) * u_wind.w;
    float a = dot(u_wind.xy, wp.xz) / max(length(u_wind.xy), 1e-20);
    float s = 0.5 + 0.35 * sin(u_wind.z - 0.8 * a)
        + 0.15 * sin(3.0 * u_wind.z - 2.3 * a + 1.7);
    wp.xz += u_wind.xy * (h * s);
    return wp;
}
"#;

pub const VERTEX: &str = r#"
uniform mat4 u_view;
uniform mat4 u_proj;
uniform bool u_linear;
in vec3 in_pos;
in vec3 in_norm;
in vec2 in_uv;
in vec4 in_col;
out vec3 v_world;
out vec3 v_norm;
out vec2 v_uv;
out vec3 v_col;
out float v_alpha;
out float v_depth;
out vec3 v_tint;
void main() {
    vec3 pos = in_pos;
    vec3 nor = in_norm;
    bend(pos, nor);
    mat4 m = instance_model();
    vec4 wp = swayed(m, m * vec4(pos, 1.0));
    vec4 e = u_view * wp;
    v_world = wp.xyz;
    v_norm = instance_normal() * nor;
    v_uv = in_uv;
    v_tint = instance(5).yzw;
    // SPEC-H.3.3: in linear light a vertex's bytes are sRGB.
    vec3 col = in_col.rgb;
    v_col = u_linear
        ? mix(col / 12.92, pow((col + 0.055) / 1.055, vec3(2.4)), step(vec3(0.04045), col))
        : col;
    // SPEC-L.5.3: a made vertex's alpha; a model's buffer has no fourth
    // component, which GL reads as 1.
    v_alpha = in_col.a;
    v_depth = e.z;
    gl_Position = u_proj * e;
}
"#;

pub const FRAGMENT: &str = r#"
uniform bool u_has_tex;
in vec3 v_tint;
uniform float u_gloss;
uniform bool u_unlit;
uniform bool u_receive;
uniform bool u_shadows;
uniform vec3 u_sun_dir;
uniform vec3 u_sun;
uniform vec3 u_sky;
uniform vec3 u_ground;
uniform vec3 u_eye;
uniform vec3 u_fog;
uniform float u_fog_start;
uniform float u_fog_full;
uniform float u_fog_most;
// SPEC-L.13.1: an AIR's base and falloff; a falloff of 0 for none.
uniform float u_air_base;
uniform float u_air_falloff;
uniform float u_offset;
uniform float u_margin;
uniform highp sampler2DShadow u_shadow;
uniform mat4 u_light;
// SPEC-L.25.2: a FAR's shadow map, where the first does not reach, and
// its move along the normal.
uniform bool u_far;
uniform highp sampler2DShadow u_shadow_far;
uniform mat4 u_light_far;
uniform float u_offset_far;
// ABI 1.5 (SPEC appendix H).
uniform bool u_linear;
uniform float u_haze;
uniform int u_lights;
// Those that may reach what is drawn, one bit each: the others add nothing.
uniform int u_reached;
uniform vec3 u_light_at[16];
uniform vec3 u_light_color[16];
uniform float u_light_reach[16];
// 0 a MESH, 1 a GLASS laid over, 2 a GLASS that adds its light.
uniform int u_blend;
uniform float u_opacity;
// SPEC-L.5.3: a SPARKS or TRAIL, whose vertices' alpha stands for the
// opacity.
uniform bool u_vertex_alpha;
// ABI 1.6 (SPEC appendix I): the shadow in corners, sharp images, soft
// shadows and relief.
uniform bool u_has_ao;
uniform sampler2D u_ao;
uniform int u_sharp;
uniform int u_soft;
uniform float u_relief;
// SPEC-L.15: a WATER: its colour and four waves: the way it goes times
// its angle a unit, its height, and how far it has gone, as an angle
// (`scene3d::wave_phase`).
uniform bool u_water;
uniform vec3 u_water_colour;
uniform vec4 u_waves[4];
// SPEC-L.19.1: a MATTER's map and how strongly it glows.
uniform bool u_has_map;
uniform sampler2D u_map;
uniform float u_glow;
// SPEC-L.23.1: the mirror's pass draws only what stands above the water's
// plane; SPEC-L.23.2: the picture's WATER reads the mirror's image, moved
// by the waves `u_ripple` times the scale, in a window of `u_mirror_size`.
uniform bool u_clip;
uniform float u_clip_y;
uniform bool u_has_mirror;
uniform sampler2D u_mirror;
uniform float u_ripple;
uniform ivec2 u_mirror_size;
// SPEC-L.3.2: the drawn is a BEND.
uniform bool u_turned;
// SPEC-L.27.1: a SHEER's amount, 0 for none.
uniform float u_sheer;
// SPEC-L.11.1: a RIM's strength (0 for none) and width.
uniform float u_rim;
uniform float u_rim_width;
// ABI 1.9 (SPEC-L.7.1, SPEC-L.7.2): the layer drawn as a drawing; tones
// only for what is not glass.
uniform int u_bands;
uniform float u_toon_soft;
uniform vec3 u_toon_shadow;
uniform float u_toon_flat;
in vec3 v_world;
in vec3 v_norm;
in vec2 v_uv;
in vec3 v_col;
in float v_alpha;
in float v_depth;
out vec4 f_color;

// SPEC-L.7.1: light x in 0-1 in u_bands tones, and the gloss all or none.
float toned(float x) {
    float k = float(u_bands);
    float hh = u_toon_soft * k;
    float u = k * clamp(x, 0.0, 1.0) + 0.5;
    float j = floor(u);
    float f = u - j;
    float w = hh > 0.0 ? clamp((f - 1.0 + hh) / hh, 0.0, 1.0) : 0.0;
    return min(1.0, (j + w) / k);
}
float hard(float shine) {
    return shine >= 0.5 ? 1.0 : 0.0;
}

// SPEC-D.7.5: the share of the 3 x 3 texels round the point, moved along
// its normal, that are not nearer the sun than it less the margin; outside
// the map, lit. With `u_soft` k (SPEC-I.3.4) the (2k + 1)^2 round it,
// weighed by (k + 1 - |i|)(k + 1 - |j|).
// SPEC-L.25.2: the share lit in `map`, or -1 outside it.
//
// The texture compares and blends the four texels round where it is read,
// so that two texels along each side, with the weights `a` and `b`, are one
// reading at `b / (a + b)` between them: k + 1 readings a side, not 2k + 1.
float lit_in(highp sampler2DShadow map, mat4 light, float offset, vec3 n) {
    vec3 s = (light * vec4(v_world + n * offset, 1.0)).xyz * 0.5 + 0.5;
    if (any(lessThan(s, vec3(0.0))) || any(greaterThan(s, vec3(1.0)))) {
        return -1.0;
    }
    vec2 size = vec2(textureSize(map, 0));
    vec2 at = floor(s.xy * size) + 0.5;
    float z = s.z - u_margin;
    if (u_soft == 0) {
        vec4 q = vec4(at - 0.5, at + 1.0) / size.xyxy;
        return (4.0 * textureLod(map, vec3(q.xy, z), 0.0)
            + 2.0 * textureLod(map, vec3(q.zy, z), 0.0)
            + 2.0 * textureLod(map, vec3(q.xw, z), 0.0)
            + textureLod(map, vec3(q.zw, z), 0.0)) / 9.0;
    }
    if (u_soft == 2) {
        // The same nine readings as below, whose places and weights are known.
        vec2 one = 1.0 / size;
        vec3 x = (at.x + vec3(-2.0 + 2.0 / 3.0, 0.4, 2.0)) * one.x;
        vec3 y = (at.y + vec3(-2.0 + 2.0 / 3.0, 0.4, 2.0)) * one.y;
        vec3 k = vec3(3.0, 5.0, 1.0);
        vec3 a = vec3(textureLod(map, vec3(x.x, y.x, z), 0.0), textureLod(map, vec3(x.y, y.x, z), 0.0), textureLod(map, vec3(x.z, y.x, z), 0.0));
        vec3 b = vec3(textureLod(map, vec3(x.x, y.y, z), 0.0), textureLod(map, vec3(x.y, y.y, z), 0.0), textureLod(map, vec3(x.z, y.y, z), 0.0));
        vec3 c = vec3(textureLod(map, vec3(x.x, y.z, z), 0.0), textureLod(map, vec3(x.y, y.z, z), 0.0), textureLod(map, vec3(x.z, y.z, z), 0.0));
        return dot(k, vec3(dot(k, a), dot(k, b), dot(k, c))) / 81.0;
    }
    // Where along a side each reading is, and its weight.
    vec2 taps[5];
    for (int j = 0; j <= u_soft; j++) {
        int i = 2 * j - u_soft;
        float a = float(u_soft + 1 - abs(i));
        float b = j < u_soft ? float(u_soft + 1 - abs(i + 1)) : 0.0;
        taps[j] = vec2(float(i) + b / (a + b), a + b);
    }
    float lit = 0.0;
    for (int y = 0; y <= u_soft; y++) {
        for (int x = 0; x <= u_soft; x++) {
            vec2 q = (at + vec2(taps[x].x, taps[y].x)) / size;
            lit += taps[x].y * taps[y].y * textureLod(map, vec3(q, z), 0.0);
        }
    }
    float side = float((u_soft + 1) * (u_soft + 1));
    return lit / (side * side);
}

// SPEC-L.31: the share of the sun a CLOUDS lets through at p: p along
// the sun onto y = 0, in the image's widths, read repeated and bilinearly
// in its own size; u_cloud its scale, x, z and strength.
uniform bool u_has_clouds;
uniform sampler2D u_clouds;
uniform vec4 u_cloud;
float clouds(vec3 p) {
    if (!u_has_clouds) {
        return 1.0;
    }
    float ly = max(u_sun_dir.y, 0.0625);
    vec2 uv = (p.xz - u_sun_dir.xz * (p.y / ly)) / u_cloud.x + u_cloud.yz;
    vec3 c = textureLod(u_clouds, uv, 0.0).rgb;
    return 1.0 - u_cloud.w * (1.0 - (c.r + c.g + c.b) / 3.0);
}

// The first map where it reaches, a FAR's where it does not, else lit.
float shadow(vec3 n) {
    float near = lit_in(u_shadow, u_light, u_offset, n);
    if (near >= 0.0) {
        return near;
    }
    if (u_far) {
        float far = lit_in(u_shadow_far, u_light_far, u_offset_far, n);
        if (far >= 0.0) {
            return far;
        }
    }
    return 1.0;
}

// SPEC-D.7.3: the level of detail the image is read at; before a
// `discard`, where every fragment of the quad runs the derivatives.
float lod = 0.0;

// SPEC-I.3.5: read along the way the image is drawn out, up to u_sharp
// times, at the level of detail of the longer derivative over the reads.
vec4 sharp(vec2 uv, vec2 dx, vec2 dy) {
    float side = float(textureSize(u_tex, 0).x);
    float rx = length(dx) * side;
    float ry = length(dy) * side;
    float big = max(rx, ry);
    float small = min(rx, ry);
    int k = 1;
    if (big > 0.0) {
        k = small > 0.0 ? int(clamp(ceil(big / small), 1.0, float(u_sharp))) : u_sharp;
    }
    lod = big > 0.0 ? log2(big / float(k)) : 0.0;
    vec2 along = rx >= ry ? dx : dy;
    vec4 sum = vec4(0.0);
    for (int j = 0; j < 16; j++) {
        if (j >= k) {
            break;
        }
        float f = (float(j) + 0.5) / float(k) - 0.5;
        sum += textureLod(u_tex, uv + f * along, lod);
    }
    return sum / float(k);
}

// SPEC-I.3.6: how the height in the image's alpha rises along u and v in
// size `l`.
vec2 slope_at(vec2 uv, float l) {
    float w = float(textureSize(u_tex, int(l)).x);
    float st = 1.0 / w;
    return vec2(
        textureLod(u_tex, uv + vec2(st, 0.0), l).a - textureLod(u_tex, uv - vec2(st, 0.0), l).a,
        textureLod(u_tex, uv + vec2(0.0, st), l).a - textureLod(u_tex, uv - vec2(0.0, st), l).a
    ) * w / 2.0;
}

// The slope at the level of detail of SPEC-D.7.3, two sizes blended.
vec2 slope(vec2 uv, vec2 dx, vec2 dy) {
    float side = float(textureSize(u_tex, 0).x);
    float top = floor(log2(side) + 0.5);
    float rho = max(length(dx), length(dy)) * side;
    float lam = rho > 0.0 ? clamp(log2(rho), 0.0, top) : 0.0;
    float l0 = floor(lam);
    vec2 s0 = slope_at(uv, l0);
    vec2 s1 = l0 < top ? slope_at(uv, l0 + 1.0) : s0;
    return mix(s0, s1, lam - l0);
}

void main() {
    // The derivatives first, where every fragment of the quad runs them.
    vec2 uvx = dFdx(v_uv);
    vec2 uvy = dFdy(v_uv);
    vec3 px = dFdx(v_world);
    vec3 py = dFdy(v_world);
    vec3 base = v_col * v_tint;
    float alpha = u_vertex_alpha ? v_alpha : u_opacity;
    float image_alpha = 1.0;
    if (u_has_tex) {
        // In linear light the texture is sRGB: decoded before it is
        // filtered (SPEC-H.3.3).
        vec4 texel;
        if (u_sharp >= 2) {
            texel = sharp(v_uv, uvx, uvy);
        } else {
            texel = texture(u_tex, v_uv);
            lod = level(uvx, uvy);
        }
        base *= texel.rgb;
        alpha *= texel.a;
        image_alpha = texel.a;
    }
    // SPEC-L.19.1: a MATTER's map, read where the image is: its red the
    // gloss, its blue the glow.
    vec4 mapv = u_has_map ? texture(u_map, v_uv) : vec4(1.0, 0.0, 0.0, 0.0);
    // SPEC-L.21.1: where the image's alpha is below a CUT's edge no sample
    // gets the colour or the depth; after every derivative, and before the
    // light, which most of a tree's fragments are without.
    if (u_cut && image_alpha < edge_at(lod)) {
        discard;
    }
    if (u_clip && v_world.y < u_clip_y) {
        discard;
    }
    float gloss = u_gloss * mapv.r;
    vec3 v = normalize(u_eye - v_world);
    vec3 c;
    if (u_unlit) {
        c = base;
    } else {
        // SPEC-D.7.4, with the relief's normal (SPEC-I.3.6) but for the
        // shadow's offset.
        vec3 geo = normalize(v_norm);
        // SPEC-L.3.2: a BEND is lit on the side the eye sees.
        if (u_turned) {
            geo -= 2.0 * min(dot(geo, v), 0.0) * v;
        }
        vec3 n = geo;
        if (u_relief > 0.0 && u_has_tex) {
            vec2 s = slope(v_uv, uvx, uvy);
            vec3 r1 = cross(py, geo);
            vec3 r2 = cross(geo, px);
            float det = dot(px, r1);
            if (det != 0.0) {
                vec3 gu = (uvx.x * r1 + uvy.x * r2) / det;
                vec3 gv = (uvx.y * r1 + uvy.y * r2) / det;
                vec3 bent = geo - u_relief * (s.x * gu + s.y * gv);
                n = length(bent) > 0.0 ? normalize(bent) : bent;
            }
        }
        vec3 l = u_sun_dir;
        vec3 h = normalize(l + v);
        float nl = dot(n, l);
        float sh = nl > 0.0
            ? (u_receive ? (u_shadows ? shadow(geo) : 1.0) * clouds(v_world) : 1.0)
            : 0.0;
        // SPEC-L.15.2, SPEC-L.15.3: a WATER's colour, from the waves' normal in
        // the world, and nothing of what another surface's is made of.
        if (u_water) {
            vec2 g = vec2(0.0);
            for (int i = 0; i < 4; i++) {
                vec4 w = u_waves[i];
                if (w.z > 0.0) {
                    g += w.z * cos(dot(w.xy, v_world.xz) - w.w) * w.xy;
                }
            }
            vec3 wn = normalize(vec3(-g.x, 1.0, -g.y));
            float wnv = dot(wn, v);
            vec3 r = 2.0 * wnv * wn - v;
            float f = 0.02 + 0.98 * pow(1.0 - max(wnv, 0.0), 5.0);
            float glint = 8.0 * sh * pow(max(dot(r, u_sun_dir), 0.0), 256.0);
            vec3 mirror = u_sky * (0.5 + 0.5 * r.y) + u_ground * (0.5 - 0.5 * r.y);
            if (u_has_mirror) {
                // The pixel counted from the top, as the rules count it,
                // and the texel of the mirror's image GL keeps it in.
                ivec2 last = u_mirror_size - 1;
                int qx = clamp(int(floor(gl_FragCoord.x + u_ripple * wn.x)), 0, last.x);
                int qy = clamp(int(floor(float(u_mirror_size.y) - gl_FragCoord.y + u_ripple * wn.z)), 0, last.y);
                vec4 m = texelFetch(u_mirror, ivec2(qx, last.y - qy), 0);
                mirror = m.rgb + (1.0 - m.a) * mirror;
            }
            vec3 body = u_water_colour * (0.5 * (u_sky + u_ground) + u_sun * sh * max(u_sun_dir.y, 0.0));
            c = body * (1.0 - f) + f * mirror + u_sun * glint;
        } else {
            // SPEC-I.3.3: the shadow in corners darkens a MESH's light from the
            // sky and the ground, and its sky in what shines.
            float corner = (u_has_ao && u_blend == 0) ? texelFetch(u_ao, ivec2(gl_FragCoord.xy), 0).r : 1.0;
            bool drawing = u_blend == 0;
            bool tone = drawing && u_bands > 0;
            float flat_ = drawing ? u_toon_flat : 0.0;
            vec3 ambient = (u_sky * (0.5 + 0.5 * (1.0 - flat_) * n.y)
                + u_ground * (0.5 - 0.5 * (1.0 - flat_) * n.y)) * corner;
            float sunlit = tone ? toned(max(nl, 0.0) * sh) : max(nl, 0.0) * sh;
            vec3 shade_side = tone ? u_toon_shadow + (1.0 - u_toon_shadow) * sunlit : vec3(1.0);
            // SPEC-L.19.2: a MATTER's metal: less colour lit, the gloss in it.
            float metal = u_has_map ? mapv.g : 0.0;
            vec3 lit_base = base * (1.0 - metal);
            vec3 shine_rgb = vec3(1.0 - metal) + metal * base;
            c = lit_base * (ambient * shade_side + u_sun * sunlit);
            float exponent = 8.0 + 120.0 * gloss;
            if (sh > 0.0) {
                float shine = pow(max(dot(n, h), 0.0), exponent);
                c += u_sun * shine_rgb * (gloss * (tone ? hard(shine) : shine) * sh);
            }
            // SPEC-H.3.1: the point lights.
            for (int i = 0; i < u_lights; i++) {
                if ((u_reached >> i & 1) == 0) {
                    continue;
                }
                vec3 to = u_light_at[i] - v_world;
                float d = dot(to, to);
                if (d >= u_light_reach[i] * u_light_reach[i]) {
                    continue;
                }
                d = sqrt(d);
                float q = d / u_light_reach[i];
                float near = max(1.0 - q * q * q * q, 0.0);
                float w = near * near / (1.0 + d * d);
                if (w > 0.0 && d > 0.0) {
                    vec3 li = to / d;
                    float nli = dot(n, li);
                    if (nli > 0.0) {
                        vec3 hi = normalize(li + v);
                        float shine = pow(max(dot(n, hi), 0.0), exponent);
                        if (tone) {
                            nli = toned(nli);
                            shine = hard(shine);
                        }
                        c += u_light_color[i] * w * (lit_base * nli + shine_rgb * (gloss * shine));
                    }
                }
            }
            // SPEC-L.27.1: the sun through the back, its shadow read with the
            // point moved against the normal.
            if (u_sheer > 0.0) {
                float back = max(-dot(n, u_sun_dir), 0.0);
                if (back > 0.0) {
                    float through = u_receive
                        ? (u_shadows ? shadow(-geo) : 1.0) * clouds(v_world)
                        : 1.0;
                    c += u_sun * (u_sheer * through * back) * base;
                }
            }
            // SPEC-L.11.1: the edge in the sun's backlight.
            if (u_rim > 0.0) {
                float r = clamp((u_rim_width - abs(dot(n, v))) / u_rim_width, 0.0, 1.0);
                c += u_sun * (u_rim * r * r * max(-dot(v, u_sun_dir), 0.0));
            }
            // SPEC-H.3.3: the sky in what shines.
            if (u_linear) {
                float nv = dot(n, v);
                vec3 r = 2.0 * nv * n - v;
                float f = 0.04 + max(gloss - 0.04, 0.0) * pow(1.0 - max(nv, 0.0), 5.0);
                c += shine_rgb * (gloss * f * corner) * (u_sky * (0.5 + 0.5 * r.y) + u_ground * (0.5 - 0.5 * r.y));
            }
            // SPEC-L.19.1: what the map's blue says glows, in its own colour.
            c += base * (u_glow * mapv.b);
        }
    }
    // SPEC-D.7.6, and SPEC-H.3.3's haze towards the sun.
    float t = clamp((v_depth - u_fog_start) / (u_fog_full - u_fog_start), 0.0, 1.0) * u_fog_most;
    if (u_air_falloff > 0.0) {
        t *= exp(-max(v_world.y - u_air_base, 0.0) / u_air_falloff);
    }
    vec3 fog = u_fog;
    if (u_linear) {
        fog += u_sun * u_haze * pow(max(-dot(v, u_sun_dir), 0.0), 8.0);
    }
    if (u_blend != 2) {
        c += (fog - c) * t;
    }
    // SPEC-D.7.6 holds the colour to 0-1, and in linear light to 0-65504,
    // the most a half float holds (SPEC-H.3.3); a GLASS lays that colour
    // (SPEC-H.3.2), premultiplied: times its alpha.
    c = clamp(c, 0.0, u_linear ? 65504.0 : 1.0);
    if (u_blend == 0) {
        f_color = vec4(c, 1.0);
    } else if (u_blend == 1) {
        f_color = vec4(c * alpha, alpha);
    } else {
        f_color = vec4(c * alpha * (1.0 - t), 0.0);
    }
}
"#;

/// SPEC-L.21.1: a CUT's edges, one a size of its image (`Holes`), and
/// which holds where the image is read at a level of detail; before the
/// fragment programs that make its holes by them.
pub const HOLES: &str = r#"
uniform sampler2D u_tex;
uniform bool u_cut;
uniform vec4 u_edges[3];
float edge_in(int l) {
    return u_edges[l / 4][l % 4];
}
float edge_at(float lam) {
    lam = clamp(lam, 0.0, 10.0);
    int l = int(lam);
    return mix(edge_in(l), edge_in(min(l + 1, 10)), lam - float(l));
}
// SPEC-D.7.3: the level of detail of these derivatives.
float level(vec2 dx, vec2 dy) {
    float rho = max(length(dx), length(dy)) * float(textureSize(u_tex, 0).x);
    return rho > 0.0 ? log2(rho) : 0.0;
}
"#;

pub const SHADOW_VERTEX: &str = r#"
uniform mat4 u_light;
in vec3 in_pos;
in vec2 in_uv;
out vec2 v_uv;
void main() {
    vec3 pos = in_pos;
    vec3 nor = vec3(0.0);
    bend(pos, nor);
    v_uv = in_uv;
    mat4 m = instance_model();
    gl_Position = u_light * swayed(m, m * vec4(pos, 1.0));
}
"#;

/// How many corners [`ROOM_VERTEX`] takes.
pub const ROOM_CORNERS: usize = 48;

/// A polygon in a shadow map, as far from the sun as the map goes: triangles
/// from its first corner.
pub const ROOM_VERTEX: &str = r#"
uniform vec3 u_at[48];
void main() {
    int c = gl_VertexID % 3;
    gl_Position = vec4(u_at[c == 0 ? 0 : gl_VertexID / 3 + c].xy, 1.0, 1.0);
}
"#;

/// Nothing but the depth: what has no holes. A card does this faster than
/// what may throw a pixel away.
pub const SHADOW_FRAGMENT: &str = r#"
void main() {
}
"#;

/// SPEC-L.21.2: a CUT's holes in the map, the alpha read bilinearly in the
/// image's own size.
pub const SHADOW_CUT_FRAGMENT: &str = r#"
uniform sampler2D u_tex;
uniform float u_cut;
in vec2 v_uv;
void main() {
    if (textureLod(u_tex, v_uv, 0.0).a < u_cut) {
        discard;
    }
}
"#;

/// SPEC-I.3.1: the pass before the layer, a lit MESH's depth `e.z` and its
/// normal in the eye, turned towards the eye, at each pixel's centre.
pub const DEPTHS_VERTEX: &str = r#"
uniform mat4 u_view;
uniform mat4 u_proj;
in vec3 in_pos;
in vec3 in_norm;
in vec2 in_uv;
out vec3 v_norm;
out vec3 v_eye;
out vec2 v_uv;
void main() {
    vec3 pos = in_pos;
    vec3 nor = in_norm;
    bend(pos, nor);
    mat4 m = instance_model();
    vec4 wp = swayed(m, m * vec4(pos, 1.0));
    vec4 e = u_view * wp;
    v_norm = instance_normal() * nor;
    v_eye = e.xyz;
    v_uv = in_uv;
    gl_Position = u_proj * e;
}
"#;

pub const DEPTHS_FRAGMENT: &str = r#"
uniform mat4 u_view;
// SPEC-L.17.2: kept as a depth below 0.
uniform bool u_unlined;
// Of a WATER the depth is kept below nothing, to be told by ([`SEEN`]).
uniform bool u_wet;
in vec3 v_norm;
in vec3 v_eye;
in vec2 v_uv;
layout(location = 0) out vec4 f_color;
layout(location = 1) out float f_deep;
void main() {
    // SPEC-L.21.2: a CUT's holes; the derivatives first.
    float lod = level(dFdx(v_uv), dFdy(v_uv));
    if (u_cut && texture(u_tex, v_uv).a < edge_at(lod)) {
        discard;
    }
    vec3 w = length(v_norm) > 0.0 ? normalize(v_norm) : vec3(0.0);
    vec3 n = mat3(u_view) * w;
    n = length(n) > 0.0 ? normalize(n) : vec3(0.0);
    if (dot(n, v_eye) > 0.0) {
        n = -n;
    }
    f_color = vec4(n, u_unlined ? -v_eye.z : v_eye.z);
    f_deep = u_wet ? -abs(v_eye.z) : abs(v_eye.z);
}
"#;

/// The pass's surface at pixel `p` counted from the top: the normal and
/// the depth, 0 for none. The depth is in a picture of its own too, a
/// quarter as large, for who asks for no normal: a card reads it four
/// times as fast, and the shadow in corners asks 33 times a pixel.
pub const SURFACE: &str = r#"
uniform sampler2D u_depths;
uniform highp sampler2D u_deep;
float deep(ivec2 p) {
    return abs(texelFetch(u_deep, ivec2(p.x, textureSize(u_deep, 0).y - 1 - p.y), 0).r);
}
vec4 kept(ivec2 p) {
    ivec2 size = textureSize(u_depths, 0);
    return texelFetch(u_depths, ivec2(p.x, size.y - 1 - p.y), 0);
}
vec4 surface(ivec2 p) {
    vec4 d = kept(p);
    return vec4(d.xyz, abs(d.w));
}
// SPEC-L.17.2: the surface has no lines of its own.
bool unlined(ivec2 p) {
    return kept(p).w < 0.0;
}
"#;

/// SPEC-L.7.3: the edges of the pass before the layer, 1 on an edge and
/// 0 elsewhere. A neighbour outside the window is not looked at.
pub const EDGES: &str = r#"
uniform ivec2 u_size;
uniform float u_edge;
uniform bool u_creases;
uniform float u_cos;
out vec4 f_color;
vec3 unit(vec3 n) {
    return length(n) > 0.0 ? normalize(n) : vec3(0.0);
}
void main() {
    ivec2 p = here(u_size);
    vec4 d = surface(p);
    float on = 0.0;
    if (d.w > 0.0 && !unlined(p)) {
        vec3 n = unit(d.xyz);
        ivec2 next[4] = ivec2[4](ivec2(-1, 0), ivec2(1, 0), ivec2(0, -1), ivec2(0, 1));
        for (int i = 0; i < 4; i++) {
            ivec2 q = p + next[i];
            if (q.x < 0 || q.y < 0 || q.x >= u_size.x || q.y >= u_size.y) {
                continue;
            }
            vec4 e = surface(q);
            // Along a plane 1/z is straight in the window: where the surface
            // through the pixel on the other side and this one goes on to is
            // no edge. Without a surface there this is an edge already.
            float w = 0.0;
            ivec2 o = p - next[i];
            if (o.x >= 0 && o.y >= 0 && o.x < u_size.x && o.y < u_size.y) {
                w = min(1.0 / d.w, 2.0 / d.w - 1.0 / surface(o).w);
            }
            bool jump = e.w <= 0.0 || e.w * w > 1.0 + u_edge;
            bool fold = u_creases && e.w >= d.w * (1.0 - u_edge)
                && dot(n, unit(e.xyz)) < u_cos;
            if (jump || fold) {
                on = 1.0;
            }
        }
    }
    // Not that it is one but how near: 1 over its depth (SPEC-L.7.4).
    f_color = vec4(on > 0.0 ? 1.0 / d.w : 0.0, 0.0, 0.0, 1.0);
}
"#;

/// SPEC-L.7.4: the lines into the layer, each at its own depth.
pub const INK: &str = r#"
uniform sampler2D u_ink;
uniform vec3 u_ink_rgb;
// What the exposure and the shafts will make of it is taken out beforehand:
// a line that nothing covers is its ink.
uniform sampler2D u_shafts;
uniform vec3 u_shaft;
uniform float u_exposure;
// The far and near of SPEC-D.7.2's depth: a + b / z.
uniform vec2 u_depth;
out vec4 f_color;
void main() {
    ivec2 p = here(textureSize(u_ink, 0));
    float inv = at(u_ink, p).r;
    if (inv <= 0.0) {
        discard;
    }
    vec3 ink = u_ink_rgb - u_shaft * at(u_shafts, p).r;
    f_color = vec4(u_exposure > 0.0 ? ink / u_exposure : vec3(0.0), 1.0);
    gl_FragDepth = clamp(0.5 * (u_depth.x + u_depth.y * inv) + 0.5, 0.0, 1.0);
}
"#;

/// SPEC-L.7.3: the edges widened along the rows or the columns: a pixel
/// is on when one from `u_b` before it to `u_a` after it is, as near as
/// the nearest of them.
pub const WIDEN: &str = r#"
uniform sampler2D u_src;
uniform ivec2 u_size;
uniform ivec2 u_step;
uniform int u_a;
uniform int u_b;
out vec4 f_color;
void main() {
    ivec2 p = here(u_size);
    float on = 0.0;
    for (int k = -u_b; k <= u_a; k++) {
        ivec2 q = p + k * u_step;
        if (q.x < 0 || q.y < 0 || q.x >= u_size.x || q.y >= u_size.y) {
            continue;
        }
        on = max(on, at(u_src, q).r);
    }
    f_color = vec4(on, 0.0, 0.0, 1.0);
}
"#;

/// SPEC-I.3.2: the shadow in corners of a pixel, before it is smoothed.
pub const OCCLUSION: &str = r#"
uniform ivec2 u_size;
uniform float u_scale;
uniform float u_focal;
uniform vec2 u_centre;
uniform float u_near;
uniform float u_radius;
uniform float u_strength;
out vec4 f_color;
const int TURNS[16] = int[16](0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5);
void main() {
    ivec2 p = here(u_size);
    vec4 d = surface(p);
    if (d.w <= 0.0) {
        f_color = vec4(1.0);
        return;
    }
    float z = d.w;
    vec3 n = d.xyz;
    // Near the eye in its own scale (SPEC-I.3.2).
    float r = min(u_radius, z / 4.0);
    vec3 at = vec3(((float(p.x) + 0.5) / u_scale - u_centre.x) * z / u_focal,
        (u_centre.y - (float(p.y) + 0.5) / u_scale) * z / u_focal, z);
    vec3 axis = abs(n.y) < 0.9 ? vec3(0.0, 1.0, 0.0) : vec3(1.0, 0.0, 0.0);
    vec3 across = cross(axis, n);
    vec3 t = length(across) > 0.0 ? normalize(across) : vec3(0.0);
    vec3 b = cross(n, t);
    float phi = 6.2831853 * float(TURNS[4 * (p.y % 4) + (p.x % 4)]) / 16.0;
    vec3 t2 = t * cos(phi) + b * sin(phi);
    vec3 b2 = cross(n, t2);
    int hidden = 0;
    for (int i = 0; i < 16; i++) {
        float q = (float(i) + 0.5) / 16.0;
        float a = 2.399963 * float(i);
        float kk = (float((5 * i) % 16) + 0.5) / 16.0;
        float l = 0.1 + 0.9 * kk * kk;
        vec3 k = vec3(sqrt(q) * cos(a) * l, sqrt(q) * sin(a) * l, sqrt(1.0 - q) * l);
        vec3 s = at + r * (k.x * t2 + k.y * b2 + k.z * n);
        if (s.z < u_near) {
            continue;
        }
        float x = u_scale * (u_centre.x + u_focal * s.x / s.z);
        float y = u_scale * (u_centre.y - u_focal * s.y / s.z);
        if (!(x >= 0.0 && y >= 0.0 && x < float(u_size.x) && y < float(u_size.y))) {
            continue;
        }
        float zz = deep(ivec2(floor(x), floor(y)));
        if (zz > 0.0 && s.z - zz > r / 50.0 && z - zz < r) {
            hidden++;
        }
    }
    f_color = vec4(1.0 - u_strength * float(hidden) / 16.0, 0.0, 0.0, 1.0);
}
"#;

/// SPEC-I.3.3: the shadow in corners smoothed over the 4 x 4 pixels from
/// one before to two after, of about the same depth.
pub const SMOOTH: &str = r#"
uniform sampler2D u_raw;
uniform ivec2 u_size;
out vec4 f_color;
void main() {
    ivec2 p = here(u_size);
    float z = deep(p);
    if (z <= 0.0) {
        f_color = vec4(1.0);
        return;
    }
    float sum = 0.0;
    float count = 0.0;
    for (int j = -1; j <= 2; j++) {
        for (int i = -1; i <= 2; i++) {
            ivec2 q = p + ivec2(i, j);
            if (q.x < 0 || q.y < 0 || q.x >= u_size.x || q.y >= u_size.y) {
                continue;
            }
            float zz = deep(q);
            if (zz > 0.0 && abs(zz - z) <= z / 16.0) {
                sum += at(u_raw, q).r;
                count += 1.0;
            }
        }
    }
    f_color = vec4(sum / max(count, 1.0), 0.0, 0.0, 1.0);
}
"#;

/// SPEC-I.3.7: the sun's shafts of a pixel, before the exposure, `shafts`
/// and the sun's colour.
pub const SHAFTS: &str = r#"
uniform ivec2 u_size;
uniform float u_scale;
uniform float u_focal;
uniform vec2 u_centre;
uniform vec3 u_l;
uniform vec2 u_q;
out vec4 f_color;
float shine(ivec2 p) {
    if (deep(p) > 0.0) {
        return 0.0;
    }
    vec3 v = normalize(vec3(((float(p.x) + 0.5) / u_scale - u_centre.x) / u_focal,
        (u_centre.y - (float(p.y) + 0.5) / u_scale) / u_focal, 1.0));
    return pow(max(dot(v, u_l), 0.0), 128.0);
}
void main() {
    ivec2 p = here(u_size);
    vec2 c = vec2(p) + 0.5;
    float sum = 0.0;
    float w = 1.0;
    for (int i = 0; i < 32; i++) {
        vec2 s = c + (u_q - c) * (float(i) / 40.0);
        if (s.x >= 0.0 && s.y >= 0.0 && s.x < float(u_size.x) && s.y < float(u_size.y)) {
            sum += w * shine(ivec2(floor(s)));
        }
        w *= 0.96;
    }
    f_color = vec4(sum / 32.0, 0.0, 0.0, 1.0);
}
"#;

/// SPEC-I.3.8: the finished picture sharpened against the four pixels
/// next to each, a neighbour outside the window the nearest in it.
pub const SHARPEN: &str = r#"
uniform sampler2D u_src;
uniform ivec2 u_size;
uniform float u_sharpen;
out vec4 f_color;
void main() {
    ivec2 p = here(u_size);
    vec3 s = at(u_src, p);
    vec3 m = (at(u_src, p - ivec2(1, 0)) + at(u_src, p + ivec2(1, 0))
        + at(u_src, p - ivec2(0, 1)) + at(u_src, p + ivec2(0, 1))) / 4.0;
    f_color = vec4(clamp(s + u_sharpen * (s - m), 0.0, 1.0), 1.0);
}
"#;

/// A triangle over the whole target, for the passes after the layer in
/// linear light (SPEC-H.3.4, SPEC-H.3.5).
pub const POST_VERTEX: &str = r#"
void main() {
    vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
    gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}
"#;

/// The rows of a texture counted down from its top, as the reference counts
/// them (the framebuffers count up). `frame` reads the picture itself: what
/// blending took past a half float, infinite or not a number, is read as
/// the most SPEC-H.3.3 allows. The glow's sizes, in full floats, are read
/// as they are (granskning 0081, fynd 4).
pub const IMAGE_ROWS: &str = r#"
vec3 at(sampler2D t, ivec2 p) {
    ivec2 size = textureSize(t, 0);
    p = clamp(p, ivec2(0), size - 1);
    return texelFetch(t, ivec2(p.x, size.y - 1 - p.y), 0).rgb;
}
vec3 frame(sampler2D t, ivec2 p) {
    vec3 v = at(t, p);
    return mix(min(v, vec3(65504.0)), vec3(65504.0), isnan(v));
}
ivec2 here(ivec2 size) {
    ivec2 p = ivec2(gl_FragCoord.xy);
    return ivec2(p.x, size.y - 1 - p.y);
}
"#;

/// SPEC-H.3.4: a size of the glow, half the one before; the first from
/// the pixels times the exposure, less what does not glow.
pub const DOWN: &str = r#"
uniform sampler2D u_src;
uniform sampler2D u_shafts;
uniform vec3 u_shaft;
uniform ivec2 u_size;
uniform bool u_first;
uniform float u_exposure;
uniform float u_from;
out vec4 f_color;
void main() {
    ivec2 p = here(u_size);
    vec3 sum = vec3(0.0);
    for (int dy = 0; dy <= 1; dy++) {
        for (int dx = 0; dx <= 1; dx++) {
            vec3 v;
            if (u_first) {
                ivec2 q = 2 * p + ivec2(dx, dy);
                // SPEC-I.3.7: the shafts are in the pixel before the glow.
                vec3 lit = frame(u_src, q) * u_exposure + u_shaft * at(u_shafts, q).r;
                v = max(lit - u_from, 0.0);
            } else {
                v = at(u_src, 2 * p + ivec2(dx, dy));
            }
            sum += v;
        }
    }
    f_color = vec4(sum / 4.0, 1.0);
}
"#;

/// SPEC-H.3.4: (1, 4, 6, 4, 1) / 16 along the rows or the columns.
pub const BLUR: &str = r#"
uniform sampler2D u_src;
uniform ivec2 u_size;
uniform ivec2 u_step;
out vec4 f_color;
void main() {
    ivec2 p = here(u_size);
    vec3 c = (at(u_src, p - 2 * u_step) + at(u_src, p + 2 * u_step)) * (1.0 / 16.0)
        + (at(u_src, p - u_step) + at(u_src, p + u_step)) * (4.0 / 16.0)
        + at(u_src, p) * (6.0 / 16.0);
    f_color = vec4(c, 1.0);
}
"#;

/// SPEC-H.3.3 to SPEC-H.3.5: the pixel times the exposure, the glow's five
/// sizes read bilinearly and added, the curve and sRGB.
pub const COMPOSITE: &str = r#"
uniform sampler2D u_hdr;
uniform sampler2D u_level[5];
uniform sampler2D u_shafts;
uniform vec3 u_shaft;
uniform ivec2 u_size;
uniform float u_exposure;
uniform float u_bloom;
// SPEC-I.3.8: the picture's colour, before it is sharpened.
uniform bool u_grade;
uniform float u_saturation;
uniform float u_contrast;
uniform float u_warmth;
uniform float u_vignette;
out vec4 f_color;
vec3 level(sampler2D t, ivec2 p, float scale) {
    ivec2 size = textureSize(t, 0);
    vec2 q = clamp((vec2(p) + 0.5) / scale - 0.5, vec2(0.0), vec2(size - 1));
    ivec2 i = ivec2(floor(q));
    vec2 a = q - vec2(i);
    vec3 top = mix(at(t, i), at(t, i + ivec2(1, 0)), a.x);
    vec3 bottom = mix(at(t, i + ivec2(0, 1)), at(t, i + ivec2(1, 1)), a.x);
    return mix(top, bottom, a.y);
}
void main() {
    ivec2 p = here(u_size);
    vec3 q = frame(u_hdr, p) * u_exposure + u_shaft * at(u_shafts, p).r;
    if (u_bloom > 0.0) {
        vec3 g = level(u_level[0], p, 2.0) + level(u_level[1], p, 4.0)
            + level(u_level[2], p, 8.0) + level(u_level[3], p, 16.0)
            + level(u_level[4], p, 32.0);
        q += u_bloom * g / 5.0;
    }
    vec3 x = max(q, 0.0);
    vec3 y = clamp(x * (2.51 * x + 0.03) / (x * (2.43 * x + 0.59) + 0.14), 0.0, 1.0);
    if (u_grade) {
        y.r *= 1.0 + 0.1 * u_warmth;
        y.b *= 1.0 - 0.1 * u_warmth;
        float lum = dot(y, vec3(0.2126, 0.7152, 0.0722));
        y = clamp(lum + u_saturation * (y - lum), 0.0, 1.0);
    }
    vec3 s = mix(12.92 * y, 1.055 * pow(y, vec3(1.0 / 2.4)) - 0.055, step(vec3(0.0031308), y));
    if (u_grade) {
        vec2 half_size = vec2(u_size) / 2.0;
        vec2 d = vec2(p) + 0.5 - half_size;
        s = (0.5 + u_contrast * (s - 0.5)) * (1.0 - u_vignette * dot(d, d) / dot(half_size, half_size));
    }
    f_color = vec4(s, 1.0);
}
"#;

/// SPEC-L.9.1 and SPEC-L.9.2: what the passes of a FOCUS share: the pixel
/// before the glow (the exposure and the shafts, as DOWN and
/// COMPOSITE make it), how soft a pixel is, and four channels read as
/// `at` reads three.
pub const FOCUS_COMMON: &str = r#"
uniform sampler2D u_src;
uniform sampler2D u_shafts;
uniform vec3 u_shaft;
uniform float u_exposure;
uniform vec4 u_focus;
uniform float u_far;
vec3 lit(ivec2 q) {
    return frame(u_src, q) * u_exposure + u_shaft * at(u_shafts, q).r;
}
float soft(ivec2 q) {
    float z = deep(q);
    float d = z > 0.0 ? z : u_far;
    return u_focus.w * clamp((abs(d - u_focus.x) - u_focus.y) / u_focus.z, 0.0, 1.0);
}
vec4 at4(sampler2D t, ivec2 p) {
    ivec2 size = textureSize(t, 0);
    p = clamp(p, ivec2(0), size - 1);
    return texelFetch(t, ivec2(p.x, size.y - 1 - p.y), 0);
}
"#;

/// SPEC-L.9.2: the first size of the soft part, from the pixels: each
/// point the mean of four, of the colour times how soft and of how soft,
/// an index outside replaced by the last.
pub const FOCUS_FIRST: &str = r#"
uniform ivec2 u_size;
out vec4 f_color;
void main() {
    ivec2 p = here(u_size);
    ivec2 last = textureSize(u_src, 0) - 1;
    vec4 sum = vec4(0.0);
    for (int dy = 0; dy <= 1; dy++) {
        for (int dx = 0; dx <= 1; dx++) {
            ivec2 q = min(2 * p + ivec2(dx, dy), last);
            float t = soft(q);
            sum += vec4(lit(q) * t, t);
        }
    }
    f_color = sum / 4.0;
}
"#;

/// SPEC-L.9.2: a size of the soft part from the one before it.
pub const FOCUS_DOWN: &str = r#"
uniform sampler2D u_level;
uniform ivec2 u_size;
out vec4 f_color;
void main() {
    ivec2 p = here(u_size);
    f_color = (at4(u_level, 2 * p) + at4(u_level, 2 * p + ivec2(1, 0))
        + at4(u_level, 2 * p + ivec2(0, 1)) + at4(u_level, 2 * p + ivec2(1, 1))) / 4.0;
}
"#;

/// SPEC-L.9.2: the last size blurred with (1, 4, 6, 4, 1) / 16 along the
/// rows or the columns, all four channels.
pub const FOCUS_BLUR: &str = r#"
uniform sampler2D u_level;
uniform ivec2 u_size;
uniform ivec2 u_step;
out vec4 f_color;
void main() {
    ivec2 p = here(u_size);
    f_color = (at4(u_level, p - 2 * u_step) + at4(u_level, p + 2 * u_step)) * (1.0 / 16.0)
        + (at4(u_level, p - u_step) + at4(u_level, p + u_step)) * (4.0 / 16.0)
        + at4(u_level, p) * (6.0 / 16.0);
}
"#;

/// SPEC-L.9.3: the pixel moved by how soft it is towards the soft part,
/// read bilinearly, where its weight is over 0.
pub const FOCUS_APPLY: &str = r#"
uniform sampler2D u_level;
uniform ivec2 u_size;
uniform float u_div;
out vec4 f_color;
void main() {
    ivec2 p = here(u_size);
    ivec2 size = textureSize(u_level, 0);
    vec2 q = clamp((vec2(p) + 0.5) / u_div - 0.5, vec2(0.0), vec2(size - 1));
    ivec2 i = ivec2(floor(q));
    vec2 a = q - vec2(i);
    vec4 top = mix(at4(u_level, i), at4(u_level, i + ivec2(1, 0)), a.x);
    vec4 bottom = mix(at4(u_level, i + ivec2(0, 1)), at4(u_level, i + ivec2(1, 1)), a.x);
    vec4 r = mix(top, bottom, a.y);
    vec3 c = lit(p);
    float t = soft(p);
    f_color = vec4(r.w > 0.0 ? c + t * (r.rgb / r.w - c) : c, 1.0);
}
"#;

/// The list's 2D part on the GPU: each of its shapes a quad, in the window's
/// pixels (`gl.rs`).
pub const FLAT_VERTEX: &str = r#"
layout(location = 0) in ivec4 a_quad;
layout(location = 1) in vec4 a_shape;
layout(location = 2) in vec2 a_extra;
layout(location = 3) in vec4 a_color;
layout(location = 4) in uvec2 a_misc;
uniform vec2 u_size;
flat out vec4 v_shape;
flat out vec2 v_extra;
flat out vec4 v_color;
flat out ivec2 v_misc;
void main() {
    vec2 corner = vec2(float(gl_VertexID & 1), float(gl_VertexID >> 1));
    vec2 q = mix(vec2(a_quad.xy), vec2(a_quad.zw), corner);
    gl_Position = vec4(q.x / u_size.x * 2.0 - 1.0, 1.0 - q.y / u_size.y * 2.0, 0.0, 1.0);
    v_shape = a_shape;
    v_extra = a_extra;
    v_color = a_color;
    v_misc = ivec2(a_misc);
}
"#;

/// What of a shape covers a pixel, and its colour.
pub const FLAT_FRAGMENT: &str = r#"
uniform sampler2D u_atlas;
uniform sampler2D u_paths;
uniform highp sampler2D u_clips;
uniform sampler2D u_image;
uniform highp isampler2D u_edges;
uniform float u_height;
flat in vec4 v_shape;
flat in vec2 v_extra;
flat in vec4 v_color;
flat in ivec2 v_misc;
out vec4 o_color;

float rrect(vec2 p, vec4 r, float rad) {
    vec2 c = (r.xy + r.zw) * 0.5;
    vec2 h = (r.zw - r.xy) * 0.5;
    vec2 q = abs(p - c) - h + rad;
    float d = length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - rad;
    return clamp(0.5 - d, 0.0, 1.0);
}

float area(vec2 p, vec4 r) {
    vec2 a = clamp(min(p + 0.5, r.zw) - max(p - 0.5, r.xy), 0.0, 1.0);
    return a.x * a.y;
}

float clipped(vec2 p, int k) {
    float cov = 1.0;
    for (int i = 0; i < 40; i++) {
        if (k <= 0) {
            break;
        }
        ivec2 at = ivec2((k % 1024) * 2, k / 1024);
        vec4 r = texelFetch(u_clips, at, 0);
        vec4 e = texelFetch(u_clips, at + ivec2(1, 0), 0);
        if (e.z < 0.5) {
            cov *= (p.x >= r.x && p.x < r.z && p.y >= r.y && p.y < r.w) ? 1.0 : 0.0;
        } else if (e.z < 1.5) {
            cov *= rrect(p, r, e.x);
        } else {
            cov = 0.0;
        }
        k = int(e.y);
    }
    return cov;
}

// The coverage, 0 to 255, of pixel `px` by the polygon whose `count`
// edges start at `first` in the edge table: `fill::coverage` in
// `fill.rs`, statement for statement. An edge is (x at its first
// sub-row in 16.16, its step a sub-row, first sub-row, last sub-row).
// MAX_EDGES and EDGES_PER_ROW are defined ahead of this source from the
// constants the table is built with.
int fill(ivec2 px, int first, int count) {
    ivec4 e[MAX_EDGES];
    for (int i = 0; i < MAX_EDGES; i++) {
        if (i >= count) {
            break;
        }
        int at = first + i;
        e[i] = texelFetch(u_edges, ivec2(at % EDGES_PER_ROW, at / EDGES_PER_ROW), 0);
    }
    int alpha = 0;
    for (int k = 0; k < 4; k++) {
        int sy = px.y * 4 + k;
        int start = 2147483647;
        int stop = -2147483647;
        for (int i = 0; i < MAX_EDGES; i++) {
            if (i >= count) {
                break;
            }
            if (e[i].z <= sy && sy <= e[i].w) {
                int x = (e[i].x + e[i].y * (sy - e[i].z) + 32768) >> 16;
                start = min(start, x);
                stop = max(stop, x);
            }
        }
        if (stop <= start) {
            continue;
        }
        int whole = 64 - (((sy & 3) + 1) >> 2);
        int fb = start & 3;
        int fe = stop & 3;
        int first_px = start >> 2;
        int last_px = stop >> 2;
        if (first_px == last_px) {
            if (px.x == first_px) {
                alpha += (fe - fb) * 16;
            }
        } else if (px.x == first_px) {
            alpha += fb == 0 ? whole : (4 - fb) * 16;
        } else if (px.x > first_px && px.x < last_px) {
            alpha += whole;
        } else if (px.x == last_px) {
            alpha += fe * 16;
        }
    }
    return clamp(alpha, 0, 255);
}

void main() {
    vec2 p = vec2(gl_FragCoord.x, u_height - gl_FragCoord.y);
    ivec2 px = ivec2(floor(p));
    vec4 c = v_color;
    // The reference's premultiplied uniform colour: (c × a × 255 + 0.5),
    // truncated.
    vec4 pm = vec4(floor(c.rgb * c.a * 255.0 + 0.5) / 255.0, c.a);
    int kind = v_misc.x;
    vec4 o;
    if (kind == 0) {
        o = pm * area(p, v_shape);
    } else if (kind == 1) {
        o = pm * rrect(p, v_shape, v_extra.x);
    } else if (kind == 2) {
        // The reference's tint, in its integers: alpha = (g × a + 127) / 255,
        // each channel (c × alpha + 127) / 255.
        int g = int(texelFetch(u_atlas, ivec2(v_shape.xy) + px - ivec2(v_extra.xy), 0).r * 255.0 + 0.5);
        ivec4 c8 = ivec4(c * 255.0 + 0.5);
        int a = (g * c8.a + 127) / 255;
        ivec3 ch = (c8.rgb * a + 127) / 255;
        o = vec4(vec3(ch), float(a)) / 255.0;
    } else if (kind == 3) {
        ivec2 sz = textureSize(u_image, 0);
        int sx = clamp(int(floor((p.x - v_shape.x) / v_shape.z)), 0, sz.x - 1);
        int sy = clamp(int(floor((p.y - v_shape.y) / v_shape.w)), 0, sz.y - 1);
        ivec4 t = ivec4(texelFetch(u_image, ivec2(sx, sy), 0) * 255.0 + 0.5);
        o = vec4(vec3((t.rgb * t.a + 127) / 255), float(t.a)) / 255.0;
    } else if (kind == 4) {
        float g = texelFetch(u_paths, ivec2(v_shape.xy) + px - ivec2(v_extra.xy), 0).r;
        o = pm * g;
    } else if (kind == 6) {
        // SPEC-D.3.2 in the integers the CPU has: the column is a quotient
        // that goes up by `step` a pixel from the quad's first, the row
        // likewise; from the other end when mirrored. Unsigned, as the
        // numerator passes 2^31.
        int at = int(v_shape.x);
        ivec4 across = texelFetch(u_edges, ivec2(at % EDGES_PER_ROW, at / EDGES_PER_ROW), 0);
        at += 1;
        ivec4 down = texelFetch(u_edges, ivec2(at % EDGES_PER_ROW, at / EDGES_PER_ROW), 0);
        at += 1;
        ivec4 from = texelFetch(u_edges, ivec2(at % EDGES_PER_ROW, at / EDGES_PER_ROW), 0);
        int flags = int(v_extra.x);
        int sx = across.x + int((uint(across.y) + uint(px.x - from.x) * uint(across.w)) / uint(across.z));
        int sy = down.x + int((uint(down.y) + uint(px.y - from.y) * uint(down.w)) / uint(down.z));
        if ((flags & 1) != 0) {
            sx = (across.w >> 4) - 1 - sx;
        }
        if ((flags & 2) != 0) {
            sy = (down.w >> 4) - 1 - sy;
        }
        ivec4 t = ivec4(texelFetch(u_image, from.zw + ivec2(sx, sy), 0) * 255.0 + 0.5);
        o = vec4(vec3((t.rgb * t.a + 127) / 255), float(t.a)) / 255.0;
    } else if (kind == 7) {
        // SPEC-L.35.4 in the CPU's integers.
        ivec4 t = ivec4(texelFetch(u_image, px - ivec2(v_shape.xy), 0) * 255.0 + 0.5);
        ivec4 c8 = ivec4(c * 255.0 + 0.5);
        ivec3 k = (c8.rgb * c8.a + 127) / 255;
        o = vec4(vec3((t.rgb * k + 127) / 255), float((t.a * c8.a + 127) / 255)) / 255.0;
    } else {
        o = pm * (float(fill(px, int(v_shape.x), int(v_shape.y))) / 255.0);
    }
    o_color = o * clipped(p, v_misc.y);
}
"#;

/// A picture laid on the window, pixel for pixel.
pub const BLIT_VERTEX: &str = r#"
uniform vec4 u_rect;
uniform vec2 u_size;
void main() {
    vec2 corner = vec2(float(gl_VertexID & 1), float(gl_VertexID >> 1));
    vec2 q = mix(u_rect.xy, u_rect.zw, corner);
    gl_Position = vec4(q.x / u_size.x * 2.0 - 1.0, 1.0 - q.y / u_size.y * 2.0, 0.0, 1.0);
}
"#;

/// See [`BLIT_VERTEX`].
pub const BLIT_FRAGMENT: &str = r#"
uniform sampler2D u_tex;
uniform vec2 u_origin;
uniform float u_height;
uniform int u_flip;
out vec4 o_color;
void main() {
    vec2 p = vec2(gl_FragCoord.x, u_height - gl_FragCoord.y);
    ivec2 t = ivec2(floor(p - u_origin));
    if (u_flip == 1) {
        t.y = textureSize(u_tex, 0).y - 1 - t.y;
    }
    o_color = texelFetch(u_tex, t, 0);
}
"#;

/// [`evened`] as a pass over the finished picture, after `gl3d`'s
/// `IMAGE_ROWS`.
pub const EVEN: &str = r#"
uniform sampler2D u_src;
uniform ivec2 u_size;
out vec4 f_color;
ivec3 bytes(ivec2 p) {
    return ivec3(at(u_src, p) * 255.0 + 0.5);
}
int light(ivec2 p) {
    ivec3 c = bytes(p);
    return 77 * c.r + 150 * c.g + 29 * c.b;
}
void main() {
    ivec2 p = here(u_size);
    ivec3 own = bytes(p);
    f_color = vec4(vec3(own) / 255.0, 1.0);
    int m = 77 * own.r + 150 * own.g + 29 * own.b;
    int north = light(p + ivec2(0, -1));
    int south = light(p + ivec2(0, 1));
    int west = light(p + ivec2(-1, 0));
    int east = light(p + ivec2(1, 0));
    int high = max(m, max(max(north, south), max(west, east)));
    int low = min(m, min(min(north, south), min(west, east)));
    if (high - low < max(3200, high / 8)) {
        return;
    }
    int nw = light(p + ivec2(-1, -1));
    int ne = light(p + ivec2(1, -1));
    int sw = light(p + ivec2(-1, 1));
    int se = light(p + ivec2(1, 1));
    int along_rows = abs(nw + sw - 2 * west) + 2 * abs(north + south - 2 * m)
        + abs(ne + se - 2 * east);
    int along_columns = abs(nw + ne - 2 * north) + 2 * abs(west + east - 2 * m)
        + abs(sw + se - 2 * south);
    bool row = along_rows >= along_columns;
    ivec2 across = row ? ivec2(0, 1) : ivec2(1, 0);
    ivec2 along = row ? ivec2(1, 0) : ivec2(0, 1);
    ivec2 sides = row ? ivec2(north, south) : ivec2(west, east);
    int most = max(abs(sides.x - m), abs(sides.y - m));
    int much = 0;
    int size = 1;
    ivec2 other = p;
    for (int s = 0; s < 2; s++) {
        int q = s == 0 ? sides.x : sides.y;
        ivec2 to = s == 0 ? -across : across;
        int differs = abs(q - m);
        if (differs == 0 || 2 * differs < most) {
            continue;
        }
        ivec2 far = ivec2(12);
        for (int w = 0; w < 2; w++) {
            ivec2 way = w == 0 ? -along : along;
            for (int k = 1; k <= 12; k++) {
                ivec2 r = p + k * way;
                if (2 * abs(light(r) - m) >= differs || 2 * abs(light(r + to) - q) >= differs) {
                    if (w == 0) {
                        far.x = k;
                    } else {
                        far.y = k;
                    }
                    break;
                }
            }
        }
        ivec2 near = p + (far.x <= far.y ? -far.x : far.y) * along;
        ivec3 there = 2 * ivec3(light(near), light(near + to), light(near - to));
        bvec3 less = lessThan(there, ivec3(m + q));
        if (less.x == (m < q) || less.y == (m < q) || less.z != (m < q)) {
            continue;
        }
        int pixels = far.x + far.y - 1;
        int part = pixels + 1 - 2 * min(far.x, far.y);
        if (part * size > much * pixels) {
            much = part;
            size = pixels;
            other = p + to;
        }
    }
    if (much == 0) {
        return;
    }
    // Rounded down for what is below 0 too, as the reference's.
    ivec3 more = (bytes(other) - own) * much + size;
    ivec3 whole = more / (2 * size);
    whole -= ivec3(lessThan(more, whole * (2 * size)));
    f_color = vec4(vec3(own + whole) / 255.0, 1.0);
}
"#;

/// How many pixels a side of what [`SEEN`] finds is.
pub const SEEN_CELL: i32 = 8;

/// Where a WATER is the nearest there is in the pass before the layer, a texel
/// for each [`SEEN_CELL`] pixels a side.
pub const SEEN: &str = r#"
uniform highp sampler2D u_seen;
out vec4 f_color;
void main() {
    ivec2 last = textureSize(u_seen, 0) - 1;
    f_color = vec4(0.0);
    for (int k = 0; k < 64; k++) {
        ivec2 q = min(ivec2(gl_FragCoord.xy) * 8 + ivec2(k % 8, k / 8), last);
        if (texelFetch(u_seen, q, 0).r < 0.0) {
            f_color = vec4(1.0);
        }
    }
}
"#;

/// As deep as a picture goes, all over it.
pub const DEEPEST_VERTEX: &str = r#"
void main() {
    vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
    gl_Position = vec4(p * 2.0 - 1.0, 1.0, 1.0);
}
"#;

/// Where [`SEEN`] found anything no more than `u_reach` texels away, for each
/// `u_cell` pixels; nothing is drawn elsewhere.
pub const NEAR_SEEN: &str = r#"
uniform sampler2D u_seen;
uniform int u_cell;
uniform int u_reach;
out vec4 f_color;
void main() {
    ivec2 at = ivec2(gl_FragCoord.xy) / u_cell;
    ivec2 last = textureSize(u_seen, 0) - 1;
    float most = 0.0;
    for (int y = -u_reach; y <= u_reach; y++) {
        for (int x = -u_reach; x <= u_reach; x++) {
            most = max(most, texelFetch(u_seen, clamp(at + ivec2(x, y), ivec2(0), last), 0).r);
        }
    }
    if (most == 0.0) {
        discard;
    }
    f_color = vec4(1.0);
}
"#;
