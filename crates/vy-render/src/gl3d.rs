//! The 3D layer on the GPU (SPEC-D.7.7): the rules of SPEC-D.7 in two
//! shader programs, drawn into the page's framebuffer before the list's 2D
//! part is drawn over it. The reference in [`crate::scene3d`] decides what
//! is drawn: [`crate::scene3d::layer`] which meshes there are, and
//! [`crate::scene3d::charge`] how many of them fit in the frame's budget;
//! this module draws those, and nothing else.
//!
//! - The sun's shadow map is 2048 x 2048 32-bit depth, drawn from the
//!   meshes that cast, with both sides of every triangle, when something
//!   casts and something receives (SPEC-D.7.5).
//! - The frame is drawn 4 x multisampled with a depth buffer, both sides of
//!   every triangle, and resolved into the page (SPEC-D.7.2).
//! - Images and their smaller sizes are made as the reference makes them
//!   ([`crate::scene3d::Mips`]) and sampled trilinearly, repeated
//!   (SPEC-D.7.3).
//! - Light, the shadow map's 3 x 3 look-up and fog are SPEC-D.7.4–D.7.6, as
//!   the facit's shaders have them (`tools/koncept3d/shaders`), with the
//!   offset and margin of the reference.
//!
//! - A `BEND` (ABI 1.9) is bent in the vertex programs, the shadow map's
//!   and the pass before the layer's too: its joints' matrices are a row of
//!   a texture of 32-bit floats, three texels a joint, and its model's
//!   buffers have its joints and weights (SPEC-L.3.1).
//!
//! What the GPU does not draw as the reference does (the edges of a
//! triangle, a sample's colour rounded before the resolve, depth in 24 or
//! 32 bits) is within SPEC-11.3.3's tolerance; `vy-shell`'s GL tests hold
//! the GPU to it.

use std::collections::HashMap;

use vy_abi::m3;

use crate::gl::GlError;
use crate::gles;
use crate::scene3d::{self, Layer, Sun};
use crate::ImageCache;

const SIDE: i32 = m3::SHADOW_MAP_SIDE as i32;

/// Page frames a model or an image may go undrawn before its buffers are
/// let go. The frames are every page frame the window draws, with a layer
/// or without (granskning 0037, fynd 2).
const TTL_FRAMES: u64 = 600;

/// The attributes of every program that draws a model, in the order of
/// the locations its buffers have.
const ATTRIBUTES: [&str; 13] = [
    "in_pos",
    "in_norm",
    "in_uv",
    "in_col",
    "in_joints",
    "in_weights",
    "in_m0",
    "in_m1",
    "in_m2",
    "in_n0",
    "in_n1",
    "in_n2",
    "in_tint",
];

/// SPEC-L.3.1: a vertex bent by its joints, in each program that draws a
/// model. `u_bend` is the texel of the joints' texture where the model's
/// first joint starts, counted along its rows, or -1 for a model that is
/// not bent. The joints are bytes as floats, the weights bytes
/// over 255; `B` is the sum of the weighted matrices, the position
/// `B · (p, 1)` and the normal `B`'s cofactor matrix times `n`, negated
/// when its determinant is negative and divided by its length.
const BEND: &str = r#"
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

/// The instances of a `MANY` drawn in one call (SPEC-L.17.1 says each is
/// a `MESH`; how the GPU draws them is the client's): each instance's
/// matrix, row by row, its normal matrix, column by column, and its tint,
/// from a buffer read once an instance. A program that draws a model
/// reads them in place of `u_model`, `u_normal` and `u_tint` when
/// `u_instanced`.
const INSTANCE: &str = r#"
uniform bool u_instanced;
in vec4 in_m0;
in vec4 in_m1;
in vec4 in_m2;
in vec3 in_n0;
in vec3 in_n1;
in vec3 in_n2;
in vec3 in_tint;
mat4 instance_model(mat4 single) {
    return u_instanced
        ? transpose(mat4(in_m0, in_m1, in_m2, vec4(0.0, 0.0, 0.0, 1.0)))
        : single;
}
mat3 instance_normal(mat3 single) {
    return u_instanced ? mat3(in_n0, in_n1, in_n2) : single;
}
"#;

/// SPEC-L.29.1: a `WIND`'s sway of a vertex in the world, `u_wind` its
/// `x`, `z` and `phase` and 1 when the drawn has one, 0 when not; `m` the
/// model's matrix, whose translation is the foot the height is from. No
/// branch and no division by 0: a still wind, a drawn without one and a
/// vertex below its foot move by 0, and nothing on the way is NaN, which
/// a GPU that runs both sides of a branch would carry into the vertex
/// (the web view's SwiftShader drew nothing).
const WIND: &str = r#"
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

/// Floats of an instance in the instances' buffer: three rows of the
/// matrix, three columns of the normal matrix and the tint.
const INSTANCE_FLOATS: usize = 12 + 9 + 3;
/// The location of the first instance attribute, after [`ATTRIBUTES`]'s
/// own six.
const INSTANCE_AT: u32 = 6;

/// Texels a row of the joints' texture has: three for each of 256 joints
/// (SPEC-L.2.1). The joints of a frame's `BEND` lie one after the other
/// along the rows, so the texture has at most the 256 rows that the 65 536
/// joints of a list fill (SPEC-L.2.3), 3 MiB (granskning 0150, fynd 4).
const JOINT_TEXELS: i32 = 3 * m3::MAX_JOINTS as i32;
/// The most rows of the joints' texture.
const JOINT_ROWS: i32 = 3 * m3::MAX_LIST_JOINTS as i32 / JOINT_TEXELS;
/// The texture unit the joints' texture is read from.
const JOINTS_UNIT: i32 = 3;
/// SPEC-L.7.4: the unit a TOON's lines are read from when they are laid
/// into the layer, one of their own beside those of the layer's program.
const INK_UNIT: u32 = 8;
/// The texture unit of a MATTER's map in the layer's program (SPEC-L.19.1).
const MAP_UNIT: u32 = 4;
/// The texture unit of a MIRROR's image in the layer's program
/// (SPEC-L.23.2).
const MIRROR_UNIT: u32 = 5;
/// The texture unit of a FAR's shadow map in the layer's program
/// (SPEC-L.25.2).
const FAR_UNIT: u32 = 6;
/// The texture unit of a CLOUDS's image in the layer's program
/// (SPEC-L.31.2); the finishing passes, other programs, read the lines
/// there.
const CLOUDS_UNIT: u32 = 7;

const VERTEX: &str = r#"
uniform mat4 u_model;
uniform mat3 u_normal;
uniform vec3 u_tint;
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
    mat4 m = instance_model(u_model);
    vec4 wp = swayed(m, m * vec4(pos, 1.0));
    vec4 e = u_view * wp;
    v_world = wp.xyz;
    v_norm = instance_normal(u_normal) * nor;
    v_uv = in_uv;
    v_tint = u_instanced ? in_tint : u_tint;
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

const FRAGMENT: &str = r#"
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
        if (nl > 0.0) {
            float shine = pow(max(dot(n, h), 0.0), exponent);
            c += u_sun * shine_rgb * (gloss * (tone ? hard(shine) : shine) * sh);
        }
        // SPEC-H.3.1: the point lights.
        for (int i = 0; i < u_lights; i++) {
            vec3 to = u_light_at[i] - v_world;
            float d = length(to);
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
        // SPEC-L.15.2, SPEC-L.15.3: a WATER's colour instead, from the
        // waves' normal in the world.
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
    // SPEC-L.21.1: where the image's alpha is below a CUT's edge no sample
    // gets the colour or the depth; last, after every derivative.
    if (u_cut && image_alpha < edge_at(lod)) {
        discard;
    }
    if (u_clip && v_world.y < u_clip_y) {
        discard;
    }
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
const HOLES: &str = r#"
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

const SHADOW_VERTEX: &str = r#"
uniform mat4 u_model;
uniform mat4 u_light;
in vec3 in_pos;
in vec2 in_uv;
out vec2 v_uv;
void main() {
    vec3 pos = in_pos;
    vec3 nor = vec3(0.0);
    bend(pos, nor);
    v_uv = in_uv;
    mat4 m = instance_model(u_model);
    gl_Position = u_light * swayed(m, m * vec4(pos, 1.0));
}
"#;

/// Nothing but the depth: what has no holes. A card does this faster than
/// what may throw a pixel away.
const SHADOW_FRAGMENT: &str = r#"
void main() {
}
"#;

/// SPEC-L.21.2: a CUT's holes in the map, the alpha read bilinearly in the
/// image's own size.
const SHADOW_CUT_FRAGMENT: &str = r#"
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
const DEPTHS_VERTEX: &str = r#"
uniform mat4 u_model;
uniform mat3 u_normal;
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
    mat4 m = instance_model(u_model);
    vec4 wp = swayed(m, m * vec4(pos, 1.0));
    vec4 e = u_view * wp;
    v_norm = instance_normal(u_normal) * nor;
    v_eye = e.xyz;
    v_uv = in_uv;
    gl_Position = u_proj * e;
}
"#;

const DEPTHS_FRAGMENT: &str = r#"
uniform mat4 u_view;
// SPEC-L.17.2: kept as a depth below 0.
uniform bool u_unlined;
in vec3 v_norm;
in vec3 v_eye;
in vec2 v_uv;
out vec4 f_color;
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
}
"#;

/// The pass's surface at pixel `p` counted from the top: the normal and
/// the depth, 0 for none.
const SURFACE: &str = r#"
uniform sampler2D u_depths;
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
const EDGES: &str = r#"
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
const INK: &str = r#"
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
const WIDEN: &str = r#"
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
const OCCLUSION: &str = r#"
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
        float zz = surface(ivec2(floor(x), floor(y))).w;
        if (zz > 0.0 && s.z - zz > r / 50.0 && z - zz < r) {
            hidden++;
        }
    }
    f_color = vec4(1.0 - u_strength * float(hidden) / 16.0, 0.0, 0.0, 1.0);
}
"#;

