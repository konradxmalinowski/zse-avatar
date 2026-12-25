"""Makes wide.jpg next to every portrait.jpg: the wall and the shoulders continue sideways, so the character can fill a
window of any shape. Needs opencv-python-headless. Usage: python tools/characters/widen.py"""
from pathlib import Path

import cv2
import numpy as np

SIDE = 832  # added on each side, as wide as the portrait itself
# Row where the body meets the left and right edge of the portrait, slope of the shoulder there, and its rounding.
BODY = {"konrad": ((796, 739), 0.42, 0.0009), "android": ((906, 922), 0.12, 0.0022)}


def widen(p: np.ndarray, body: tuple[int, int], slope: float, curve: float) -> np.ndarray:
    h, w = p.shape[:2]
    out = np.zeros((h, w + 2 * SIDE, 3), np.float32)
    out[:, SIDE : SIDE + w] = p
    ys = np.arange(h, dtype=np.float32)
    for right in (False, True):
        cut = body[right]
        col = (p[:, -8:] if right else p[:, :8]).astype(np.float32).mean(1)
        # The wall fades into its own smooth gradient; stripes of the edge column would show.
        good = ys < cut - 14
        fit = np.stack([np.polyval(np.polyfit(ys[good], col[good, k], 2), np.minimum(ys, cut)) for k in range(3)], 1)
        near = cv2.GaussianBlur(col[: cut - 8].reshape(-1, 1, 3), (1, 61), 14).reshape(-1, 3)
        near = np.concatenate([near, np.repeat(near[-1:], h - len(near), 0)])
        cloth = col[cut + 4 :]
        soft = cv2.GaussianBlur(cloth.reshape(-1, 1, 3), (1, 31), 6).reshape(-1, 3)
        for d in range(1, SIDE + 1):
            t = min(d / 260, 1.0)
            t = t * t * (3 - 2 * t)
            wall = near * (1 - t) + fit * t
            deep = ys - slope * d - curve * d * d - cut - 4
            s = min(d / 30, 1.0)
            c = cloth * (1 - s) + soft * s
            skin = np.stack([np.interp(deep, np.arange(len(c)), c[:, k]) for k in range(3)], 1)
            m = np.clip(deep / 2.5 + 0.5, 0, 1)[:, None]
            out[:, SIDE + w - 1 + d if right else SIDE - d] = wall * (1 - m) + skin * m
    # A little grain hides the steps of the gradient.
    out[:, :SIDE] += np.random.default_rng(1).normal(0, 1.2, (h, SIDE, 1))
    out[:, SIDE + w :] += np.random.default_rng(2).normal(0, 1.2, (h, SIDE, 1))
    return np.clip(out, 0, 255).astype(np.uint8)


if __name__ == "__main__":
    root = Path(__file__).resolve().parents[2] / "assets/characters"
    for name, (body, slope, curve) in BODY.items():
        wide = widen(cv2.imread(str(root / name / "portrait.jpg")), body, slope, curve)
        cv2.imwrite(str(root / name / "wide.jpg"), wide, [cv2.IMWRITE_JPEG_QUALITY, 88])
