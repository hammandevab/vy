"""Writes scen.bin: the models, images, draws and cameras of the facit, for the 3D
test (prov/). prov/src/scene.rs reads it; everything is little-endian.

    b"VY3DSCEN", u32 1
    u32 width, u32 height, f32 focal length, f32 centre x, f32 centre y
    two cameras (Hopp's, the close view): f32 eye[3], f32 tilt sin, cos, f32 yaw
    f32 sun direction[3], sun[3], sky[3], ground[3], fog colour[3], start, full, most
    f32 shadow area centre[3], radius, f32 clear[3], f32 the figure's foot[3]
    u32 images; each: u8 name length, name, u32 side, side*side*3 bytes RGB
    u32 draws; each: u16 name length, name, u32 vertices, u32 indices,
        f32 matrix[12] (3 x 4, row by row), i32 image (-1: none), f32 tint[3],
        f32 gloss, u32 flags (1 unlit, 2 casts a shadow, 4 receives shadows, 8 figure),
        vertices * 12 f32 (position, normal, image coordinate, colour), indices u32

The figure's parts have the matrix of Hopp's camera; the test turns them itself in the
close view, as modeller.py does (half a turn about the foot).
"""

import os
import struct
import sys

import numpy as np

import modeller

HERE = os.path.dirname(os.path.abspath(__file__))


def f32(*v):
    return struct.pack(f"<{len(v)}f", *[float(x) for x in v])


def write(out):
    world = os.path.join(HERE, "world.json")
    frame, draws, textures = modeller.build(world, "hopp")
    near, _, _ = modeller.build(world, "near")
    b = bytearray(b"VY3DSCEN") + struct.pack("<I", 1)
    b += struct.pack("<II", int(frame["size"][0]), int(frame["size"][1]))
    b += f32(frame["focal"], *frame["centre"])
    for fr in (frame, near):
        b += f32(*fr["eye"], *fr["tilt"], fr["yaw"])
    fog = frame["fog"]
    b += f32(*frame["sun_dir"], *frame["sun"], *frame["sky"], *frame["ground"])
    b += f32(*fog["colour"], fog["start"], fog["full"], fog["most"])
    area = frame["shadow_area"]
    b += f32(*area["centre"], area["radius"], *frame["clear"])
    b += f32(*frame["figure"])
    names = list(textures)
    b += struct.pack("<I", len(names))
    for name in names:
        img = textures[name]
        side = img.shape[0]
        data = (img * 255 + 0.5).astype(np.uint8)
        b += struct.pack("<B", len(name.encode())) + name.encode()
        b += struct.pack("<I", side) + data.tobytes()
    b += struct.pack("<I", len(draws))
    for name, mesh, M, mat in draws:
        V, I = mesh.arrays()
        assert len(V) <= 65536, name
        flags = (1 if mat.get("unlit") else 0) | (2 if mat.get("shadow", True) and not mat.get("unlit") else 0)
        flags |= 4 if mat.get("receive", True) else 0
        flags |= 8 if name.startswith("figure:") else 0
        tex = names.index(mat["texture"]) if mat.get("texture") else -1
        nm = name.encode()
        b += struct.pack("<H", len(nm)) + nm
        b += struct.pack("<II", len(V), I.size)
        b += f32(*np.asarray(M, np.float32).reshape(-1))
        b += struct.pack("<i", tex)
        b += f32(*mat.get("tint", (1.0, 1.0, 1.0)), mat.get("gloss", 0.0))
        b += struct.pack("<I", flags)
        b += V.astype("<f4").tobytes() + I.astype("<u4").tobytes()
    with open(out, "wb") as f:
        f.write(b)
    print(f"wrote {out}: {len(b) / 1e6:.1f} MB, {len(draws)} draws")


if __name__ == "__main__":
    write(sys.argv[1] if len(sys.argv) > 1 else "scen.bin")
