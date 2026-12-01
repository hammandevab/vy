"""The 3D layer of docs/3d-lager/README.md in OpenGL, and nothing more: draws the facit.

The shaders in shaders/ are the client's own and fixed: rules 7 (light), 8 (shadow) and
9 (fog) are in them line by line. The page (modeller.py) sends only models, images,
matrices, materials and the values of a frame.
"""

import os
import sys
import time

import moderngl
import numpy as np
from PIL import Image

import modeller

HERE = os.path.dirname(os.path.abspath(__file__))


def shader(name):
    """The shaders are files in shaders/, so that the test for Windows has exactly the same."""
    with open(os.path.join(HERE, "shaders", name), encoding="utf-8") as f:
        return f.read()


SHADOW_SIZE = 2048
NEAR, FAR = 0.3, 900.0


def mat4(m34):
    m = np.eye(4, dtype=np.float32)
    m[:3, :4] = m34
    return m


def gl(m):
    return np.ascontiguousarray(np.asarray(m, np.float32).T).tobytes()


def main(world, out, stats_out, view="hopp"):
    frame, draws, textures = modeller.build(world, view)
    W, H = int(frame["size"][0]), int(frame["size"][1])
    ctx = moderngl.create_standalone_context(backend="egl")
    renderer = ctx.info["GL_RENDERER"]

    # The camera as in Hopp: tilted down by sine 8/17, focal length and centre in pixels.
    sin, cos = frame["tilt"]
    eye = np.array(frame["eye"], np.float32)
    yaw = frame.get("yaw", 0.0)
    Ry = np.array([[np.cos(yaw), 0, -np.sin(yaw)], [0, 1, 0], [np.sin(yaw), 0, np.cos(yaw)]], np.float32)
    R = np.array([[1, 0, 0], [0, cos, sin], [0, -sin, cos]], np.float32) @ Ry
    view = np.eye(4, dtype=np.float32)
    view[:3, :3] = R
    view[:3, 3] = -R @ eye
    f, (cx, cy) = frame["focal"], frame["centre"]
    proj = np.array([
        [2 * f / W, 0, 2 * cx / W - 1, 0],
        [0, 2 * f / H, 1 - 2 * cy / H, 0],
        [0, 0, (FAR + NEAR) / (FAR - NEAR), -2 * FAR * NEAR / (FAR - NEAR)],
        [0, 0, 1, 0],
    ], np.float32)

    # The sun's shadow map over the shadow area (rule 8): 80 either way along the sun.
    l = np.array(frame["sun_dir"], np.float64)
    l /= np.linalg.norm(l)
    fwd = -l
    right = np.cross(fwd, [0, 1, 0])
    right /= np.linalg.norm(right)
    up = np.cross(right, fwd)
    c = np.array(frame["shadow_area"]["centre"], np.float64)
    rad = frame["shadow_area"]["radius"]
    reach = 80.0
    light = np.eye(4)
    light[0, :3], light[0, 3] = right / rad, -right @ c / rad
    light[1, :3], light[1, 3] = up / rad, -up @ c / rad
    light[2, :3], light[2, 3] = fwd / reach, -fwd @ c / reach

    prog = ctx.program(vertex_shader=shader("lager.vert"), fragment_shader=shader("lager.frag"))
    sprog = ctx.program(vertex_shader=shader("skugga.vert"), fragment_shader=shader("skugga.frag"))

    texs = {}
    tex_bytes = 0
    for name, img in textures.items():
        h, w = img.shape[:2]
        assert w == h and w & (w - 1) == 0 and w <= 1024, name
        data = (img * 255 + 0.5).astype(np.uint8)
        t = ctx.texture((w, h), 3, data.tobytes())
        # Rule 2: the client makes the smaller sizes itself, each pixel the rounded
        # mean of 2 x 2 in the size above, not the driver.
        t.build_mipmaps()
        for level, smaller in enumerate(modeller.mip_levels(data)[1:], start=1):
            t.write(smaller.tobytes(), level=level)
        t.filter = (moderngl.LINEAR_MIPMAP_LINEAR, moderngl.LINEAR)
        t.repeat_x = t.repeat_y = True
        t.anisotropy = 1.0
        texs[name] = t
        tex_bytes += w * h * 4 * 4 // 3

    objects = []
    tris = verts = 0
    for name, mesh, M, mat in draws:
        V, I = mesh.arrays()
        assert len(V) <= 65536, name  # rule 1
        vbo = ctx.buffer(V.tobytes())
        ibo = ctx.buffer(I.tobytes())
        vao = ctx.vertex_array(prog, [(vbo, "3f 3f 2f 4f", "in_pos", "in_norm", "in_uv", "in_col")], ibo)
        svao = ctx.vertex_array(sprog, [(vbo, "3f 36x", "in_pos")], ibo)
        M4 = mat4(M)
        Nm = np.linalg.inv(M4[:3, :3]).T
        objects.append((name, vao, svao, M4, Nm, mat))
        tris += mesh.triangles()
        verts += len(V)

    start = time.perf_counter()
    # The shadow map; an unlit draw casts none (rule 4).
    shadow_tex = ctx.depth_texture((SHADOW_SIZE, SHADOW_SIZE))
    shadow_tex.compare_func = ""
    shadow_tex.filter = (moderngl.NEAREST, moderngl.NEAREST)
    sfbo = ctx.framebuffer(depth_attachment=shadow_tex)
    sfbo.use()
    sfbo.clear(depth=1.0)
    ctx.enable(moderngl.DEPTH_TEST)
    ctx.disable(moderngl.CULL_FACE)
    sprog["u_light"].write(gl(light))
    casters = 0
    for name, vao, svao, M4, Nm, mat in objects:
        if mat.get("shadow", True) and not mat.get("unlit", False):
            sprog["u_model"].write(gl(M4))
            svao.render()
            casters += 1

    # The frame, 4 x multisampled (rule 6), both sides of every triangle drawn (rule 5).
    color = ctx.renderbuffer((W, H), 4, samples=4)
    depth = ctx.depth_renderbuffer((W, H), samples=4)
    fbo = ctx.framebuffer(color_attachments=[color], depth_attachment=depth)
    fbo.use()
    fbo.clear(*frame["clear"], 1.0, depth=1.0)
    prog["u_view"].write(gl(view))
    prog["u_proj"].write(gl(proj))
    prog["u_light"].write(gl(light))
    prog["u_sun_dir"].value = tuple(l)
    prog["u_sun"].value = tuple(frame["sun"])
    prog["u_sky"].value = tuple(frame["sky"])
    prog["u_ground"].value = tuple(frame["ground"])
    prog["u_eye"].value = tuple(eye.tolist())
    prog["u_fog"].value = tuple(frame["fog"]["colour"])
    prog["u_fog_start"].value = frame["fog"]["start"]
    prog["u_fog_full"].value = frame["fog"]["full"]
    prog["u_fog_most"].value = frame["fog"]["most"]
    shadow_tex.use(1)
    prog["u_shadow"].value = 1
    prog["u_tex"].value = 0
    for name, vao, svao, M4, Nm, mat in objects:
        prog["u_model"].write(gl(M4))
        prog["u_normal"].write(gl(Nm))
        prog["u_tint"].value = tuple(mat.get("tint", (1.0, 1.0, 1.0)))
        prog["u_gloss"].value = float(mat.get("gloss", 0.0))
        prog["u_unlit"].value = bool(mat.get("unlit", False))
        prog["u_receive"].value = bool(mat.get("receive", True))
        tex = mat.get("texture")
        prog["u_has_tex"].value = tex is not None
        if tex:
            texs[tex].use(0)
        vao.render()
    resolved = ctx.framebuffer(color_attachments=[ctx.renderbuffer((W, H), 4)])
    ctx.copy_framebuffer(resolved, fbo)
    data = resolved.read(components=3)
    took = time.perf_counter() - start
    img = np.frombuffer(data, np.uint8).reshape(H, W, 3)[::-1]
    Image.fromarray(img).save(out)

    largest = max(m.vertices() for _, m, _, _ in draws)
    lines = [
        f"renderer: {renderer}",
        f"draws: {len(draws)} ({casters} cast shadows)",
        f"triangles: {tris}",
        f"vertices: {verts}; largest model {largest}",
        f"images: {len(textures)}, {tex_bytes / 1e6:.2f} MB decoded with their smaller sizes",
        f"shadow + frame on the CPU (llvmpipe): {took * 1000:.0f} ms",
    ]
    lines += [f"  {name}: {m.triangles()} triangles, {m.vertices()} vertices" for name, m, _, _ in draws]
    if stats_out:
        with open(stats_out, "w", encoding="utf-8") as s:
            s.write("\n".join(lines) + "\n")
    print("\n".join(lines[:6]))


if __name__ == "__main__":
    # Without arguments: the facit of both views, in docs/3d-lager/facit.
    if len(sys.argv) == 1:
        facit = os.path.join(HERE, "..", "..", "docs", "3d-lager", "facit")
        world = os.path.join(HERE, "world.json")
        main(world, os.path.join(facit, "hopp.png"), None, "hopp")
        main(world, os.path.join(facit, "nara.png"), None, "near")
    else:
        main(sys.argv[1], sys.argv[2], sys.argv[3], *(sys.argv[4:5]))