/// SPEC-I.3.3: the shadow in corners smoothed over the 4 x 4 pixels from
/// one before to two after, of about the same depth.
const SMOOTH: &str = r#"
uniform sampler2D u_raw;
uniform ivec2 u_size;
out vec4 f_color;
void main() {
    ivec2 p = here(u_size);
    float z = surface(p).w;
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
            float zz = surface(q).w;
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
const SHAFTS: &str = r#"
uniform ivec2 u_size;
uniform float u_scale;
uniform float u_focal;
uniform vec2 u_centre;
uniform vec3 u_l;
uniform vec2 u_q;
out vec4 f_color;
float shine(ivec2 p) {
    if (surface(p).w > 0.0) {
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
const SHARPEN: &str = r#"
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
const POST_VERTEX: &str = r#"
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
const IMAGE_ROWS: &str = r#"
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
const DOWN: &str = r#"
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
const BLUR: &str = r#"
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
const COMPOSITE: &str = r#"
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
const FOCUS_COMMON: &str = r#"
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
    float z = surface(q).w;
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
const FOCUS_FIRST: &str = r#"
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
const FOCUS_DOWN: &str = r#"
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
const FOCUS_BLUR: &str = r#"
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
const FOCUS_APPLY: &str = r#"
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

/// A texture with a framebuffer that draws into it.
struct Target {
    tex: gles::Texture,
    fbo: gles::Framebuffer,
    w: i32,
    h: i32,
}

/// What the layer in linear light needs after the frame: the programs of
/// the glow and the curve, the resolved frame and the glow's sizes, each
/// blurred through a second texture of its size.
struct Post {
    down: gles::Program,
    blur: gles::Program,
    composite: gles::Program,
    /// ABI 1.9: the evened edges of a TOON's picture (SPEC-L.7.5), and the
    /// picture before them, in bytes, made the first time a layer has one.
    even: gles::Program,
    bytes: Option<Target>,
    vao: gles::VertexArray,
    /// The frame and its sizes, for a window of `size`.
    size: (u32, u32),
    hdr: Option<Target>,
    levels: Vec<[Target; 2]>,
    /// ABI 1.6: the programs and pictures of SPEC appendix I, made the
    /// first time a layer has them.
    shade: Option<Shading>,
}

/// The programs of SPEC appendix I and their pictures for a window of
/// `size`: the pass before the layer with its depth, the shadow in corners
/// before and after it is smoothed, the shafts, and the finished picture
/// before it is sharpened.
struct Shading {
    depths_program: gles::Program,
    occlusion: gles::Program,
    smooth: gles::Program,
    shafts: gles::Program,
    sharpen: gles::Program,
    /// ABI 1.9: the edges of a TOON's lines and their widening
    /// (SPEC-L.7.3).
    edges: gles::Program,
    widen: gles::Program,
    ink_program: gles::Program,
    /// ABI 1.9: the passes of a FOCUS's soft part (SPEC-L.9.2, SPEC-L.9.3).
    focus_first: gles::Program,
    focus_down: gles::Program,
    focus_blur: gles::Program,
    focus_apply: gles::Program,
    size: (u32, u32),
    depths: Option<(Target, gles::Renderbuffer)>,
    raw: Option<Target>,
    ao: Option<Target>,
    rays: Option<Target>,
    graded: Option<Target>,
    /// The lines: the edges, then widened along the rows into the second
    /// and along the columns back into the first.
    ink: Option<[Target; 2]>,
    /// A FOCUS's sizes of the soft part, each with a second texture to blur
    /// through, and the pixels moved towards it, in full floats.
    soft: Vec<[Target; 2]>,
    focused: Option<Target>,
}

/// How a drawn is drawn: a model's vertex array and its indices, or a
/// stretch of the frame's made vertices (SPEC-L.5.3), drawn in order.
#[derive(Clone, Copy)]
struct Draw {
    vao: gles::VertexArray,
    count: i32,
    /// The first made vertex; `None` for a model's indices.
    first: Option<i32>,
}

impl Draw {
    unsafe fn issue(&self, gl: &dyn gles::Gl) {
        gl.bind_vertex_array(Some(self.vao));
        match self.first {
            None => gl.draw_elements(gles::TRIANGLES, self.count, gles::UNSIGNED_SHORT, 0),
            Some(first) => gl.draw_arrays(gles::TRIANGLES, first, self.count),
        }
    }
}

/// How a drawn is drawn: alone, as the first of a `MANY`'s instances
/// drawn in one call (how many, and the first's place in the instances'
/// buffer), or as one of the rest, drawn with the first.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Lot {
    One,
    Lead(i32, i32),
    Rest,
}

/// The lots of `drawn`: each run of two or more instances of one `MANY`
/// (one op, one model, not bent, not glass or water) is drawn in one
/// call; and the instances' data, [`INSTANCE_FLOATS`] each.
///
/// `deep` says how deep in the picture the far side of each is
/// ([`depths`]): a run's instances lie with the nearest first.
fn lots(drawn: &[scene3d::Drawn], deep: &[f32]) -> (Vec<Lot>, Vec<f32>) {
    let mut lots = vec![Lot::One; drawn.len()];
    let mut data = Vec::new();
    let plain = |d: &scene3d::Drawn| {
        d.made.is_none() && d.joints.is_none() && d.water.is_none() && d.blend.is_none()
    };
    let mut i = 0;
    while i < drawn.len() {
        let mut j = i + 1;
        while j < drawn.len()
            && plain(&drawn[i])
            && plain(&drawn[j])
            && drawn[j].at() == drawn[i].at()
            && matches!((drawn[i].source, drawn[j].source), (Some(a), Some(b)) if std::sync::Arc::ptr_eq(a, b))
        {
            j += 1;
        }
        if j - i >= 2 {
            let base = (data.len() / INSTANCE_FLOATS) as i32;
            let mut near: Vec<usize> = (i..j).collect();
            near.sort_by(|&a, &b| deep[a].total_cmp(&deep[b]));
            for d in near.into_iter().map(|k| &drawn[k]) {
                let m = d.mesh.matrix;
                data.extend_from_slice(&m);
                data.extend_from_slice(&normal_cols(&m));
                data.extend_from_slice(&d.mesh.tint);
            }
            lots[i] = Lot::Lead((j - i) as i32, base);
            for lot in &mut lots[i + 1..j] {
                *lot = Lot::Rest;
            }
        }
        i = j;
    }
    (lots, data)
}

/// How deep along the line of sight `view` has the far side of each drawn:
/// of the ball round its model, where its matrix puts it.
fn depths(drawn: &[scene3d::Drawn], view: &[f32; 12], images: &ImageCache) -> Vec<f32> {
    let deep = |d: &scene3d::Drawn| {
        let rough = d.source.and_then(|_| images.models.rough(d.mesh.model));
        let (mid, r) = rough.and_then(|r| r.ball()).unwrap_or(([0.0; 3], 0.0));
        let m = &d.mesh.matrix;
        let q = scene3d::apply(m, mid);
        // The longest of the matrix's columns: enough to sort by.
        let col = |c: usize| (0..3).map(|k| m[4 * k + c] * m[4 * k + c]).sum::<f32>();
        let size = col(0).max(col(1)).max(col(2)).sqrt();
        scene3d::apply(view, q)[2] + r * size
    };
    drawn.iter().map(deep).collect()
}

/// `order` with what covers what is behind it drawn from the front to the
/// back, so that a pixel is coloured once and not for each thing that
/// stands in it: only what is whole, whose order says nothing, and each
/// side of `split`, where the lines are drawn, for itself. A run goes by
/// its nearest.
fn from_the_front(
    order: &mut [usize],
    split: usize,
    drawn: &[scene3d::Drawn],
    lots: &[Lot],
    deep: &[f32],
) {
    let key = |i: usize| match lots[i] {
        Lot::Lead(n, _) => (i..i + n as usize)
            .map(|k| deep[k])
            .fold(f32::INFINITY, f32::min),
        _ => deep[i],
    };
    let whole = |i: &usize| drawn[*i].blend.is_none() && drawn[*i].water.is_none();
    let (one, other) = order.split_at_mut(split.min(order.len()));
    for part in [one, other] {
        let n = part.iter().take_while(|i| whole(i)).count();
        part[..n].sort_by(|&a, &b| key(a).total_cmp(&key(b)));
    }
}

/// SPEC-L.29.1: `u_wind` for a drawn, its `WIND` or none.
unsafe fn set_wind(
    gl: &dyn gles::Gl,
    at: Option<&gles::UniformLocation>,
    wind: Option<vy_dl::Wind>,
) {
    match wind {
        Some(w) => gl.uniform_4_f32(at, w.x, w.z, w.phase, 1.0),
        None => gl.uniform_4_f32(at, 0.0, 0.0, 0.0, 0.0),
    }
}

/// Draws `draw` `n` times, instance `k` with the data at `base + k` of
/// the instances' buffer `vbo` (SPEC-L.17.1).
unsafe fn issue_instanced(gl: &dyn gles::Gl, draw: &Draw, n: i32, base: i32, vbo: gles::Buffer) {
    gl.bind_vertex_array(Some(draw.vao));
    gl.bind_buffer(gles::ARRAY_BUFFER, Some(vbo));
    let stride = (INSTANCE_FLOATS * 4) as i32;
    let mut at = base * stride;
    for (k, size) in [4, 4, 4, 3, 3, 3, 3].into_iter().enumerate() {
        let loc = INSTANCE_AT + k as u32;
        gl.enable_vertex_attrib_array(loc);
        gl.vertex_attrib_pointer_f32(loc, size, gles::FLOAT, false, stride, at);
        gl.vertex_attrib_divisor(loc, 1);
        at += size * 4;
    }
    gl.draw_elements_instanced(gles::TRIANGLES, draw.count, gles::UNSIGNED_SHORT, 0, n);
    for k in 0..7 {
        let loc = INSTANCE_AT + k;
        gl.vertex_attrib_divisor(loc, 0);
        gl.disable_vertex_attrib_array(loc);
    }
}

/// A model's buffers: its vertices and indices, and with a skin its
/// joints and weights (SPEC-L.2.1).
struct GpuModel {
    vao: gles::VertexArray,
    buffers: Vec<gles::Buffer>,
    count: i32,
    used: u64,
}

/// The multisampled frame, of the page's size: bytes, or in linear light
/// half floats.
struct Msaa {
    fbo: gles::Framebuffer,
    buffers: [gles::Renderbuffer; 2],
    w: u32,
    h: u32,
    hdr: bool,
}

/// The 3D layer's programs, shadow map, frame and buffers, one per GL
/// context; made the first time a frame has a layer.
pub(crate) struct Gl3d {
    program: gles::Program,
    shadow_program: gles::Program,
    /// The same for what a CUT has made holes in (SPEC-L.21.2).
    shadow_cut_program: gles::Program,
    shadow_map: gles::Texture,
    shadow_fbo: gles::Framebuffer,
    msaa: Option<Msaa>,
    /// A MIRROR's image (SPEC-L.23.1): its own 4 x multisampled frame and
    /// the texture it is resolved into, made the first time a layer has
    /// one.
    mirror: Option<(Msaa, Target)>,
    /// The frame it was last drawn in, and the one of `far_map`.
    mirror_used: u64,
    /// A FAR's shadow map and its framebuffer (SPEC-L.25.1), made the
    /// first time a layer has one.
    far_map: Option<(gles::Texture, gles::Framebuffer)>,
    far_used: u64,
    /// By image cache and model id: ids are never given twice in a cache
    /// (SPEC-D.5.1), and every cache has an id of its own.
    models: HashMap<(u64, u32), GpuModel>,
    /// By image cache and resource id, with their smaller sizes, and
    /// whether it is read as sRGB (in linear light, SPEC-H.3.3).
    images: HashMap<(u64, u16, bool), (gles::Texture, u64)>,
    frame: u64,
    /// The `#version` and precision lines, for the programs made later.
    header: String,
    post: Option<Post>,
    /// The joints of a frame's `BEND`, one after the other, made the first
    /// time a frame has one, with the rows it has room for (SPEC-L.3.1).
    joints: Option<(gles::Texture, i32)>,
    /// The instances of the frame's `MANY` drawn in one call each, made
    /// the first time a frame has them.
    instances: Option<gles::Buffer>,
    /// The vertices the client makes of a frame's `SPARKS` and `TRAIL`, a
    /// vertex array and its buffer, made the first time a frame has one
    /// (SPEC-L.5.3).
    made: Option<(gles::VertexArray, gles::Buffer)>,
}

/// Where the program `p` has what `HOLES` declares: `u_cut` and the three
/// of `u_edges`.
unsafe fn holes_at(gl: &dyn gles::Gl, p: gles::Program) -> [Option<gles::UniformLocation>; 4] {
    ["u_cut", "u_edges[0]", "u_edges[1]", "u_edges[2]"].map(|n| gl.get_uniform_location(p, n))
}

/// SPEC-L.21.1: the edges of what is drawn next, or none.
unsafe fn set_holes(
    gl: &dyn gles::Gl,
    at: &[Option<gles::UniformLocation>; 4],
    holes: Option<&scene3d::Holes>,
) {
    gl.uniform_1_i32(at[0].as_ref(), i32::from(holes.is_some()));
    if let Some(h) = holes {
        for (at, e) in at[1..].iter().zip(h.edges.chunks(4)) {
            let e: [f32; 4] = core::array::from_fn(|i| e.get(i).copied().unwrap_or(0.0));
            gl.uniform_4_f32(at.as_ref(), e[0], e[1], e[2], e[3]);
        }
    }
}

unsafe fn compile(
    gl: &dyn gles::Gl,
    header: &str,
    vertex: &str,
    fragment: &str,
    attributes: &[&str],
) -> Result<gles::Program, GlError> {
    let p = gl.create_program().map_err(GlError::Setup)?;
    let mut shaders = Vec::new();
    for (kind, src) in [
        (gles::VERTEX_SHADER, vertex),
        (gles::FRAGMENT_SHADER, fragment),
    ] {
        let sh = gl.create_shader(kind).map_err(GlError::Setup)?;
        gl.shader_source(sh, &format!("{header}{src}"));
        gl.compile_shader(sh);
        if !gl.get_shader_compile_status(sh) {
            return Err(GlError::Setup(format!(
                "3D layer shader: {}",
                gl.get_shader_info_log(sh)
            )));
        }
        gl.attach_shader(p, sh);
        shaders.push(sh);
    }
    for (i, name) in attributes.iter().enumerate() {
        gl.bind_attrib_location(p, i as u32, name);
    }
    gl.link_program(p);
    for sh in shaders {
        gl.detach_shader(p, sh);
        gl.delete_shader(sh);
    }
    if !gl.get_program_link_status(p) {
        return Err(GlError::Setup(format!(
            "3D layer link: {}",
            gl.get_program_info_log(p)
        )));
    }
    Ok(p)
}

/// The normal matrix of `m` (SPEC-D.7.4) as GL's 3 x 3, column by column.
fn normal_cols(m: &[f32; 12]) -> [f32; 9] {
    let nm = scene3d::normal_matrix(m);
    let mut cols = [0.0f32; 9];
    for c in 0..3 {
        for r in 0..3 {
            cols[c * 3 + r] = nm[r][c];
        }
    }
    cols
}

/// A row-major 3 x 4 matrix as GL's 4 x 4, column by column.
fn mat4(m: &[f32; 12]) -> [f32; 16] {
    let mut out = [0.0; 16];
    for c in 0..4 {
        for r in 0..3 {
            out[c * 4 + r] = m[4 * r + c];
        }
    }
    out[15] = 1.0;
    out
}

/// Eye to clip in a `w` x `h` physical window: the focal length and centre
/// of the `SCENE` at `scale` (SPEC-D.7.1), depth from near to far.
fn projection(sc: &vy_dl::Scene, w: u32, h: u32, scale: f32) -> [f32; 16] {
    let (w, h) = (w as f32, h as f32);
    let (f, cx, cy) = (sc.focal * scale, sc.centre[0] * scale, sc.centre[1] * scale);
    let (n, fa) = (sc.near, sc.far);
    let rows = [
        [2.0 * f / w, 0.0, 2.0 * cx / w - 1.0, 0.0],
        [0.0, 2.0 * f / h, 1.0 - 2.0 * cy / h, 0.0],
        [0.0, 0.0, (fa + n) / (fa - n), -2.0 * fa * n / (fa - n)],
        [0.0, 0.0, 1.0, 0.0],
    ];
    let mut out = [0.0; 16];
    for (c, col) in out.chunks_exact_mut(4).enumerate() {
        for (r, v) in col.iter_mut().enumerate() {
            *v = rows[r][c];
        }
    }
    out
}

/// The sun's view as GL's 4 x 4 (SPEC-D.7.5).
fn light(sun: &Sun) -> [f32; 16] {
    let mut m = [0.0; 12];
    for (r, row) in sun.rows.iter().enumerate() {
        m[4 * r..4 * r + 4].copy_from_slice(row);
    }
    mat4(&m)
}

impl Gl3d {
    /// The programs and the shadow map; `header` is the pipeline's
    /// `#version` and precision lines.
    ///
    /// # Safety
    /// `gl` must be current on this thread.
    pub(crate) unsafe fn new(gl: &dyn gles::Gl, header: &str) -> Result<Self, GlError> {
        let program = compile(
            gl,
            header,
            &format!("{BEND}{INSTANCE}{WIND}{VERTEX}"),
            &format!("{HOLES}{FRAGMENT}"),
            &ATTRIBUTES,
        )?;
        let shadow_program = compile(
            gl,
            header,
            &format!("{BEND}{INSTANCE}{WIND}{SHADOW_VERTEX}"),
            SHADOW_FRAGMENT,
            &ATTRIBUTES,
        )?;
        let shadow_cut_program = compile(
            gl,
            header,
            &format!("{BEND}{INSTANCE}{WIND}{SHADOW_VERTEX}"),
            SHADOW_CUT_FRAGMENT,
            &ATTRIBUTES,
        )?;
        let (shadow_map, shadow_fbo) = Self::new_shadow_map(gl)?;
        Ok(Self {
            program,
            shadow_program,
            shadow_cut_program,
            shadow_map,
            shadow_fbo,
            msaa: None,
            mirror: None,
            mirror_used: 0,
            far_map: None,
            far_used: 0,
            models: HashMap::new(),
            images: HashMap::new(),
            frame: 0,
            header: header.to_string(),
            post: None,
            joints: None,
            instances: None,
            made: None,
        })
    }

    /// A texture of `w` x `h` floats with a framebuffer into it, read a
    /// texel at a time: half floats for the frame, which the multisampled
    /// one is resolved into and must match, and full ones for the glow's
    /// sizes, which the exposure may take past what a half float holds
    /// (granskning 0078, fynd 3).
    unsafe fn target(gl: &dyn gles::Gl, w: i32, h: i32, full: bool) -> Result<Target, GlError> {
        if full {
            Self::target_of(gl, w, h, gles::RGBA32F, gles::RGBA, gles::FLOAT)
        } else {
            Self::target_of(gl, w, h, gles::RGBA16F, gles::RGBA, gles::HALF_FLOAT)
        }
    }

    /// A texture of `w` x `h` of `format` with a framebuffer into it, read
    /// a texel at a time.
    unsafe fn target_of(
        gl: &dyn gles::Gl,
        w: i32,
        h: i32,
        format: u32,
        channels: u32,
        kind: u32,
    ) -> Result<Target, GlError> {
        let tex = gl.create_texture().map_err(GlError::Draw)?;
        gl.bind_texture(gles::TEXTURE_2D, Some(tex));
        gl.tex_image_2d(
            gles::TEXTURE_2D,
            0,
            format as i32,
            w,
            h,
            0,
            channels,
            kind,
            gles::PixelUnpackData::Slice(None),
        );
        for (k, v) in [
            (gles::TEXTURE_MIN_FILTER, gles::NEAREST),
            (gles::TEXTURE_MAG_FILTER, gles::NEAREST),
            (gles::TEXTURE_WRAP_S, gles::CLAMP_TO_EDGE),
            (gles::TEXTURE_WRAP_T, gles::CLAMP_TO_EDGE),
        ] {
            gl.tex_parameter_i32(gles::TEXTURE_2D, k, v as i32);
        }
        let fbo = gl.create_framebuffer().map_err(GlError::Draw)?;
        gl.bind_framebuffer(gles::FRAMEBUFFER, Some(fbo));
        gl.framebuffer_texture_2d(
            gles::FRAMEBUFFER,
            gles::COLOR_ATTACHMENT0,
            gles::TEXTURE_2D,
            Some(tex),
            0,
        );
        let status = gl.check_framebuffer_status(gles::FRAMEBUFFER);
        gl.bind_framebuffer(gles::FRAMEBUFFER, None);
        if status != gles::FRAMEBUFFER_COMPLETE {
            gl.delete_framebuffer(fbo);
            gl.delete_texture(tex);
            return Err(GlError::Unsupported("a framebuffer of floats"));
        }
        Ok(Target { tex, fbo, w, h })
    }

    unsafe fn drop_target(gl: &dyn gles::Gl, t: Target) {
        gl.delete_framebuffer(t.fbo);
        gl.delete_texture(t.tex);
    }

    /// The passes after the layer in linear light, with the frame and the
    /// glow's sizes for a `w` x `h` window, made the first time and when the
    /// window changes.
    unsafe fn ensure_post(&mut self, gl: &dyn gles::Gl, w: u32, h: u32) -> Result<(), GlError> {
        if self.post.is_none() {
            let shared = |src: &str| format!("{IMAGE_ROWS}{src}");
            let header = self.header.clone();
            let down = compile(gl, &header, POST_VERTEX, &shared(DOWN), &[])?;
            let blur = compile(gl, &header, POST_VERTEX, &shared(BLUR), &[])?;
            let composite = compile(gl, &header, POST_VERTEX, &shared(COMPOSITE), &[])?;
            let even = compile(gl, &header, POST_VERTEX, &shared(crate::even::EVEN), &[])?;
            let vao = gl.create_vertex_array().map_err(GlError::Setup)?;
            self.post = Some(Post {
                down,
                blur,
                composite,
                even,
                bytes: None,
                vao,
                size: (0, 0),
                hdr: None,
                levels: Vec::new(),
                shade: None,
            });
        }
        let post = self.post.as_mut().expect("made above");
        if post.size == (w, h) && post.hdr.is_some() {
            return Ok(());
        }
        for t in [post.hdr.take(), post.bytes.take()].into_iter().flatten() {
            Self::drop_target(gl, t);
        }
        for [a, b] in post.levels.drain(..) {
            Self::drop_target(gl, a);
            Self::drop_target(gl, b);
        }
        post.size = (w, h);
        post.hdr = Some(Self::target(gl, w as i32, h as i32, false)?);
        let (mut lw, mut lh) = (w as i32, h as i32);
        for _ in 0..m3::BLOOM_LEVELS {
            lw = (lw + 1) / 2;
            lh = (lh + 1) / 2;
            post.levels.push([
                Self::target(gl, lw, lh, true)?,
                Self::target(gl, lw, lh, true)?,
            ]);
        }
        Ok(())
    }

    /// The programs and pictures of SPEC appendix I for a `w` x `h`
    /// window, made the first time and when the window changes; after
    /// [`Gl3d::ensure_post`].
    unsafe fn ensure_shading(&mut self, gl: &dyn gles::Gl, w: u32, h: u32) -> Result<(), GlError> {
        let header = self.header.clone();
        let post = self.post.as_mut().expect("made before");
        if post.shade.is_none() {
            let shared = |src: &str| format!("{IMAGE_ROWS}{SURFACE}{src}");
            let depths_program = compile(
                gl,
                &header,
                &format!("{BEND}{INSTANCE}{WIND}{DEPTHS_VERTEX}"),
                &format!("{HOLES}{DEPTHS_FRAGMENT}"),
                &ATTRIBUTES,
            )?;
            let occlusion = compile(gl, &header, POST_VERTEX, &shared(OCCLUSION), &[])?;
            let smooth = compile(gl, &header, POST_VERTEX, &shared(SMOOTH), &[])?;
            let shafts = compile(gl, &header, POST_VERTEX, &shared(SHAFTS), &[])?;
            let edges = compile(gl, &header, POST_VERTEX, &shared(EDGES), &[])?;
            let widen = compile(
                gl,
                &header,
                POST_VERTEX,
                &format!("{IMAGE_ROWS}{WIDEN}"),
                &[],
            )?;
            let ink_program =
                compile(gl, &header, POST_VERTEX, &format!("{IMAGE_ROWS}{INK}"), &[])?;
            let sharpen = compile(
                gl,
                &header,
                POST_VERTEX,
                &format!("{IMAGE_ROWS}{SHARPEN}"),
                &[],
            )?;
            let focused = |src: &str| format!("{IMAGE_ROWS}{SURFACE}{FOCUS_COMMON}{src}");
            let focus_first = compile(gl, &header, POST_VERTEX, &focused(FOCUS_FIRST), &[])?;
            let focus_down = compile(gl, &header, POST_VERTEX, &focused(FOCUS_DOWN), &[])?;
            let focus_blur = compile(gl, &header, POST_VERTEX, &focused(FOCUS_BLUR), &[])?;
            let focus_apply = compile(gl, &header, POST_VERTEX, &focused(FOCUS_APPLY), &[])?;
            post.shade = Some(Shading {
                depths_program,
                occlusion,
                smooth,
                shafts,
                sharpen,
                edges,
                widen,
                ink_program,
                focus_first,
                focus_down,
                focus_blur,
                focus_apply,
                size: (0, 0),
                depths: None,
                raw: None,
                ao: None,
                rays: None,
                graded: None,
                ink: None,
                soft: Vec::new(),
                focused: None,
            });
        }
        let sh = post.shade.as_mut().expect("made above");
        if sh.size == (w, h) && sh.depths.is_some() {
            return Ok(());
        }
        Self::drop_shading_pictures(gl, sh);
        let (wi, hi) = (w as i32, h as i32);
        // The pass's depth and normal in full floats, with a depth buffer.
        let depths = Self::target(gl, wi, hi, true)?;
        let rb = gl.create_renderbuffer().map_err(GlError::Draw)?;
        gl.bind_renderbuffer(gles::RENDERBUFFER, Some(rb));
        gl.renderbuffer_storage(gles::RENDERBUFFER, gles::DEPTH_COMPONENT24, wi, hi);
        gl.bind_framebuffer(gles::FRAMEBUFFER, Some(depths.fbo));
        gl.framebuffer_renderbuffer(
            gles::FRAMEBUFFER,
            gles::DEPTH_ATTACHMENT,
            gles::RENDERBUFFER,
            Some(rb),
        );
        let status = gl.check_framebuffer_status(gles::FRAMEBUFFER);
        gl.bind_framebuffer(gles::FRAMEBUFFER, None);
        gl.bind_renderbuffer(gles::RENDERBUFFER, None);
        sh.depths = Some((depths, rb));
        if status != gles::FRAMEBUFFER_COMPLETE {
            return Err(GlError::Unsupported("a framebuffer of floats with depth"));
        }
        let one = |gl: &dyn gles::Gl| {
            Self::target_of(gl, wi, hi, gles::R16F, gles::RED, gles::HALF_FLOAT)
        };
        sh.raw = Some(one(gl)?);
        sh.ao = Some(one(gl)?);
        sh.rays = Some(one(gl)?);
        // In full floats: 1 over a depth, compared with the layer's own.
        let near =
            |gl: &dyn gles::Gl| Self::target_of(gl, wi, hi, gles::R32F, gles::RED, gles::FLOAT);
        sh.ink = Some([near(gl)?, near(gl)?]);
        sh.graded = Some(Self::target(gl, wi, hi, false)?);
        let (mut lw, mut lh) = (wi, hi);
        for _ in 0..m3::FOCUS_SIZES.1 {
            lw = (lw + 1) / 2;
            lh = (lh + 1) / 2;
            sh.soft.push([
                Self::target(gl, lw, lh, true)?,
                Self::target(gl, lw, lh, true)?,
            ]);
        }
        sh.focused = Some(Self::target(gl, wi, hi, true)?);
        sh.size = (w, h);
        Ok(())
    }

    unsafe fn drop_shading_pictures(gl: &dyn gles::Gl, sh: &mut Shading) {
        if let Some((t, rb)) = sh.depths.take() {
            Self::drop_target(gl, t);
            gl.delete_renderbuffer(rb);
        }
        let [first, second] = sh
            .ink
            .take()
            .map_or([None, None], |[a, b]| [Some(a), Some(b)]);
        for [a, b] in sh.soft.drain(..) {
            Self::drop_target(gl, a);
            Self::drop_target(gl, b);
        }
        for t in [
            sh.raw.take(),
            sh.ao.take(),
            sh.rays.take(),
            sh.graded.take(),
            sh.focused.take(),
            first,
            second,
        ]
        .into_iter()
        .flatten()
        {
            Self::drop_target(gl, t);
        }
        sh.size = (0, 0);
    }

    /// SPEC-I.3.1 to SPEC-I.3.3 and SPEC-I.3.7: the pass before the layer,
    /// then the shadow in corners and the shafts it gives, and in ABI 1.9 a
    /// TOON's lines (SPEC-L.7.3). Whether each was made: (corners, shafts,
    /// lines).
    #[allow(clippy::too_many_arguments)]
    unsafe fn shade_passes(
        &mut self,
        gl: &dyn gles::Gl,
        w: u32,
        h: u32,
        scale: f32,
        layer: &Layer,
        drawn: &[scene3d::Drawn],
        buffers: &[Draw],
        rows: &[i32],
        cuts: &[Option<(gles::Texture, scene3d::Holes)>],
        lots: &[Lot],
        instances: Option<gles::Buffer>,
        shade: &vy_dl::Shade,
        toon: Option<&vy_dl::Toon>,
    ) -> Result<(bool, bool, bool), GlError> {
        self.ensure_post(gl, w, h)?;
        self.ensure_shading(gl, w, h)?;
        let sc = layer.scene;
        let post = self.post.as_ref().expect("made above");
        let sh = post.shade.as_ref().expect("made above");
        let (depths, _) = sh.depths.as_ref().expect("made above");
        // SPEC-I.3.1: the pass, one sample at each pixel's centre.
        gl.bind_framebuffer(gles::FRAMEBUFFER, Some(depths.fbo));
        gl.viewport(0, 0, w as i32, h as i32);
        gl.disable(gles::BLEND);
        gl.enable(gles::DEPTH_TEST);
        gl.depth_func(gles::LESS);
        gl.depth_mask(true);
        gl.clear_color(0.0, 0.0, 0.0, 0.0);
        gl.clear_depth_f32(1.0);
        gl.clear(gles::COLOR_BUFFER_BIT | gles::DEPTH_BUFFER_BIT);
        let p = sh.depths_program;
        gl.use_program(Some(p));
        let at = |name: &str| gl.get_uniform_location(p, name);
        gl.uniform_matrix_4_f32_slice(at("u_view").as_ref(), false, &mat4(&sc.view));
        gl.uniform_matrix_4_f32_slice(at("u_proj").as_ref(), false, &projection(sc, w, h, scale));
        let (model_at, normal_at) = (at("u_model"), at("u_normal"));
        // SPEC-L.3.1: a BEND bent here too.
        let bend_at = at("u_bend");
        gl.active_texture(gles::TEXTURE0 + JOINTS_UNIT as u32);
        gl.bind_texture(gles::TEXTURE_2D, self.joints.map(|(t, _)| t));
        gl.uniform_1_i32(at("u_joints").as_ref(), JOINTS_UNIT);
        gl.active_texture(gles::TEXTURE0);
        // SPEC-L.21.2: a CUT's holes in the pass. Nothing on unit 0 until
        // a CUT binds its image: the pass's own texture, which it draws
        // into, may lie there from the frame before, and WebGL 2 refuses a
        // draw that could read what it writes (INVALID_OPERATION).
        let cut_at = holes_at(gl, p);
        gl.uniform_1_i32(at("u_tex").as_ref(), 0);
        gl.bind_texture(gles::TEXTURE_2D, None);
        let instanced_at = at("u_instanced");
        let wind_at = at("u_wind");
        let unlined_at = at("u_unlined");
        for ((((d, draw), &row), cut), &lot) in
            drawn.iter().zip(buffers).zip(rows).zip(cuts).zip(lots)
        {
            if d.blend.is_some() || i32::from(d.mesh.flags) & m3::UNLIT != 0 || lot == Lot::Rest {
                continue;
            }
            gl.uniform_1_i32(instanced_at.as_ref(), i32::from(lot != Lot::One));
            gl.uniform_1_i32(unlined_at.as_ref(), i32::from(d.unlined()));
            set_wind(gl, wind_at.as_ref(), layer.wind_for(d));
            set_holes(gl, &cut_at, cut.as_ref().map(|(_, holes)| holes));
            if let Some((t, _)) = cut {
                gl.bind_texture(gles::TEXTURE_2D, Some(*t));
            }
            gl.uniform_1_i32(bend_at.as_ref(), row);
            gl.uniform_matrix_4_f32_slice(model_at.as_ref(), false, &mat4(&d.mesh.matrix));
            gl.uniform_matrix_3_f32_slice(normal_at.as_ref(), false, &normal_cols(&d.mesh.matrix));
            match (lot, instances) {
                (Lot::Lead(n, base), Some(vbo)) => issue_instanced(gl, draw, n, base, vbo),
                _ => draw.issue(gl),
            }
        }
        gl.bind_vertex_array(None);
        gl.disable(gles::DEPTH_TEST);
        gl.bind_vertex_array(Some(post.vao));
        let screen = |p: gles::Program, into: &Target| {
            gl.bind_framebuffer(gles::FRAMEBUFFER, Some(into.fbo));
            gl.viewport(0, 0, into.w, into.h);
            gl.use_program(Some(p));
            let at = |name: &str| gl.get_uniform_location(p, name);
            gl.uniform_2_i32(at("u_size").as_ref(), into.w, into.h);
            gl.uniform_1_f32(at("u_scale").as_ref(), scale);
            gl.uniform_1_f32(at("u_focal").as_ref(), sc.focal);
            gl.uniform_2_f32(at("u_centre").as_ref(), sc.centre[0], sc.centre[1]);
            gl.active_texture(gles::TEXTURE0);
            gl.bind_texture(gles::TEXTURE_2D, Some(depths.tex));
            gl.uniform_1_i32(at("u_depths").as_ref(), 0);
        };
        let corners = shade.ao_strength > 0.0;
        if corners {
            let (raw, ao) = (
                sh.raw.as_ref().expect("made"),
                sh.ao.as_ref().expect("made"),
            );
            let p = sh.occlusion;
            screen(p, raw);
            let at = |name: &str| gl.get_uniform_location(p, name);
            gl.uniform_1_f32(at("u_near").as_ref(), sc.near);
            gl.uniform_1_f32(at("u_radius").as_ref(), shade.ao_radius);
            gl.uniform_1_f32(at("u_strength").as_ref(), shade.ao_strength);
            gl.draw_arrays(gles::TRIANGLES, 0, 3);
            let p = sh.smooth;
            screen(p, ao);
            gl.active_texture(gles::TEXTURE1);
            gl.bind_texture(gles::TEXTURE_2D, Some(raw.tex));
            gl.uniform_1_i32(gl.get_uniform_location(p, "u_raw").as_ref(), 1);
            gl.draw_arrays(gles::TRIANGLES, 0, 3);
        }
        // SPEC-I.3.7: the shafts, when the sun is in front of the eye.
        let l = scene3d::sun_in_eye(sc);
        let rays = shade.shafts > 0.0 && l[2] > 0.0;
        if rays {
            let p = sh.shafts;
            screen(p, sh.rays.as_ref().expect("made"));
            let at = |name: &str| gl.get_uniform_location(p, name);
            gl.uniform_3_f32(at("u_l").as_ref(), l[0], l[1], l[2]);
            gl.uniform_2_f32(
                at("u_q").as_ref(),
                scale * (sc.centre[0] + sc.focal * l[0] / l[2]),
                scale * (sc.centre[1] - sc.focal * l[1] / l[2]),
            );
            gl.draw_arrays(gles::TRIANGLES, 0, 3);
        }
        // SPEC-L.7.3: the edges, widened to W pixels along the rows and
        // then the columns.
        let toon = toon.filter(|t| t.ink > 0.0);
        if let Some(t) = toon {
            let [first, second] = sh.ink.as_ref().expect("made");
            let p = sh.edges;
            screen(p, first);
            let at = |name: &str| gl.get_uniform_location(p, name);
            gl.uniform_1_f32(at("u_edge").as_ref(), t.edge);
            gl.uniform_1_i32(at("u_creases").as_ref(), i32::from(t.crease > 0.0));
            gl.uniform_1_f32(at("u_cos").as_ref(), t.crease.to_radians().cos());
            gl.draw_arrays(gles::TRIANGLES, 0, 3);
            let width = ((t.ink * scale + 0.5).floor() as i32).max(1);
            let p = sh.widen;
            for (from, into, step) in [(first, second, (1, 0)), (second, first, (0, 1))] {
                gl.bind_framebuffer(gles::FRAMEBUFFER, Some(into.fbo));
                gl.viewport(0, 0, into.w, into.h);
                gl.use_program(Some(p));
                let at = |name: &str| gl.get_uniform_location(p, name);
                gl.uniform_2_i32(at("u_size").as_ref(), into.w, into.h);
                gl.uniform_2_i32(at("u_step").as_ref(), step.0, step.1);
                gl.uniform_1_i32(at("u_a").as_ref(), (width - 1) / 2);
                gl.uniform_1_i32(at("u_b").as_ref(), width / 2);
                gl.active_texture(gles::TEXTURE0);
                gl.bind_texture(gles::TEXTURE_2D, Some(from.tex));
                gl.uniform_1_i32(at("u_src").as_ref(), 0);
                gl.draw_arrays(gles::TRIANGLES, 0, 3);
            }
        }
        gl.active_texture(gles::TEXTURE0);
        gl.bind_vertex_array(None);
        gl.bind_framebuffer(gles::FRAMEBUFFER, None);
        Ok((corners, rays, toon.is_some()))
    }

    /// SPEC-L.7.4: the lines of the pass before the layer into the frame
    /// that is bound: every sample of a pixel on one its colour, and the
    /// lesser of its depth and the line's.
    /// `shaft` is what the shafts' picture will be multiplied by, 0 without.
    unsafe fn lay_lines(
        &self,
        gl: &dyn gles::Gl,
        sc: &vy_dl::Scene,
        rgb: [f32; 3],
        exposure: f32,
        shaft: Option<[f32; 3]>,
    ) {
        let Some(post) = &self.post else { return };
        let Some(sh) = &post.shade else { return };
        let Some([on, _]) = &sh.ink else { return };
        let p = sh.ink_program;
        gl.use_program(Some(p));
        gl.bind_vertex_array(Some(post.vao));
        let at = |name: &str| gl.get_uniform_location(p, name);
        gl.active_texture(gles::TEXTURE0 + INK_UNIT);
        gl.bind_texture(gles::TEXTURE_2D, Some(on.tex));
        gl.uniform_1_i32(at("u_ink").as_ref(), INK_UNIT as i32);
        gl.active_texture(gles::TEXTURE0);
        gl.uniform_3_f32(at("u_ink_rgb").as_ref(), rgb[0], rgb[1], rgb[2]);
        gl.uniform_1_f32(at("u_exposure").as_ref(), exposure);
        let (rays, k) = match (shaft, &sh.rays) {
            (Some(k), Some(r)) => (r.tex, k),
            _ => (on.tex, [0.0; 3]),
        };
        gl.uniform_3_f32(at("u_shaft").as_ref(), k[0], k[1], k[2]);
        gl.active_texture(gles::TEXTURE0 + INK_UNIT + 1);
        gl.bind_texture(gles::TEXTURE_2D, Some(rays));
        gl.uniform_1_i32(at("u_shafts").as_ref(), INK_UNIT as i32 + 1);
        gl.active_texture(gles::TEXTURE0);
        let (n, f) = (sc.near, sc.far);
        gl.uniform_2_f32(
            at("u_depth").as_ref(),
            (f + n) / (f - n),
            -2.0 * f * n / (f - n),
        );
        gl.disable(gles::BLEND);
        // The colour whatever stands there, and then the depth where the
        // line is the nearer.
        gl.depth_mask(false);
        gl.depth_func(gles::ALWAYS);
        gl.draw_arrays(gles::TRIANGLES, 0, 3);
        gl.depth_mask(true);
        gl.depth_func(gles::LESS);
        gl.draw_arrays(gles::TRIANGLES, 0, 3);
    }

    /// SPEC-H.3.3 to SPEC-H.3.5: the multisampled frame in linear light
    /// resolved, its glow made, and the curve drawn into `target`.
    #[allow(clippy::too_many_arguments)]
    unsafe fn finish_linear(
        &mut self,
        gl: &dyn gles::Gl,
        msaa: gles::Framebuffer,
        target: gles::Framebuffer,
        w: u32,
        h: u32,
        look: &vy_dl::Look,
        shafts: Option<[f32; 3]>,
        grade: Option<&vy_dl::Grade>,
        focus: Option<(vy_dl::Focus, f32)>,
        toon: bool,
    ) -> Result<(), GlError> {
        self.ensure_post(gl, w, h)?;
        if toon {
            let post = self.post.as_mut().expect("made above");
            if post.bytes.is_none() {
                let (w, h) = (w as i32, h as i32);
                let (format, kind) = (gles::RGBA8, gles::UNSIGNED_BYTE);
                post.bytes = Some(Self::target_of(gl, w, h, format, gles::RGBA, kind)?);
            }
        }
        if grade.is_some() {
            self.ensure_shading(gl, w, h)?;
        }
        let post = self.post.as_ref().expect("made above");
        let hdr = post.hdr.as_ref().expect("made above");
        // The finished picture goes by the evened edges (SPEC-L.7.5).
        let bytes = post.bytes.as_ref().filter(|_| toon);
        let page = bytes.map_or(target, |b| b.fbo);
        // SPEC-I.3.7: the shafts' picture and what it is multiplied by, or
        // the frame itself and 0.
        let rays = post.shade.as_ref().and_then(|sh| sh.rays.as_ref());
        let (rays_tex, shaft) = match (shafts, rays) {
            (Some(k), Some(r)) => (r.tex, k),
            _ => (hdr.tex, [0.0; 3]),
        };
        // The samples' mean: GL's resolve of the half floats.
        gl.bind_framebuffer(gles::READ_FRAMEBUFFER, Some(msaa));
        gl.bind_framebuffer(gles::DRAW_FRAMEBUFFER, Some(hdr.fbo));
        gl.blit_framebuffer(
            0,
            0,
            w as i32,
            h as i32,
            0,
            0,
            w as i32,
            h as i32,
            gles::COLOR_BUFFER_BIT,
            gles::NEAREST,
        );
        gl.disable(gles::BLEND);
        gl.disable(gles::DEPTH_TEST);
        gl.bind_vertex_array(Some(post.vao));
        gl.active_texture(gles::TEXTURE0);
        let pass = |program: gles::Program, into: &Target| {
            gl.bind_framebuffer(gles::FRAMEBUFFER, Some(into.fbo));
            gl.viewport(0, 0, into.w, into.h);
            gl.use_program(Some(program));
            let at = |name: &str| gl.get_uniform_location(program, name);
            gl.uniform_2_i32(at("u_size").as_ref(), into.w, into.h);
            gl.uniform_1_i32(at("u_src").as_ref(), 0);
        };
        // ABI 1.9: a FOCUS's soft part, and the pixels moved towards it
        // with the shafts and the lines in them (SPEC-L.9.2, SPEC-L.9.3);
        // the glow and the curve read those as they are (SPEC-L.9.4).
        let shading = post.shade.as_ref();
        let focused = match (focus, shading) {
            (Some((f, far)), Some(sh)) if f.blur > 0.0 && sh.focused.is_some() => {
                let depths = &sh.depths.as_ref().expect("made with the shading").0;
                let into_focused = sh.focused.as_ref().expect("checked above");
                let n = usize::from(f.size).clamp(1, sh.soft.len());
                let setup = |p: gles::Program, into: &Target, level: Option<gles::Texture>| {
                    pass(p, into);
                    let at = |name: &str| gl.get_uniform_location(p, name);
                    gl.uniform_1_f32(at("u_exposure").as_ref(), look.exposure);
                    gl.uniform_3_f32(at("u_shaft").as_ref(), shaft[0], shaft[1], shaft[2]);
                    gl.uniform_4_f32(at("u_focus").as_ref(), f.distance, f.sharp, f.range, f.blur);
                    gl.uniform_1_f32(at("u_far").as_ref(), far);
                    gl.active_texture(gles::TEXTURE0 + 5);
                    gl.bind_texture(gles::TEXTURE_2D, Some(depths.tex));
                    gl.uniform_1_i32(at("u_depths").as_ref(), 5);
                    gl.active_texture(gles::TEXTURE6);
                    gl.bind_texture(gles::TEXTURE_2D, Some(rays_tex));
                    gl.uniform_1_i32(at("u_shafts").as_ref(), 6);
                    gl.active_texture(gles::TEXTURE1);
                    gl.bind_texture(gles::TEXTURE_2D, level);
                    gl.uniform_1_i32(at("u_level").as_ref(), 1);
                    gl.active_texture(gles::TEXTURE0);
                    gl.bind_texture(gles::TEXTURE_2D, Some(hdr.tex));
                };
                // The sizes, each half the one before ...
                setup(sh.focus_first, &sh.soft[0][0], None);
                gl.draw_arrays(gles::TRIANGLES, 0, 3);
                for k in 1..n {
                    setup(sh.focus_down, &sh.soft[k][0], Some(sh.soft[k - 1][0].tex));
                    gl.draw_arrays(gles::TRIANGLES, 0, 3);
                }
                // ... the last blurred along the rows into its second
                // texture and along the columns back ...
                let [down, across] = &sh.soft[n - 1];
                for (from, into, step) in [(down, across, (1, 0)), (across, down, (0, 1))] {
                    setup(sh.focus_blur, into, Some(from.tex));
                    let at = |name: &str| gl.get_uniform_location(sh.focus_blur, name);
                    gl.uniform_2_i32(at("u_step").as_ref(), step.0, step.1);
                    gl.draw_arrays(gles::TRIANGLES, 0, 3);
                }
                // ... and read bilinearly at each pixel.
                setup(sh.focus_apply, into_focused, Some(down.tex));
                let at = |name: &str| gl.get_uniform_location(sh.focus_apply, name);
                gl.uniform_1_f32(at("u_div").as_ref(), (1u32 << n) as f32);
                gl.draw_arrays(gles::TRIANGLES, 0, 3);
                Some(into_focused.tex)
            }
            _ => None,
        };
        // What the glow and the curve read: the frame times the exposure
        // with the shafts, or the moved pixels as they are.
        let (from, exposure, shaft) = match focused {
            Some(tex) => (tex, 1.0, [0.0; 3]),
            None => (hdr.tex, look.exposure, shaft),
        };
        if look.bloom > 0.0 {
            // The sizes, each half the one before (SPEC-H.3.4) ...
            let mut src = from;
            for (k, [down, _]) in post.levels.iter().enumerate() {
                let p = post.down;
                pass(p, down);
                let at = |name: &str| gl.get_uniform_location(p, name);
                gl.uniform_1_i32(at("u_first").as_ref(), i32::from(k == 0));
                gl.uniform_1_f32(at("u_exposure").as_ref(), exposure);
                gl.uniform_1_f32(at("u_from").as_ref(), look.bloom_from);
                gl.uniform_3_f32(at("u_shaft").as_ref(), shaft[0], shaft[1], shaft[2]);
                gl.active_texture(gles::TEXTURE6);
                gl.bind_texture(gles::TEXTURE_2D, Some(rays_tex));
                gl.uniform_1_i32(at("u_shafts").as_ref(), 6);
                gl.active_texture(gles::TEXTURE0);
                gl.bind_texture(gles::TEXTURE_2D, Some(src));
                gl.draw_arrays(gles::TRIANGLES, 0, 3);
                src = down.tex;
            }
            // ... then each blurred: along the rows into its second
            // texture, and along the columns back into its first.
            let b = post.blur;
            for [down, across] in &post.levels {
                for (from, into, step) in [(down, across, (1, 0)), (across, down, (0, 1))] {
                    pass(b, into);
                    gl.uniform_2_i32(
                        gl.get_uniform_location(b, "u_step").as_ref(),
                        step.0,
                        step.1,
                    );
                    gl.bind_texture(gles::TEXTURE_2D, Some(from.tex));
                    gl.draw_arrays(gles::TRIANGLES, 0, 3);
                }
            }
        }
        let p = post.composite;
        // With a GRADE the finished picture is sharpened after (SPEC-I.3.8).
        let graded = grade.and_then(|_| post.shade.as_ref().and_then(|sh| sh.graded.as_ref()));
        gl.bind_framebuffer(gles::FRAMEBUFFER, Some(graded.map_or(page, |g| g.fbo)));
        gl.viewport(0, 0, w as i32, h as i32);
        gl.use_program(Some(p));
        let at = |name: &str| gl.get_uniform_location(p, name);
        gl.uniform_2_i32(at("u_size").as_ref(), w as i32, h as i32);
        gl.uniform_1_f32(at("u_exposure").as_ref(), exposure);
        gl.uniform_1_f32(at("u_bloom").as_ref(), look.bloom);
        gl.uniform_3_f32(at("u_shaft").as_ref(), shaft[0], shaft[1], shaft[2]);
        gl.active_texture(gles::TEXTURE6);
        gl.bind_texture(gles::TEXTURE_2D, Some(rays_tex));
        gl.uniform_1_i32(at("u_shafts").as_ref(), 6);
        let g = grade.copied().unwrap_or(vy_dl::Grade {
            saturation: 1.0,
            contrast: 1.0,
            warmth: 0.0,
            vignette: 0.0,
            sharpen: 0.0,
        });
        gl.uniform_1_i32(at("u_grade").as_ref(), i32::from(graded.is_some()));
        gl.uniform_1_f32(at("u_saturation").as_ref(), g.saturation);
        gl.uniform_1_f32(at("u_contrast").as_ref(), g.contrast);
        gl.uniform_1_f32(at("u_warmth").as_ref(), g.warmth);
        gl.uniform_1_f32(at("u_vignette").as_ref(), g.vignette);
        gl.active_texture(gles::TEXTURE0);
        gl.bind_texture(gles::TEXTURE_2D, Some(from));
        gl.uniform_1_i32(at("u_hdr").as_ref(), 0);
        for (k, [down, _]) in post.levels.iter().enumerate() {
            gl.active_texture(gles::TEXTURE1 + k as u32);
            gl.bind_texture(gles::TEXTURE_2D, Some(down.tex));
            gl.uniform_1_i32(at(&format!("u_level[{k}]")).as_ref(), 1 + k as i32);
        }
        gl.draw_arrays(gles::TRIANGLES, 0, 3);
        if let (Some(src), Some(sh)) = (graded, post.shade.as_ref()) {
            // SPEC-I.3.8: sharpened, held to 0-1, into the page.
            let p = sh.sharpen;
            gl.bind_framebuffer(gles::FRAMEBUFFER, Some(page));
            gl.viewport(0, 0, w as i32, h as i32);
            gl.use_program(Some(p));
            let at = |name: &str| gl.get_uniform_location(p, name);
            gl.uniform_2_i32(at("u_size").as_ref(), w as i32, h as i32);
            gl.uniform_1_f32(at("u_sharpen").as_ref(), g.sharpen);
            gl.active_texture(gles::TEXTURE0);
            gl.bind_texture(gles::TEXTURE_2D, Some(src.tex));
            gl.uniform_1_i32(at("u_src").as_ref(), 0);
            gl.draw_arrays(gles::TRIANGLES, 0, 3);
        }
        if let Some(b) = bytes {
            let p = post.even;
            gl.bind_framebuffer(gles::FRAMEBUFFER, Some(target));
            gl.viewport(0, 0, w as i32, h as i32);
            gl.use_program(Some(p));
            let at = |name: &str| gl.get_uniform_location(p, name);
            gl.uniform_2_i32(at("u_size").as_ref(), w as i32, h as i32);
            gl.active_texture(gles::TEXTURE0);
            gl.bind_texture(gles::TEXTURE_2D, Some(b.tex));
            gl.uniform_1_i32(at("u_src").as_ref(), 0);
            gl.draw_arrays(gles::TRIANGLES, 0, 3);
        }
        gl.active_texture(gles::TEXTURE0);
        gl.bind_vertex_array(None);
        gl.bind_framebuffer(gles::FRAMEBUFFER, None);
        Ok(())
    }

    /// A shadow map of `SIDE` x `SIDE` depths with its framebuffer
    /// (SPEC-D.7.5, SPEC-L.25.1).
    unsafe fn new_shadow_map(
        gl: &dyn gles::Gl,
    ) -> Result<(gles::Texture, gles::Framebuffer), GlError> {
        let shadow_map = gl.create_texture().map_err(GlError::Setup)?;
        gl.bind_texture(gles::TEXTURE_2D, Some(shadow_map));
        gl.tex_image_2d(
            gles::TEXTURE_2D,
            0,
            gles::DEPTH_COMPONENT32F as i32,
            SIDE,
            SIDE,
            0,
            gles::DEPTH_COMPONENT,
            gles::FLOAT,
            gles::PixelUnpackData::Slice(None),
        );
        for (k, v) in [
            // Compared where it is read, and the comparisons blended.
            (gles::TEXTURE_MIN_FILTER, gles::LINEAR),
            (gles::TEXTURE_MAG_FILTER, gles::LINEAR),
            (gles::TEXTURE_COMPARE_MODE, gles::COMPARE_REF_TO_TEXTURE),
            (gles::TEXTURE_COMPARE_FUNC, gles::LEQUAL),
            (gles::TEXTURE_WRAP_S, gles::CLAMP_TO_EDGE),
            (gles::TEXTURE_WRAP_T, gles::CLAMP_TO_EDGE),
        ] {
            gl.tex_parameter_i32(gles::TEXTURE_2D, k, v as i32);
        }
        let shadow_fbo = gl.create_framebuffer().map_err(GlError::Setup)?;
        gl.bind_framebuffer(gles::FRAMEBUFFER, Some(shadow_fbo));
        gl.framebuffer_texture_2d(
            gles::FRAMEBUFFER,
            gles::DEPTH_ATTACHMENT,
            gles::TEXTURE_2D,
            Some(shadow_map),
            0,
        );
        gl.draw_buffers(&[gles::NONE]);
        gl.read_buffer(gles::NONE);
        let status = gl.check_framebuffer_status(gles::FRAMEBUFFER);
        gl.bind_framebuffer(gles::FRAMEBUFFER, None);
        if status != gles::FRAMEBUFFER_COMPLETE {
            return Err(GlError::Setup(format!(
                "the shadow map's framebuffer 0x{status:04X}"
            )));
        }
        Ok((shadow_map, shadow_fbo))
    }

    unsafe fn ensure_msaa(
        &mut self,
        gl: &dyn gles::Gl,
        w: u32,
        h: u32,
        hdr: bool,
    ) -> Result<gles::Framebuffer, GlError> {
        if let Some(m) = self
            .msaa
            .as_ref()
            .filter(|m| (m.w, m.h, m.hdr) == (w, h, hdr))
        {
            return Ok(m.fbo);
        }
        if let Some(m) = self.msaa.take() {
            gl.delete_framebuffer(m.fbo);
            for b in m.buffers {
                gl.delete_renderbuffer(b);
            }
        }
        let (m, status) = Self::new_msaa(gl, w, h, hdr)?;
        let fbo = m.fbo;
        self.msaa = Some(m);
        if status != gles::FRAMEBUFFER_COMPLETE {
            if hdr {
                // A context that cannot draw half floats draws the layers
                // without a LOOK; the CPU draws those with one.
                return Err(GlError::Unsupported("a multisampled frame of half floats"));
            }
            return Err(GlError::Setup(format!(
                "no 4 x multisampled framebuffer: 0x{status:04X}"
            )));
        }
        Ok(fbo)
    }

    /// A MIRROR's frame and the texture it is resolved into, `w` x `h`,
    /// in half floats (SPEC-L.23.1): the frame's framebuffer and the
    /// texture's.
    unsafe fn ensure_mirror(
        &mut self,
        gl: &dyn gles::Gl,
        w: u32,
        h: u32,
    ) -> Result<(gles::Framebuffer, gles::Framebuffer, gles::Texture), GlError> {
        if let Some((m, t)) = self.mirror.as_ref().filter(|(m, _)| (m.w, m.h) == (w, h)) {
            return Ok((m.fbo, t.fbo, t.tex));
        }
        if let Some((m, t)) = self.mirror.take() {
            gl.delete_framebuffer(m.fbo);
            for b in m.buffers {
                gl.delete_renderbuffer(b);
            }
            Self::drop_target(gl, t);
        }
        let (m, status) = Self::new_msaa(gl, w, h, true)?;
        if status != gles::FRAMEBUFFER_COMPLETE {
            gl.delete_framebuffer(m.fbo);
            for b in m.buffers {
                gl.delete_renderbuffer(b);
            }
            return Err(GlError::Unsupported("a multisampled frame of half floats"));
        }
        let t = Self::target(gl, w as i32, h as i32, false)?;
        let out = (m.fbo, t.fbo, t.tex);
        self.mirror = Some((m, t));
        Ok(out)
    }

    /// A 4 x multisampled frame of `w` x `h`, of half floats when `hdr`,
    /// with its depth, and what GL says of its framebuffer.
    unsafe fn new_msaa(
        gl: &dyn gles::Gl,
        w: u32,
        h: u32,
        hdr: bool,
    ) -> Result<(Msaa, u32), GlError> {
        let color = gl.create_renderbuffer().map_err(GlError::Setup)?;
        gl.bind_renderbuffer(gles::RENDERBUFFER, Some(color));
        let format = if hdr { gles::RGBA16F } else { gles::RGBA8 };
        gl.renderbuffer_storage_multisample(gles::RENDERBUFFER, 4, format, w as i32, h as i32);
        let depth = gl.create_renderbuffer().map_err(GlError::Setup)?;
        gl.bind_renderbuffer(gles::RENDERBUFFER, Some(depth));
        gl.renderbuffer_storage_multisample(
            gles::RENDERBUFFER,
            4,
            gles::DEPTH_COMPONENT24,
            w as i32,
            h as i32,
        );
        let fbo = gl.create_framebuffer().map_err(GlError::Setup)?;
        gl.bind_framebuffer(gles::FRAMEBUFFER, Some(fbo));
        gl.framebuffer_renderbuffer(
            gles::FRAMEBUFFER,
            gles::COLOR_ATTACHMENT0,
            gles::RENDERBUFFER,
            Some(color),
        );
        gl.framebuffer_renderbuffer(
            gles::FRAMEBUFFER,
            gles::DEPTH_ATTACHMENT,
            gles::RENDERBUFFER,
            Some(depth),
        );
        let status = gl.check_framebuffer_status(gles::FRAMEBUFFER);
        gl.bind_framebuffer(gles::FRAMEBUFFER, None);
        gl.bind_renderbuffer(gles::RENDERBUFFER, None);
        Ok((
            Msaa {
                fbo,
                buffers: [color, depth],
                w,
                h,
                hdr,
            },
            status,
        ))
    }

    /// The buffers of model `id` of `images`, made the first time it is
    /// drawn.
    unsafe fn model(
        &mut self,
        gl: &dyn gles::Gl,
        cache: u64,
        id: u32,
        model: &crate::Model,
    ) -> Result<(gles::VertexArray, i32), GlError> {
        let frame = self.frame;
        if let Some(g) = self.models.get_mut(&(cache, id)) {
            g.used = frame;
            return Ok((g.vao, g.count));
        }
        // A model with a skin too: its joints and weights go in a buffer
        // of their own below.
        let bytes = model.plain_bytes();
        let n = model.positions.len();
        let header = m3::MODEL_HEADER_BYTES as usize;
        let vertex = m3::VERTEX_BYTES as usize;
        let vao = gl.create_vertex_array().map_err(GlError::Draw)?;
        gl.bind_vertex_array(Some(vao));
        let vbo = gl.create_buffer().map_err(GlError::Draw)?;
        gl.bind_buffer(gles::ARRAY_BUFFER, Some(vbo));
        gl.buffer_data_u8_slice(
            gles::ARRAY_BUFFER,
            &bytes[header..header + vertex * n],
            gles::STATIC_DRAW,
        );
        let ibo = gl.create_buffer().map_err(GlError::Draw)?;
        gl.bind_buffer(gles::ELEMENT_ARRAY_BUFFER, Some(ibo));
        gl.buffer_data_u8_slice(
            gles::ELEMENT_ARRAY_BUFFER,
            &bytes[header + vertex * n..],
            gles::STATIC_DRAW,
        );
        let stride = vertex as i32;
        for (i, (size, offset)) in [(3, 0), (3, 12), (2, 24)].into_iter().enumerate() {
            gl.enable_vertex_attrib_array(i as u32);
            gl.vertex_attrib_pointer_f32(i as u32, size, gles::FLOAT, false, stride, offset);
        }
        // The colour: three bytes over 255 (SPEC-D.5.1).
        gl.enable_vertex_attrib_array(3);
        gl.vertex_attrib_pointer_f32(3, 3, gles::UNSIGNED_BYTE, true, stride, 32);
        let mut buffers = vec![vbo, ibo];
        // A skin's joints as floats and weights over 255 (SPEC-L.2.1).
        if let Some(skin) = &model.skin {
            let bytes: Vec<u8> = skin
                .of
                .iter()
                .zip(&skin.weights)
                .flat_map(|(a, b)| a.iter().chain(b).copied())
                .collect();
            let sbo = gl.create_buffer().map_err(GlError::Draw)?;
            gl.bind_buffer(gles::ARRAY_BUFFER, Some(sbo));
            gl.buffer_data_u8_slice(gles::ARRAY_BUFFER, &bytes, gles::STATIC_DRAW);
            gl.enable_vertex_attrib_array(4);
            gl.vertex_attrib_pointer_f32(4, 4, gles::UNSIGNED_BYTE, false, 8, 0);
            gl.enable_vertex_attrib_array(5);
            gl.vertex_attrib_pointer_f32(5, 4, gles::UNSIGNED_BYTE, true, 8, 4);
            buffers.push(sbo);
        }
        gl.bind_vertex_array(None);
        let count = model.indices.len() as i32;
        self.models.insert(
            (cache, id),
            GpuModel {
                vao,
                buffers,
                count,
                used: frame,
            },
        );
        Ok((vao, count))
    }

    /// The vertices of `drawn`'s `SPARKS` and `TRAIL`, as the reference
    /// makes them (SPEC-L.5.1, SPEC-L.5.2), each triangle's three in order
    /// in one buffer for the frame, a model's 36 bytes a vertex with its
    /// alpha in the fourth colour byte (SPEC-L.5.3). Each made drawn is
    /// given its stretch, and everything else `None`.
    unsafe fn made(
        &mut self,
        gl: &dyn gles::Gl,
        drawn: &[scene3d::Drawn],
    ) -> Result<Vec<Option<Draw>>, GlError> {
        if drawn.iter().all(|d| d.made.is_none()) {
            return Ok(vec![None; drawn.len()]);
        }
        let (vao, vbo) = match self.made {
            Some(m) => m,
            None => {
                let vao = gl.create_vertex_array().map_err(GlError::Draw)?;
                let vbo = gl.create_buffer().map_err(GlError::Draw)?;
                gl.bind_vertex_array(Some(vao));
                gl.bind_buffer(gles::ARRAY_BUFFER, Some(vbo));
                let stride = m3::VERTEX_BYTES as i32;
                for (i, (size, offset)) in [(3, 0), (3, 12), (2, 24)].into_iter().enumerate() {
                    gl.enable_vertex_attrib_array(i as u32);
                    gl.vertex_attrib_pointer_f32(
                        i as u32,
                        size,
                        gles::FLOAT,
                        false,
                        stride,
                        offset,
                    );
                }
                gl.enable_vertex_attrib_array(3);
                gl.vertex_attrib_pointer_f32(3, 4, gles::UNSIGNED_BYTE, true, stride, 32);
                gl.bind_vertex_array(None);
                self.made = Some((vao, vbo));
                (vao, vbo)
            }
        };
        let mut bytes: Vec<u8> = Vec::new();
        let mut out = Vec::with_capacity(drawn.len());
        let mut first = 0i32;
        for d in drawn {
            if d.made.is_none() {
                out.push(None);
                continue;
            }
            let m = &d.model;
            for &i in &m.indices {
                let i = usize::from(i);
                for v in m.positions[i].iter().chain(&m.normals[i]).chain(&m.uvs[i]) {
                    bytes.extend_from_slice(&v.to_le_bytes());
                }
                bytes.extend_from_slice(&m.colors[i]);
                bytes.push(d.alphas[i]);
            }
            let count = m.indices.len() as i32;
            out.push(Some(Draw {
                vao,
                count,
                first: Some(first),
            }));
            first += count;
        }
        gl.bind_buffer(gles::ARRAY_BUFFER, Some(vbo));
        gl.buffer_data_u8_slice(gles::ARRAY_BUFFER, &bytes, gles::STREAM_DRAW);
        gl.bind_buffer(gles::ARRAY_BUFFER, None);
        Ok(out)
    }

    /// The joints of `drawn`'s `BEND` in a texture of 32-bit floats, bound
    /// to [`JOINTS_UNIT`], one after the other along the rows in their order
    /// and three texels a joint, the rows of its 3 x 4 matrix (SPEC-L.3.1).
    /// Each `BEND` is given the texel its first joint starts at, and
    /// everything else -1. The texture is made the first time, with a row
    /// of zeros when the frame has no `BEND`: the programs
    /// sample it, and no other texture may stand in, since the shadow map
    /// would be read where it is drawn (WebGL refuses such a loop).
    unsafe fn joints(
        &mut self,
        gl: &dyn gles::Gl,
        drawn: &[scene3d::Drawn],
    ) -> Result<Vec<i32>, GlError> {
        let mut rows = Vec::with_capacity(drawn.len());
        let mut data: Vec<f32> = Vec::new();
        for d in drawn {
            match d.joints {
                Some(joints) => {
                    // Its first texel, four floats each.
                    rows.push((data.len() / 4) as i32);
                    data.extend(joints.iter().flatten());
                }
                None => rows.push(-1),
            }
        }
        let row = 4 * JOINT_TEXELS as usize;
        let height = data.len().div_ceil(row) as i32;
        data.resize(height as usize * row, 0.0);
        if height == 0 && self.joints.is_some() {
            return Ok(rows);
        }
        if height == 0 {
            data.resize(4 * JOINT_TEXELS as usize, 0.0);
        }
        let height = height.max(1);
        let room = self.joints.map_or(0, |(_, r)| r);
        let tex = match self.joints {
            Some((t, _)) => t,
            None => gl.create_texture().map_err(GlError::Draw)?,
        };
        gl.active_texture(gles::TEXTURE0 + JOINTS_UNIT as u32);
        gl.bind_texture(gles::TEXTURE_2D, Some(tex));
        gl.pixel_store_i32(gles::UNPACK_ALIGNMENT, 4);
        gl.pixel_store_i32(gles::UNPACK_ROW_LENGTH, 0);
        let bytes: Vec<u8> = data.iter().flat_map(|v| v.to_le_bytes()).collect();
        if height > room {
            // Room for twice the rows, at most the 256 the joints of a list
            // fill (SPEC-L.2.3).
            let rows_made = (2 * height).clamp(1, JOINT_ROWS);
            gl.tex_image_2d(
                gles::TEXTURE_2D,
                0,
                gles::RGBA32F as i32,
                JOINT_TEXELS,
                rows_made,
                0,
                gles::RGBA,
                gles::FLOAT,
                gles::PixelUnpackData::Slice(None),
            );
            for (k, v) in [
                (gles::TEXTURE_MIN_FILTER, gles::NEAREST),
                (gles::TEXTURE_MAG_FILTER, gles::NEAREST),
                (gles::TEXTURE_WRAP_S, gles::CLAMP_TO_EDGE),
                (gles::TEXTURE_WRAP_T, gles::CLAMP_TO_EDGE),
            ] {
                gl.tex_parameter_i32(gles::TEXTURE_2D, k, v as i32);
            }
            gl.tex_parameter_i32(gles::TEXTURE_2D, gles::TEXTURE_MAX_LEVEL, 0);
            self.joints = Some((tex, rows_made));
        }
        gl.tex_sub_image_2d(
            gles::TEXTURE_2D,
            0,
            0,
            0,
            JOINT_TEXELS,
            height,
            gles::RGBA,
            gles::FLOAT,
            gles::PixelUnpackData::Slice(Some(&bytes)),
        );
        gl.active_texture(gles::TEXTURE0);
        Ok(rows)
    }

    /// The texture of resource `id`, with the smaller sizes the reference
    /// makes and keeps with the image (SPEC-D.7.3).
    unsafe fn image(
        &mut self,
        gl: &dyn gles::Gl,
        images: &ImageCache,
        id: u16,
        srgb: bool,
    ) -> Result<gles::Texture, GlError> {
        let cache = images.id();
        let frame = self.frame;
        if let Some((t, used)) = self.images.get_mut(&(cache, id, srgb)) {
            *used = frame;
            return Ok(*t);
        }
        let Some(mips) = images.mips(id) else {
            return Err(GlError::Unsupported("an image that is not decoded"));
        };
        let t = gl.create_texture().map_err(GlError::Draw)?;
        gl.bind_texture(gles::TEXTURE_2D, Some(t));
        gl.pixel_store_i32(gles::UNPACK_ALIGNMENT, 1);
        gl.pixel_store_i32(gles::UNPACK_ROW_LENGTH, 0);
        // Every size RGBA, as the image itself is kept: a texture's sizes
        // share one format. A `MESH` takes the colour, a `GLASS` the alpha
        // too (SPEC-H.3.2).
        for level in 0..mips.levels() {
            let side = mips.side(level);
            let rgba: Vec<u8>;
            let data = match level {
                0 => &mips.base.data[..],
                l => {
                    rgba = mips.mips.smaller[l - 1]
                        .1
                        .iter()
                        .flatten()
                        .copied()
                        .collect();
                    &rgba[..]
                }
            };
            gl.tex_image_2d(
                gles::TEXTURE_2D,
                level as i32,
                if srgb {
                    gles::SRGB8_ALPHA8
                } else {
                    gles::RGBA8
                } as i32,
                side as i32,
                side as i32,
                0,
                gles::RGBA,
                gles::UNSIGNED_BYTE,
                gles::PixelUnpackData::Slice(Some(data)),
            );
        }
        for (k, v) in [
            (gles::TEXTURE_MIN_FILTER, gles::LINEAR_MIPMAP_LINEAR),
            (gles::TEXTURE_MAG_FILTER, gles::LINEAR),
            (gles::TEXTURE_WRAP_S, gles::REPEAT),
            (gles::TEXTURE_WRAP_T, gles::REPEAT),
        ] {
            gl.tex_parameter_i32(gles::TEXTURE_2D, k, v as i32);
        }
        gl.tex_parameter_i32(
            gles::TEXTURE_2D,
            gles::TEXTURE_MAX_LEVEL,
            (mips.levels() - 1) as i32,
        );
        self.images.insert((cache, id, srgb), (t, frame));
        Ok(t)
    }

    /// Draws the first `meshes` meshes of `layer` into `target` (the
    /// page's framebuffer, `w` x `h` physical pixels at `scale`), the whole
    /// of it, before the list's 2D part.
    ///
    /// # Safety
    /// `gl` must be current on this thread, and `target` a framebuffer of
    /// that size.
    #[allow(clippy::too_many_arguments)]
    pub(crate) unsafe fn draw(
        &mut self,
        gl: &dyn gles::Gl,
        target: gles::Framebuffer,
        w: u32,
        h: u32,
        scale: f32,
        layer: &Layer,
        meshes: usize,
        images: &ImageCache,
    ) -> Result<(), GlError> {
        let cache = images.id();
        let sc = layer.scene;
        let drawn = &layer.meshes[..meshes.min(layer.meshes.len())];
        let linear = layer.look.is_some();
        let msaa = self.ensure_msaa(gl, w, h, linear)?;
        let sun = Sun::new(sc);
        let light = light(&sun);
        let shadows = drawn.iter().any(|d| d.casts()) && drawn.iter().any(|d| d.receives());
        gl.disable(gles::SCISSOR_TEST);
        gl.disable(gles::BLEND);
        gl.disable(gles::CULL_FACE);
        gl.enable(gles::DEPTH_TEST);
        gl.depth_func(gles::LESS);
        gl.depth_mask(true);
        // SPEC-L.5.3: the vertices of the frame's SPARKS and TRAIL, as the
        // reference makes them, in one buffer.
        let made = self.made(gl, drawn)?;
        let mut buffers = Vec::with_capacity(drawn.len());
        for (d, m) in drawn.iter().zip(made) {
            buffers.push(match (d.source, m) {
                (Some(source), _) => {
                    let (vao, count) = self.model(gl, cache, d.mesh.model, source)?;
                    Draw {
                        vao,
                        count,
                        first: None,
                    }
                }
                (None, Some(draw)) => draw,
                (None, None) => unreachable!("a drawn without a model is made"),
            });
        }
        // SPEC-L.3.1: the joints of the frame's BEND, one after the other.
        let rows = self.joints(gl, drawn)?;
        // A MANY's instances, one call a run (SPEC-L.17.1).
        let deep = depths(drawn, &sc.view, images);
        let (lots, data) = lots(drawn, &deep);
        if !data.is_empty() {
            let vbo = match self.instances {
                Some(b) => b,
                None => {
                    let b = gl.create_buffer().map_err(GlError::Draw)?;
                    self.instances = Some(b);
                    b
                }
            };
            gl.bind_buffer(gles::ARRAY_BUFFER, Some(vbo));
            let bytes: Vec<u8> = data.iter().flat_map(|v| v.to_le_bytes()).collect();
            gl.buffer_data_u8_slice(gles::ARRAY_BUFFER, &bytes, gles::STREAM_DRAW);
            gl.bind_buffer(gles::ARRAY_BUFFER, None);
        }
        let instances = self.instances;
        let joints_tex = self.joints.map(|(t, _)| t);
        let bind_joints = |p: gles::Program| {
            gl.active_texture(gles::TEXTURE0 + JOINTS_UNIT as u32);
            gl.bind_texture(gles::TEXTURE_2D, joints_tex);
            gl.uniform_1_i32(gl.get_uniform_location(p, "u_joints").as_ref(), JOINTS_UNIT);
            gl.active_texture(gles::TEXTURE0);
        };
        // SPEC-L.21: the image and the edge of each drawn's CUT, the
        // texture the layer's program reads too.
        let mut cuts = Vec::with_capacity(drawn.len());
        for d in drawn {
            cuts.push(match layer.cut_for(d) {
                Some((_, holes)) => Some((self.image(gl, images, d.mesh.image, linear)?, holes)),
                None => None,
            });
        }
        // SPEC-D.7.5: the sun's shadow map; and a FAR's, where the first
        // does not reach (SPEC-L.25.1).
        let far = layer.far.filter(|_| shadows).map(|f| {
            let fs = Sun::new(&scene3d::far_scene(sc, &f));
            (f, self::light(&fs))
        });
        if far.is_some() {
            self.far_used = self.frame;
        }
        let far_map = match far {
            Some(_) => Some(match self.far_map {
                Some(m) => m,
                None => {
                    let m = Self::new_shadow_map(gl)?;
                    self.far_map = Some(m);
                    m
                }
            }),
            None => None,
        };
        let mut maps = vec![(self.shadow_fbo, light)];
        if let (Some((_, fl)), Some((_, fbo))) = (far, far_map) {
            maps.push((fbo, fl));
        }
        for (map_fbo, map_light) in maps.into_iter().filter(|_| shadows) {
            gl.bind_framebuffer(gles::FRAMEBUFFER, Some(map_fbo));
            gl.viewport(0, 0, SIDE, SIDE);
            gl.clear_depth_f32(1.0);
            gl.clear(gles::DEPTH_BUFFER_BIT);
            // What is whole first, and then what a CUT has made holes in
            // (SPEC-L.21.2): which is drawn first is nothing to a map.
            for (p, holes) in [
                (self.shadow_program, false),
                (self.shadow_cut_program, true),
            ] {
                if !cuts.iter().any(|c| c.is_some() == holes) {
                    continue;
                }
                gl.use_program(Some(p));
                gl.uniform_matrix_4_f32_slice(
                    gl.get_uniform_location(p, "u_light").as_ref(),
                    false,
                    &map_light,
                );
                let model_at = gl.get_uniform_location(p, "u_model");
                let bend_at = gl.get_uniform_location(p, "u_bend");
                let cut_at = gl.get_uniform_location(p, "u_cut");
                gl.uniform_1_i32(gl.get_uniform_location(p, "u_tex").as_ref(), 0);
                gl.active_texture(gles::TEXTURE0);
                bind_joints(p);
                let instanced_at = gl.get_uniform_location(p, "u_instanced");
                let wind_at = gl.get_uniform_location(p, "u_wind");
                for ((((d, draw), &row), cut), &lot) in
                    drawn.iter().zip(&buffers).zip(&rows).zip(&cuts).zip(&lots)
                {
                    if !d.casts() || lot == Lot::Rest || cut.is_some() != holes {
                        continue;
                    }
                    gl.uniform_1_i32(instanced_at.as_ref(), i32::from(lot != Lot::One));
                    set_wind(gl, wind_at.as_ref(), layer.wind_for(d));
                    if let Some((t, holes)) = cut {
                        gl.uniform_1_f32(cut_at.as_ref(), holes.edges[0]);
                        gl.bind_texture(gles::TEXTURE_2D, Some(*t));
                    }
                    gl.uniform_1_i32(bend_at.as_ref(), row);
                    gl.uniform_matrix_4_f32_slice(model_at.as_ref(), false, &mat4(&d.mesh.matrix));
                    match (lot, instances) {
                        (Lot::Lead(n, base), Some(vbo)) => issue_instanced(gl, draw, n, base, vbo),
                        _ => draw.issue(gl),
                    }
                }
            }
        }
        // ABI 1.6: the pass before the layer, the shadow in corners and the
        // shafts (SPEC-I.3.1 to SPEC-I.3.3, SPEC-I.3.7).
        // In ABI 1.9 a TOON with lines draws the pass too (SPEC-L.7.3).
        let shade = layer.shade.filter(|_| linear);
        let (corners, rays, lines) = if linear && layer.needs_depths() {
            let none = vy_dl::Shade {
                ao_radius: 0.0,
                ao_strength: 0.0,
                soft: 0,
                sharp: 1,
                shafts: 0.0,
            };
            let sh = shade.unwrap_or(none);
            let toon = layer.toon.filter(|_| layer.inks());
            self.shade_passes(
                gl,
                w,
                h,
                scale,
                layer,
                drawn,
                &buffers,
                &rows,
                &cuts,
                &lots,
                instances,
                &sh,
                toon.as_ref(),
            )?
        } else {
            (false, false, false)
        };
        // SPEC-I.3.7: what the shafts' picture is multiplied by.
        let shafts = |look: Option<vy_dl::Look>| {
            let sh = shade.filter(|_| rays)?;
            let e = look?.exposure;
            Some(sc.sun.map(|c| e * sh.shafts * c))
        };
        gl.enable(gles::DEPTH_TEST);
        gl.depth_func(gles::LESS);
        gl.depth_mask(true);
        // The frame, 4 x multisampled; with a MIRROR its image first, in a
        // frame of its own cleared to nothing (SPEC-L.23.1).
        let mirror_op = layer.mirror.filter(|_| linear);
        let mirror_frame = match mirror_op {
            Some(_) => {
                self.mirror_used = self.frame;
                Some(self.ensure_mirror(gl, w, h)?)
            }
            None => None,
        };
        for in_mirror in [true, false] {
            let (frame, mirror_view) = match (in_mirror, mirror_op, mirror_frame) {
                (true, Some(m), Some((f, _, _))) => {
                    (f, Some(scene3d::mirror_view(&sc.view, m.height)))
                }
                (true, _, _) => continue,
                (false, _, _) => (msaa, None),
            };
            let view = mirror_view.unwrap_or(sc.view);
            gl.bind_framebuffer(gles::FRAMEBUFFER, Some(frame));
            gl.viewport(0, 0, w as i32, h as i32);
            let clear = sc.clear.map(|c| c.clamp(0.0, 1.0));
            if in_mirror {
                gl.clear_color(0.0, 0.0, 0.0, 0.0);
            } else {
                gl.clear_color(clear[0], clear[1], clear[2], 1.0);
            }
            gl.clear_depth_f32(1.0);
            gl.clear(gles::COLOR_BUFFER_BIT | gles::DEPTH_BUFFER_BIT);
            let p = self.program;
            gl.use_program(Some(p));
            let at = |name: &str| gl.get_uniform_location(p, name);
            let v3 =
                |name: &str, v: [f32; 3]| gl.uniform_3_f32(at(name).as_ref(), v[0], v[1], v[2]);
            let f1 = |name: &str, v: f32| gl.uniform_1_f32(at(name).as_ref(), v);
            gl.uniform_matrix_4_f32_slice(at("u_view").as_ref(), false, &mat4(&view));
            gl.uniform_matrix_4_f32_slice(
                at("u_proj").as_ref(),
                false,
                &projection(sc, w, h, scale),
            );
            gl.uniform_matrix_4_f32_slice(at("u_light").as_ref(), false, &light);
            v3("u_sun_dir", scene3d::sun_direction(sc.sun_dir));
            v3("u_sun", sc.sun);
            v3("u_sky", sc.sky);
            v3("u_ground", sc.ground);
            v3("u_eye", scene3d::eye_in_world(&view));
            // SPEC-L.23.1: the mirror's pass keeps what stands above the plane;
            // SPEC-L.23.2: the picture's water reads its image.
            gl.uniform_1_i32(at("u_clip").as_ref(), i32::from(in_mirror));
            f1("u_clip_y", mirror_op.map_or(0.0, |m| m.height));
            let mirrored = mirror_frame.filter(|_| !in_mirror).map(|(_, _, t)| t);
            gl.uniform_1_i32(at("u_has_mirror").as_ref(), i32::from(mirrored.is_some()));
            f1("u_ripple", mirror_op.map_or(0.0, |m| m.ripple * scale));
            gl.uniform_2_i32(at("u_mirror_size").as_ref(), w as i32, h as i32);
            gl.uniform_1_i32(at("u_mirror").as_ref(), MIRROR_UNIT as i32);
            gl.active_texture(gles::TEXTURE0 + MIRROR_UNIT);
            gl.bind_texture(gles::TEXTURE_2D, mirrored);
            gl.active_texture(gles::TEXTURE0);
            v3("u_fog", sc.fog);
            f1("u_fog_start", sc.fog_start);
            f1("u_fog_full", sc.fog_full);
            f1("u_fog_most", sc.fog_most);
            // SPEC-L.13.1: the AIR of a layer in linear light.
            let air = layer.air.filter(|_| layer.look.is_some());
            f1("u_air_base", air.map_or(0.0, |a| a.base));
            f1("u_air_falloff", air.map_or(0.0, |a| a.falloff));
            // ABI 1.9: the tones of a TOON (SPEC-L.7.1, SPEC-L.7.2).
            let toon = layer.toon.filter(|_| linear);
            gl.uniform_1_i32(
                at("u_bands").as_ref(),
                toon.map_or(0, |t| i32::from(t.bands)),
            );
            f1("u_toon_soft", toon.map_or(0.0, |t| t.soft));
            v3("u_toon_shadow", toon.map_or([1.0; 3], |t| t.shadow));
            f1("u_toon_flat", toon.map_or(0.0, |t| t.flat));
            // SPEC-I.3.4: soft shadows move the point further along the normal.
            let soft = shade.map_or(0, |sh| i32::from(sh.soft));
            f1(
                "u_offset",
                if soft > 0 {
                    (1.4 + 1.4 * soft as f32) * sc.shadow_radius / SIDE as f32
                } else {
                    scene3d::shadow_offset(sc.shadow_radius)
                },
            );
            gl.uniform_1_i32(at("u_soft").as_ref(), soft);
            gl.uniform_1_i32(
                at("u_sharp").as_ref(),
                shade.map_or(1, |sh| i32::from(sh.sharp)),
            );
            f1("u_margin", scene3d::SHADOW_MARGIN);
            gl.uniform_1_i32(at("u_shadows").as_ref(), i32::from(shadows));
            // ABI 1.5: linear light, the haze and the point lights (SPEC
            // appendix H).
            gl.uniform_1_i32(at("u_linear").as_ref(), i32::from(linear));
            f1("u_haze", layer.look.map_or(0.0, |l| l.haze));
            let lights = &layer.lights[..layer.lights.len().min(m3::MAX_LIGHTS as usize)];
            gl.uniform_1_i32(at("u_lights").as_ref(), lights.len() as i32);
            if !lights.is_empty() {
                let flat = |f: &dyn Fn(&vy_dl::Light) -> [f32; 3]| -> Vec<f32> {
                    lights.iter().flat_map(f).collect()
                };
                gl.uniform_3_f32_slice(at("u_light_at[0]").as_ref(), &flat(&|l| l.at));
                gl.uniform_3_f32_slice(at("u_light_color[0]").as_ref(), &flat(&|l| l.color));
                let reach: Vec<f32> = lights.iter().map(|l| l.reach).collect();
                gl.uniform_1_f32_slice(at("u_light_reach[0]").as_ref(), &reach);
            }
            gl.active_texture(gles::TEXTURE1);
            gl.bind_texture(gles::TEXTURE_2D, Some(self.shadow_map));
            gl.uniform_1_i32(at("u_shadow").as_ref(), 1);
            // SPEC-L.25.2: a FAR's map, where the first does not reach.
            gl.uniform_1_i32(at("u_far").as_ref(), i32::from(far_map.is_some()));
            gl.uniform_1_i32(at("u_shadow_far").as_ref(), FAR_UNIT as i32);
            gl.active_texture(gles::TEXTURE0 + FAR_UNIT);
            gl.bind_texture(gles::TEXTURE_2D, far_map.map(|(t, _)| t));
            gl.active_texture(gles::TEXTURE0);
            if let Some((f, fl)) = far {
                gl.uniform_matrix_4_f32_slice(at("u_light_far").as_ref(), false, &fl);
                f1(
                    "u_offset_far",
                    if soft > 0 {
                        (1.4 + 1.4 * soft as f32) * f.radius / SIDE as f32
                    } else {
                        scene3d::shadow_offset(f.radius)
                    },
                );
            }
            gl.uniform_1_i32(at("u_tex").as_ref(), 0);
            // SPEC-I.3.3: the smoothed shadow in corners, read at the pixel.
            let ao_tex = self
                .post
                .as_ref()
                .and_then(|p| p.shade.as_ref())
                .and_then(|sh| sh.ao.as_ref())
                .filter(|_| corners && !in_mirror)
                .map(|t| t.tex);
            gl.uniform_1_i32(at("u_has_ao").as_ref(), i32::from(ao_tex.is_some()));
            gl.active_texture(gles::TEXTURE2);
            gl.bind_texture(gles::TEXTURE_2D, ao_tex);
            gl.uniform_1_i32(at("u_ao").as_ref(), 2);
            gl.active_texture(gles::TEXTURE0);
            let relief_at = at("u_relief");
            let (rim_at, rim_width_at) = (at("u_rim"), at("u_rim_width"));
            let sheer_at = at("u_sheer");
            let turned_at = at("u_turned");
            let cut_at = holes_at(gl, p);
            let (has_map_at, glow_at) = (at("u_has_map"), at("u_glow"));
            gl.uniform_1_i32(at("u_map").as_ref(), MAP_UNIT as i32);
            // SPEC-L.31: a CLOUDS's image, its bytes as numbers; nothing on
            // its unit without one.
            let clouds = match layer.clouds {
                Some(c) => Some((c, self.image(gl, images, c.image, false)?)),
                None => None,
            };
            gl.uniform_1_i32(at("u_has_clouds").as_ref(), i32::from(clouds.is_some()));
            gl.uniform_1_i32(at("u_clouds").as_ref(), CLOUDS_UNIT as i32);
            if let Some((c, _)) = clouds {
                gl.uniform_4_f32(at("u_cloud").as_ref(), c.scale, c.x, c.z, c.strength);
            }
            gl.active_texture(gles::TEXTURE0 + CLOUDS_UNIT);
            gl.bind_texture(gles::TEXTURE_2D, clouds.map(|(_, t)| t));
            gl.active_texture(gles::TEXTURE0);
            // Nothing on the map's unit until a MATTER binds its map: the 2D
            // path leaves its integer edge table there, and WebGL 2 refuses a
            // draw whose float sampler reads an integer texture, used or not
            // (INVALID_OPERATION), where desktop GL draws.
            gl.active_texture(gles::TEXTURE0 + MAP_UNIT);
            gl.bind_texture(gles::TEXTURE_2D, None);
            gl.active_texture(gles::TEXTURE0);
            let (water_at, water_colour_at) = (at("u_water"), at("u_water_colour"));
            let waves_at: [_; 4] = core::array::from_fn(|i| at(&format!("u_waves[{i}]")));
            let (model_at, normal_at) = (at("u_model"), at("u_normal"));
            let (tint_at, gloss_at) = (at("u_tint"), at("u_gloss"));
            let (unlit_at, receive_at, has_tex_at) =
                (at("u_unlit"), at("u_receive"), at("u_has_tex"));
            let (blend_at, opacity_at) = (at("u_blend"), at("u_opacity"));
            let vertex_alpha_at = at("u_vertex_alpha");
            let bend_at = at("u_bend");
            bind_joints(p);
            let instanced_at = at("u_instanced");
            let wind_at = at("u_wind");
            // SPEC-L.7.4: with lines, what is lit first, then the lines, then
            // the unlit and what is seen through.
            let inks = layer.toon.filter(|_| lines && !in_mirror);
            let (mut order, inks_at) = scene3d::drawing_order(drawn, inks.is_some());
            from_the_front(&mut order, inks_at, drawn, &lots, &deep);
            for (turn, i) in order.into_iter().map(Some).chain([None]).enumerate() {
                if let Some(t) = inks.filter(|_| turn == inks_at) {
                    let shaft = shafts(layer.look);
                    let exposure = layer.look.map_or(1.0, |l| l.exposure);
                    self.lay_lines(gl, sc, t.ink_rgb, exposure, shaft);
                    gl.use_program(Some(p));
                }
                let Some(i) = i else { break };
                let (d, draw, row, cut, lot) = (&drawn[i], &buffers[i], rows[i], &cuts[i], lots[i]);
                // Water and what is laid over are not in the mirror
                // (SPEC-L.23.1).
                if (in_mirror && (d.water.is_some() || d.blend.is_some())) || lot == Lot::Rest {
                    continue;
                }
                gl.uniform_1_i32(instanced_at.as_ref(), i32::from(lot != Lot::One));
                set_wind(gl, wind_at.as_ref(), layer.wind_for(d));
                gl.uniform_1_i32(vertex_alpha_at.as_ref(), i32::from(d.made.is_some()));
                // SPEC-L.21.1: a CUT's edge.
                set_holes(gl, &cut_at, cut.as_ref().map(|(_, holes)| holes));
                let mesh = d.mesh;
                gl.uniform_1_i32(turned_at.as_ref(), i32::from(d.joints.is_some()));
                gl.uniform_1_i32(bend_at.as_ref(), row);
                let flags = i32::from(mesh.flags);
                // SPEC-H.3.2: a GLASS is laid over the samples, premultiplied,
                // and leaves their depth.
                match d.blend {
                    None => {
                        gl.disable(gles::BLEND);
                        gl.depth_mask(true);
                        gl.uniform_1_i32(blend_at.as_ref(), 0);
                        gl.uniform_1_f32(opacity_at.as_ref(), 1.0);
                    }
                    Some(b) => {
                        gl.enable(gles::BLEND);
                        gl.depth_mask(false);
                        if b.additive {
                            gl.blend_func(gles::ONE, gles::ONE);
                        } else {
                            gl.blend_func(gles::ONE, gles::ONE_MINUS_SRC_ALPHA);
                        }
                        gl.uniform_1_i32(blend_at.as_ref(), if b.additive { 2 } else { 1 });
                        gl.uniform_1_f32(opacity_at.as_ref(), b.opacity);
                    }
                }
                gl.uniform_matrix_4_f32_slice(model_at.as_ref(), false, &mat4(&mesh.matrix));
                gl.uniform_matrix_3_f32_slice(
                    normal_at.as_ref(),
                    false,
                    &normal_cols(&mesh.matrix),
                );
                gl.uniform_3_f32(tint_at.as_ref(), mesh.tint[0], mesh.tint[1], mesh.tint[2]);
                gl.uniform_1_f32(gloss_at.as_ref(), mesh.gloss);
                gl.uniform_1_i32(unlit_at.as_ref(), i32::from(flags & m3::UNLIT != 0));
                gl.uniform_1_i32(receive_at.as_ref(), i32::from(d.receives()));
                gl.uniform_1_i32(has_tex_at.as_ref(), i32::from(d.image.is_some()));
                // SPEC-I.3.6: a lit MESH whose image has a relief.
                let relief = if d.blend.is_none() && flags & m3::UNLIT == 0 {
                    layer.relief_of(mesh.image).unwrap_or(0.0)
                } else {
                    0.0
                };
                gl.uniform_1_f32(relief_at.as_ref(), relief);
                // SPEC-L.11.1: a lit MESH whose image has a RIM.
                let rim = layer
                    .rim_of(mesh.image)
                    .filter(|_| d.blend.is_none() && flags & m3::UNLIT == 0 && d.image.is_some());
                gl.uniform_1_f32(rim_at.as_ref(), rim.map_or(0.0, |r| r.strength));
                // SPEC-L.27.1: a lit MESH whose image has a SHEER.
                let sheer = layer.sheer_of(mesh.image).filter(|_| {
                    d.blend.is_none()
                        && d.water.is_none()
                        && flags & m3::UNLIT == 0
                        && d.image.is_some()
                });
                gl.uniform_1_f32(sheer_at.as_ref(), sheer.unwrap_or(0.0));
                gl.uniform_1_f32(rim_width_at.as_ref(), rim.map_or(1.0, |r| r.width));
                // SPEC-L.15: a WATER's colour, time and waves.
                gl.uniform_1_i32(water_at.as_ref(), i32::from(d.water.is_some()));
                if let Some(wt) = d.water {
                    let c = wt.colour;
                    gl.uniform_3_f32(water_colour_at.as_ref(), c[0], c[1], c[2]);
                    for (w, at) in wt.waves.iter().zip(&waves_at) {
                        let gone = scene3d::wave_phase(w[1], w[3], wt.time);
                        let k = core::f32::consts::TAU / w[1];
                        let way = [k * w[0].cos(), k * w[0].sin()];
                        gl.uniform_4_f32(at.as_ref(), way[0], way[1], w[2], gone);
                    }
                }
                // SPEC-L.19.1: a lit MESH whose image has a MATTER, its map.
                let matter = layer
                    .matter_of(mesh.image)
                    .filter(|_| d.blend.is_none() && flags & m3::UNLIT == 0 && d.image.is_some());
                gl.uniform_1_i32(has_map_at.as_ref(), i32::from(matter.is_some()));
                gl.uniform_1_f32(glow_at.as_ref(), matter.map_or(0.0, |m| m.glow));
                if let Some(m) = matter {
                    let t = self.image(gl, images, m.map, linear)?;
                    gl.active_texture(gles::TEXTURE0 + MAP_UNIT);
                    gl.bind_texture(gles::TEXTURE_2D, Some(t));
                    gl.active_texture(gles::TEXTURE0);
                }
                if d.image.is_some() {
                    let t = self.image(gl, images, mesh.image, linear)?;
                    gl.bind_texture(gles::TEXTURE_2D, Some(t));
                }
                match (lot, instances) {
                    (Lot::Lead(n, base), Some(vbo)) => issue_instanced(gl, draw, n, base, vbo),
                    _ => draw.issue(gl),
                }
            }
            if let (true, Some((f, resolved, _))) = (in_mirror, mirror_frame) {
                // Each pixel the mean of its samples: the colours they got over
                // 4, and how many got one over 4 (SPEC-L.23.1).
                gl.bind_framebuffer(gles::READ_FRAMEBUFFER, Some(f));
                gl.bind_framebuffer(gles::DRAW_FRAMEBUFFER, Some(resolved));
                gl.blit_framebuffer(
                    0,
                    0,
                    w as i32,
                    h as i32,
                    0,
                    0,
                    w as i32,
                    h as i32,
                    gles::COLOR_BUFFER_BIT,
                    gles::NEAREST,
                );
                gl.bind_framebuffer(gles::FRAMEBUFFER, None);
            }
        }
        gl.bind_vertex_array(None);
        gl.disable(gles::DEPTH_TEST);
        gl.disable(gles::BLEND);
        gl.depth_mask(true);
        if let Some(look) = layer.look {
            // The shafts, the glow, the curve and the picture's colour,
            // into the page.
            let shafts = shafts(Some(look));
            // ABI 1.9: the soft part of a FOCUS, from the same pass
            // (SPEC-L.9).
            let focus = layer.focus.filter(|_| layer.focuses()).map(|f| (f, sc.far));
            self.finish_linear(
                gl,
                msaa,
                target,
                w,
                h,
                &look,
                shafts,
                layer.grade.as_ref(),
                focus,
                layer.toon.is_some(),
            )?;
            self.let_go(gl, cache, images);
            return Ok(());
        }
        // The resolve, into the page.
        gl.bind_framebuffer(gles::READ_FRAMEBUFFER, Some(msaa));
        gl.bind_framebuffer(gles::DRAW_FRAMEBUFFER, Some(target));
        gl.blit_framebuffer(
            0,
            0,
            w as i32,
            h as i32,
            0,
            0,
            w as i32,
            h as i32,
            gles::COLOR_BUFFER_BIT,
            gles::NEAREST,
        );
        gl.bind_framebuffer(gles::FRAMEBUFFER, None);
        self.let_go(gl, cache, images);
        Ok(())
    }

    /// Lets go of the buffers of models no longer living in `images`, and of
    /// the textures of the images it has let go (SPEC-9.3.11).
    unsafe fn let_go(&mut self, gl: &dyn gles::Gl, cache: u64, images: &ImageCache) {
        let gone: Vec<(u64, u32)> = self
            .models
            .keys()
            .filter(|(c, id)| *c == cache && images.models.get(*id).is_none())
            .copied()
            .collect();
        for k in gone {
            self.drop_model(gl, k);
        }
        self.images.retain(|(c, id, _), (t, _)| {
            let held = *c != cache || images.get(*id).is_ok();
            if !held {
                gl.delete_texture(*t);
            }
            held
        });
    }

    unsafe fn drop_model(&mut self, gl: &dyn gles::Gl, k: (u64, u32)) {
        if let Some(g) = self.models.remove(&k) {
            gl.delete_vertex_array(g.vao);
            for b in g.buffers {
                gl.delete_buffer(b);
            }
        }
    }

    /// A page frame was drawn, over a layer or not (`layer`). Models and
    /// images not drawn for [`TTL_FRAMES`] of them are let go, whichever
    /// page they are of, and the multisampled frame as soon as a frame has
    /// no layer: a window that has left a 3D page keeps only the programs
    /// and the shadow map (granskning 0037, fynd 2).
    ///
    /// # Safety
    /// `gl` must be current on this thread.
    pub(crate) unsafe fn page_drawn(&mut self, gl: &dyn gles::Gl, layer: bool) {
        self.frame += 1;
        if !layer {
            // Emptied and not deleted: the arrays of every model drawn with
            // it still point to it, and GL keeps a deleted buffer, with all
            // it holds, until the last of them is gone (granskning 0165).
            if let Some(b) = self.instances {
                gl.bind_buffer(gles::ARRAY_BUFFER, Some(b));
                gl.buffer_data_u8_slice(gles::ARRAY_BUFFER, &[], gles::STREAM_DRAW);
                gl.bind_buffer(gles::ARRAY_BUFFER, None);
            }
            if let Some((t, _)) = self.joints.take() {
                gl.delete_texture(t);
            }
            if let Some((vao, vbo)) = self.made.take() {
                gl.delete_vertex_array(vao);
                gl.delete_buffer(vbo);
            }
            if let Some(m) = self.msaa.take() {
                gl.delete_framebuffer(m.fbo);
                for b in m.buffers {
                    gl.delete_renderbuffer(b);
                }
            }
            if let Some(post) = self.post.as_mut() {
                if let Some(t) = post.hdr.take() {
                    Self::drop_target(gl, t);
                }
                for [a, b] in post.levels.drain(..) {
                    Self::drop_target(gl, a);
                    Self::drop_target(gl, b);
                }
                post.size = (0, 0);
                if let Some(sh) = post.shade.as_mut() {
                    Self::drop_shading_pictures(gl, sh);
                }
            }
        }
        let frame = self.frame;
        // A MIRROR's frame is as large as the window's and FAR's map as the
        // first: kept while layers have them, and a while after.
        if !layer || frame - self.mirror_used > TTL_FRAMES {
            if let Some((m, t)) = self.mirror.take() {
                gl.delete_framebuffer(m.fbo);
                for b in m.buffers {
                    gl.delete_renderbuffer(b);
                }
                Self::drop_target(gl, t);
            }
        }
        if !layer || frame - self.far_used > TTL_FRAMES {
            if let Some((t, f)) = self.far_map.take() {
                gl.delete_framebuffer(f);
                gl.delete_texture(t);
            }
        }
        let stale: Vec<(u64, u32)> = self
            .models
            .iter()
            .filter(|(_, g)| frame - g.used > TTL_FRAMES)
            .map(|(k, _)| *k)
            .collect();
        for k in stale {
            self.drop_model(gl, k);
        }
        let stale: Vec<(u64, u16, bool)> = self
            .images
            .iter()
            .filter(|(_, (_, used))| frame - used > TTL_FRAMES)
            .map(|(k, _)| *k)
            .collect();
        for k in stale {
            if let Some((t, _)) = self.images.remove(&k) {
                gl.delete_texture(t);
            }
        }
    }

    /// How many models and images have buffers, and whether the
    /// multisampled frame is held: for the tests.
    pub(crate) fn held(&self) -> (usize, usize, bool) {
        (self.models.len(), self.images.len(), self.msaa.is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-L.17.1: a `MANY`'s instances are each a `MESH`; the GPU draws a
    /// run of them in one call, with each instance's matrix, normal matrix
    /// and tint from a buffer. A `MESH` beside them, and a `MANY` of one,
    /// are drawn alone.
    #[test]
    fn spec_l_17_1_a_manys_instances_are_drawn_in_one_call() {
        use vy_dl::{Many, Mesh, Op, Scene};
        let mut images = crate::ImageCache::empty(0);
        let model = crate::Model {
            positions: vec![[0.0, 0.0, 1.0], [1.0, 0.0, 1.0], [0.0, 1.0, 1.0]],
            normals: vec![[0.0, 0.0, -1.0]; 3],
            uvs: vec![[0.0, 0.0]; 3],
            colors: vec![[255; 3]; 3],
            len: 8 + 36 * 3 + 2 * 3,
            skin: None,
            indices: vec![0, 1, 2],
        };
        images.models.add(model).unwrap();
        let id = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
        let at = |x: f32| [1.0, 0.0, 0.0, x, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
        let many = |n: usize| {
            Op::Many(Many {
                model: 1,
                image: 0,
                gloss: 0.0,
                flags: 6,
                instances: (0..n).map(|k| (at(k as f32), [1.0, 0.5, 0.25])).collect(),
            })
        };
        let scene = Scene {
            view: id,
            focal: 32.0,
            centre: [16.0, 16.0],
            near: 0.5,
            far: 100.0,
            sun_dir: [0.0, 1.0, 0.0],
            sun: [1.0; 3],
            sky: [0.5; 3],
            ground: [0.5; 3],
            fog: [0.0; 3],
            fog_start: 50.0,
            fog_full: 60.0,
            fog_most: 0.0,
            shadow_centre: [0.0; 3],
            shadow_radius: 10.0,
            shadow_reach: 20.0,
            clear: [0.0; 3],
        };
        let mesh = Op::Mesh(Mesh {
            model: 1,
            matrix: id,
            image: 0,
            tint: [1.0; 3],
            gloss: 0.0,
            flags: 6,
        });
        let ops = [Op::Scene(scene), mesh, many(3), many(1)];
        let layer = scene3d::layer(&ops, &images).unwrap();
        let still = vec![0.0; layer.meshes.len()];
        let (lots, data) = lots(&layer.meshes, &still);
        assert_eq!(
            lots,
            [Lot::One, Lot::Lead(3, 0), Lot::Rest, Lot::Rest, Lot::One]
        );
        assert_eq!(data.len(), 3 * INSTANCE_FLOATS);
        // The second instance: its matrix's rows, its normal matrix's
        // columns and its tint.
        let second = &data[INSTANCE_FLOATS..2 * INSTANCE_FLOATS];
        assert_eq!(&second[..12], &at(1.0));
        assert_eq!(&second[12..21], &normal_cols(&at(1.0)));
        assert_eq!(&second[21..], &[1.0, 0.5, 0.25]);
        assert!(INSTANCE.contains("in vec3 in_tint;"));
        assert_eq!(ATTRIBUTES[INSTANCE_AT as usize], "in_m0");
    }

    /// SPEC-D.7.4, SPEC-D.7.5: the numbers of the frozen rules that the
    /// graphics card's program holds itself, and is not handed, are the
    /// ones of `vy_abi::m3`: the exponent of the highlight, and the 3 x 3
    /// texels of the shadow and their ninth. (The offset and the margin
    /// are handed to it, from the reference's own; the four samples are
    /// GL's, and `vy-shell`'s GL tests hold the picture to the
    /// reference's.)
    #[test]
    fn spec_d_7_5_the_program_has_the_numbers_of_the_rules() {
        let (base, by_gloss) = m3::GLOSS_EXPONENT;
        assert!(
            FRAGMENT.contains(&format!("{base:.1} + {by_gloss:.1} * gloss")),
            "the exponent of the highlight"
        );
        // Three texels a side, the first two as one reading between them
        // that counts twice, and the third for itself.
        let reach = (m3::SHADOW_TAPS / 2) as f32;
        let (pair, last) = (reach - 0.5, reach);
        assert!(
            FRAGMENT.contains(&format!("vec4(at - {pair:.1}, at + {last:.1})")),
            "the texels round the point"
        );
        let texels = (m3::SHADOW_TAPS * m3::SHADOW_TAPS) as f32;
        assert!(FRAGMENT.contains(&format!(
            "+ textureLod(map, vec3(q.zw, z), 0.0)) / {texels:.1};"
        )));
        assert_eq!(SIDE, 2048);
    }

    /// Granskning 0150, fynd 4: the programs read the joints' texture
    /// with the width it is made with, and the 65 536 joints of a list
    /// fill at most its 256 rows of 768 texels, 3 MiB.
    #[test]
    fn spec_l_3_1_the_joints_lie_packed_in_their_texture() {
        assert!(BEND.contains(&format!("const int JOINT_TEXELS = {JOINT_TEXELS};")));
        assert_eq!((JOINT_TEXELS, JOINT_ROWS), (768, 256));
        assert_eq!(
            JOINT_TEXELS as u32 * JOINT_ROWS as u32,
            3 * m3::MAX_LIST_JOINTS
        );
        assert_eq!(JOINT_TEXELS as usize * JOINT_ROWS as usize * 16, 3 << 20);
    }
}
