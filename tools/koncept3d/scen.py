"""Skriver scen.bin: samma modeller, bilder, ritningar och kameror som facit, för
3D-provet (prov/). Formatet läses av prov/src/scene.rs; allt är little-endian.

    b"VY3DSCEN", u32 1
    u32 bredd, u32 höjd, f32 brännvidd, f32 centrum x, f32 centrum y
    två kameror (Hopps, närbilden): f32 öga[3], f32 lutning sin, cos, f32 vridning
    f32 sol riktning[3], sol[3], himmel[3], mark[3], dimma färg[3], början, full, mest
    f32 skuggområde mitt[3], radie, f32 bakgrund[3], f32 figurens fot[3]
    u32 antal bilder; var och en: u8 namnlängd, namn, u32 sida, sida*sida*3 byte RGB
    u32 antal ritningar; var och en: u16 namnlängd, namn, u32 hörn, u32 index,
        f32 matris[12] (3 x 4, rad för rad), i32 bild (-1: ingen), f32 färgton[3],
        f32 glans, u32 flaggor (1 olyst, 2 kastar skugga, 4 tar emot skugga, 8 figuren),
        hörn * 12 f32 (läge, normal, bildkoordinat, färg), index u32

Figurens delar har matrisen för Hopps kamera; provet vrider dem själv i närbilden,
som modeller.py gör (en halv varv kring foten).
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
    near, _, _ = modeller.build(world, "nara")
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
        flags |= 8 if name.startswith("figuren:") else 0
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
