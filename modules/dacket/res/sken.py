"""The lantern's map for MATTER (SPEC-L.18): blue where its glass glows.

    python3 -I sken.py lykta-0.png lykta-sken.png
"""
import sys
import numpy as np
from PIL import Image
src, out = sys.argv[1], sys.argv[2]
a = np.asarray(Image.open(src).convert("RGB")).astype(np.float32) / 255.0
r, g, b = a[..., 0], a[..., 1], a[..., 2]
bright = 0.2126 * r + 0.7152 * g + 0.0722 * b
warm = (r > 0.85) & (g > 0.55) & (b < 0.75)
glow = np.clip((bright - 0.62) / 0.2, 0.0, 1.0) * warm
m = np.zeros_like(a)
m[..., 2] = glow
img = Image.fromarray((m * 255 + 0.5).astype(np.uint8), "RGB").resize((256, 256), Image.LANCZOS)
img.save(out)
print(out, f"{glow.mean():.3f} of it glows")
