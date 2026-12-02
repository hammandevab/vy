"""Writes the five images of modules/hopp3d/res/ from modeller.textures().

The images are the ones the concept and the facit were drawn with: each
channel is (v * 255 + 0.5) truncated, v the script's float32 value in 0..1,
stored as an RGB PNG with Pillow's smallest encoding (optimize).
Run from anywhere: python3 tools/koncept3d/bilder.py
"""

import os
import sys

import numpy as np
from PIL import Image

here = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, here)
import modeller  # noqa: E402

out = os.path.join(here, "..", "..", "modules", "hopp3d", "res")


def main():
    os.makedirs(out, exist_ok=True)
    for name, img in modeller.textures().items():
        rgb = (np.asarray(img) * 255 + 0.5).astype(np.uint8)
        path = os.path.normpath(os.path.join(out, name + ".png"))
        Image.fromarray(rgb, "RGB").save(path, optimize=True)
        print(f"{path}: {rgb.shape[1]}x{rgb.shape[0]}")


if __name__ == "__main__":
    main()
