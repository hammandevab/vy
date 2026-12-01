#version 330
uniform mat4 u_model;
uniform mat4 u_light;
in vec3 in_pos;
void main() {
    gl_Position = u_light * u_model * vec4(in_pos, 1.0);
}
