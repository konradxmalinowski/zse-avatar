"""Repaint only the mouth of the avatar portrait (relaxed, slightly parted lips), the identity stays the same.
Wav2Lip animates mouths much more visibly when the reference mouth is not a tight closed smile."""
import pickle, sys
from pathlib import Path
import numpy as np, torch
from PIL import Image, ImageDraw, ImageFilter
from diffusers import StableDiffusionXLInpaintPipeline

SRC = Path.home() / "zse-avatar/avatar_src/portrait_1002.png"
OUT = Path.home() / "zse-avatar/avatar_src"
coords = pickle.load(open(Path.home() / "zse-avatar/LiveTalking/data/avatars/zse_kuba/coords.pkl", "rb"))
y1, y2, x1, x2 = [int(v) for v in coords[0]]          # face box in the first (= portrait) frame
img = Image.open(SRC).convert("RGB")
w, h = x2 - x1, y2 - y1
box = (x1 + int(w * 0.22), y1 + int(h * 0.62), x2 - int(w * 0.22), y1 + int(h * 0.90))
mask = Image.new("L", img.size, 0)
ImageDraw.Draw(mask).ellipse(box, fill=255)
mask = mask.filter(ImageFilter.GaussianBlur(10))

pipe = StableDiffusionXLInpaintPipeline.from_pretrained(
    "SG161222/RealVisXL_V5.0", dtype=torch.float16, variant="fp16", use_safetensors=True)
pipe.enable_model_cpu_offload()
PROMPT = ("RAW photo, close-up of a young man's face, relaxed neutral mouth, lips slightly parted, "
          "a hint of upper teeth visible, natural lips, calm friendly expression, sharp focus, natural skin texture")
NEG = "wide open mouth, big smile, grin, tongue, deformed lips, blurry, extra teeth, lipstick, painting"
for seed in range(int(sys.argv[1]) if len(sys.argv) > 1 else 6):
    res = pipe(PROMPT, negative_prompt=NEG, image=img, mask_image=mask, strength=0.6, guidance_scale=5.0,
               num_inference_steps=30, width=img.width, height=img.height,
               generator=torch.Generator("cuda").manual_seed(500 + seed)).images[0]
    # keep everything outside the (soft) mask pixel-identical to the original
    m = np.asarray(mask, np.float32)[..., None] / 255.0
    out = (np.asarray(res, np.float32) * m + np.asarray(img, np.float32) * (1 - m)).astype(np.uint8)
    Image.fromarray(out).save(OUT / f"portrait_1002_mouth_{seed}.png")
    print("saved", seed, flush=True)
print("mouth box", box)
