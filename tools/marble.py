"""Paints the marble for the website's headline: a tile that repeats without a seam. python tools/marble.py"""
import numpy as np
from PIL import Image

W, H = 1024, 512
rng = np.random.default_rng(8)
y, x = np.mgrid[0:H, 0:W].astype(np.float32)
u, v = x / W, y / H


def noise(cells_x, cells_y):
    """Smooth noise that wraps round on both sides."""
    g = rng.random((cells_y, cells_x), dtype=np.float32)
    fx, fy = u * cells_x, v * cells_y
    ix, iy = np.floor(fx).astype(int), np.floor(fy).astype(int)
    tx, ty = fx - ix, fy - iy
    tx, ty = tx * tx * (3 - 2 * tx), ty * ty * (3 - 2 * ty)
    at = lambda a, b: g[b % cells_y, a % cells_x]
    return (at(ix, iy) * (1 - tx) + at(ix + 1, iy) * tx) * (1 - ty) + (at(ix, iy + 1) * (1 - tx) + at(ix + 1, iy + 1) * tx) * ty


def cloud(cells):
    return sum(noise(cells * 2 * 2**i, cells * 2**i) * 0.5**i for i in range(5)) / 1.94


def roll(a, dx, dy):
    """Bend a wrapping picture by another."""
    return a[(y + dy * H).astype(int) % H, (x + dx * W).astype(int) % W]


bend, bend2, base = cloud(2) - 0.5, cloud(2) - 0.5, cloud(3)
flow = roll(roll(base, bend * 0.5, bend2 * 0.9), bend2 * 0.35, bend * 0.6)
flow = (flow - flow.min()) / (flow.max() - flow.min())
veins = np.abs(np.sin(flow * 20 + bend * 6))
inks = np.array([[0x21, 0, 0], [0x9C, 0x43, 0], [0xFF, 0, 0x22], [0xFF, 0, 0x22], [0xFF, 0xFF, 0xFF]], np.float32)
stops = [0.0, 0.2, 0.42, 0.74, 0.95]
out = np.stack([np.interp(veins, stops, inks[:, c]) for c in range(3)], -1)
Image.fromarray(out.astype(np.uint8)).resize((512, 256), Image.LANCZOS).save("site/media/marble.webp", quality=52, method=6)
