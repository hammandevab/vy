#!/usr/bin/env python3
"""VyberWebs märke, ritat en gång: ett V som är två öppna sidor, och en sol som går upp mellan dem.

"Vy" är det man ser. Märket är vårt eget och ritas här ur några få punkter; allt annat i
assets/logga/ är gjort av den här filen, så ändra här och kör den:

    python3 tools/logga/gor.py

Kräver Pillow. Skriver vy.svg, vy-512.png, vy.ico (16 till 256), vy.res (ikonen och
programmets uppgifter för Windows, som crates/vy-shell länkar in) och installerarens två bilder.
"""

import struct
from pathlib import Path

from PIL import Image, ImageDraw

HERE = Path(__file__).resolve().parent.parent.parent / "assets/logga"
DEEP, GREEN, LIGHT, PAPER, SUN = "#123c2c", "#1f5f45", "#cfe0d2", "#f6efdf", "#f2b441"
SIDE = 512
CORNER = 112
LEFT = [(58, 104), (194, 104), (256, 268), (256, 446)]
RIGHT = [(454, 104), (318, 104), (256, 268), (256, 446)]
DISC = (256, 158, 74)
SIZES = [16, 24, 32, 48, 256]


def svg() -> str:
    p = lambda pts: " ".join(f"{x},{y}" for x, y in pts)
    x, y, r = DISC
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {SIDE} {SIDE}">'
        f'<rect width="{SIDE}" height="{SIDE}" rx="{CORNER}" fill="{DEEP}"/>'
        f'<circle cx="{x}" cy="{y}" r="{r}" fill="{SUN}"/>'
        f'<polygon points="{p(LEFT)}" fill="{PAPER}"/><polygon points="{p(RIGHT)}" fill="{LIGHT}"/></svg>\n'
    )


