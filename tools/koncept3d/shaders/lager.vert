#version 330
uniform mat4 u_model;
uniform mat3 u_normal;
uniform mat4 u_view;
uniform mat4 u_proj;
uniform mat4 u_light;
in vec3 in_pos;
in vec3 in_norm;
in vec2 in_uv;
in vec4 in_col;
out vec3 v_world;
out vec3 v_norm;
out vec2 v_uv;
out vec3 v_col;
out float v_depth;
void main() {
    vec4 wp = u_model * vec4(in_pos, 1.0);
    vec4 e = u_view * wp;
    v_world = wp.xyz;
    v_norm = u_normal * in_norm;
    v_uv = in_uv;
    v_col = in_col.rgb;
    v_depth = e.z;
    gl_Position = u_proj * e;
}