def mark(size: int) -> Image.Image:
    """The mark at `size` pixels, drawn eight times as large and brought down."""
    k = 8 if size <= 128 else 4
    s = size * k / SIDE
    img = Image.new("RGBA", (size * k, size * k), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    at = lambda pts: [(x * s, y * s) for x, y in pts]
    d.rounded_rectangle([0, 0, size * k - 1, size * k - 1], CORNER * s, fill=DEEP)
    x, y, r = DISC
    d.ellipse([(x - r) * s, (y - r) * s, (x + r) * s, (y + r) * s], fill=SUN)
    d.polygon(at(LEFT), fill=PAPER)
    d.polygon(at(RIGHT), fill=LIGHT)
    return img.resize((size, size), Image.LANCZOS)


def view(w: int, h: int) -> Image.Image:
    """What the mark is a sign of: a valley with the sun in it."""
    k = 4
    img = Image.new("RGB", (w * k, h * k), PAPER)
    d = ImageDraw.Draw(img)
    W, H = w * k, h * k
    r = 0.21 * min(W, H)
    d.ellipse([W * 0.5 - r, H * 0.36 - r, W * 0.5 + r, H * 0.36 + r], fill=SUN)
    for colour, pts in [
        ("#a9c7b0", [(0, 0.52), (0.3, 0.44), (0.62, 0.62), (1, 0.42), (1, 1), (0, 1)]),
        (GREEN, [(0, 0.40), (0.62, 0.86), (0.62, 1), (0, 1)]),
        (DEEP, [(1, 0.46), (0.34, 0.90), (0.30, 1), (1, 1)]),
    ]:
        d.polygon([(x * W, y * H) for x, y in pts], fill=colour)
    return img.resize((w, h), Image.LANCZOS)


def ico(images: list[Image.Image]) -> list[bytes]:
    """Each picture as an icon file holds it: a PNG at 256, bitmaps below, which every Windows reads."""
    out = []
    for img in images:
        n = img.width
        if n == 256:
            import io

            b = io.BytesIO()
            img.save(b, "PNG")
            out.append(b.getvalue())
            continue
        px = img.load()
        head = struct.pack("<IiiHHIIiiII", 40, n, 2 * n, 1, 32, 0, 0, 0, 0, 0, 0)
        rows = b"".join(
            bytes([px[x, y][2], px[x, y][1], px[x, y][0], px[x, y][3]]) for y in range(n - 1, -1, -1) for x in range(n)
        )
        mask = b"\0" * (((n + 31) // 32) * 4 * n)
        out.append(head + rows + mask)
    return out


def entry(img: Image.Image, data: bytes) -> bytes:
    n = img.width % 256
    return struct.pack("<BBBBHHI", n, n, 0, 0, 1, 32, len(data))


def resource(kind: int, name: int, data: bytes, lang: int = 0x041D) -> bytes:
    """One resource of a .res file (its type and name as numbers)."""
    head = struct.pack("<HHHHIHHII", 0xFFFF, kind, 0xFFFF, name, 0, 0x1030, lang, 0, 0)
    size = 8 + len(head)
    return struct.pack("<II", len(data), size) + head + data + b"\0" * (-len(data) % 4)


def version_info(version: str) -> bytes:
    """What Windows shows of the program: its name, and whose it is."""

    def block(key: str, value: bytes, kind: int, length: int, inside: bytes = b"") -> bytes:
        k = key.encode("utf-16le") + b"\0\0"
        body = k + b"\0" * (-(6 + len(k)) % 4) + value
        if inside:
            body += b"\0" * (-(6 + len(body)) % 4) + inside
        return struct.pack("<HHH", 6 + len(body), length, kind) + body

    def joined(blocks: list[bytes]) -> bytes:
        out = b""
        for b in blocks:
            out += b"\0" * (-len(out) % 4) + b
        return out

    n = [int(x) for x in version.split(".")] + [0]
    fixed = struct.pack(
        "<IIIIIIIIIIIII", 0xFEEF04BD, 0x10000, n[0] << 16 | n[1], n[2] << 16 | n[3], n[0] << 16 | n[1],
        n[2] << 16 | n[3], 0x3F, 0, 0x40004, 1, 0, 0, 0,
    )
    words = {
        "CompanyName": "Viberand AB", "FileDescription": "VyberWeb", "ProductName": "VyberWeb",
        "OriginalFilename": "VyberWeb.exe", "FileVersion": version, "ProductVersion": version,
    }
    text = lambda s: s.encode("utf-16le") + b"\0\0"
    table = block("041D04B0", b"", 1, 0, joined([block(k, text(v), 1, len(v) + 1) for k, v in words.items()]))
    trans = block("Translation", struct.pack("<HH", 0x041D, 0x04B0), 0, 4)
    inside = joined([block("StringFileInfo", b"", 1, 0, table), block("VarFileInfo", b"", 1, 0, trans)])
    return block("VS_VERSION_INFO", fixed, 0, len(fixed), inside)


def main() -> None:
    HERE.mkdir(parents=True, exist_ok=True)
    (HERE / "vy.svg").write_text(svg(), encoding="utf-8")
    mark(512).save(HERE / "vy-512.png", optimize=True)
    images = [mark(n) for n in SIZES]
    data = ico(images)
    at = 6 + 16 * len(images)
    head = struct.pack("<HHH", 0, 1, len(images))
    for img, b in zip(images, data):
        head += entry(img, b) + struct.pack("<I", at)
        at += len(b)
    (HERE / "vy.ico").write_bytes(head + b"".join(data))
    cargo = (HERE.parent.parent / "Cargo.toml").read_text(encoding="utf-8")
    version = cargo.split("[workspace.package]")[1].split('version = "')[1].split('"')[0]
    res = resource(0, 0, b"").replace(struct.pack("<H", 0x1030), b"\0\0").replace(struct.pack("<H", 0x041D), b"\0\0")
    group = struct.pack("<HHH", 0, 1, len(images))
    for i, (img, b) in enumerate(zip(images, data), 1):
        res += resource(3, i, b)
        group += entry(img, b) + struct.pack("<H", i)
    res += resource(14, 1, group) + resource(16, 1, version_info(version))
    (HERE / "vy.res").write_bytes(res)
    view(328, 628).save(HERE / "installera-sida.bmp")
    row = Image.new("RGB", (300, 114), "#ffffff")
    m = mark(82)
    row.paste(m, (300 - 82 - 16, 16), m)
    row.save(HERE / "installera-rad.bmp")
    for f in sorted(HERE.iterdir()):
        print(f"{f.name}: {f.stat().st_size} bytes")


if __name__ == "__main__":
    main()
