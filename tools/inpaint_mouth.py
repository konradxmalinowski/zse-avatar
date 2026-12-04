"""Repaint only the mouth of the avatar portrait (relaxed, slightly parted lips), the identity stays the same.
Wav2Lip animates mouths much more visibly when the reference mouth is not a tight closed smile.
Usage: python inpaint_mouth.py --src avatar_src/portrait_1003.png --coords-avatar zse_android1 [--style android] [-n 6]
The face box comes from an avatar built from the same portrait (coords.pkl) or from --box y1,y2,x1,x2."""
import argparse
import os
import pickle
from pathlib import Path

REPO = Path(os.environ.get("ZSE_HOME", Path(__file__).resolve().parents[1]))

PROMPTS = {
    "android": ("RAW photo, close-up of a humanoid android's face, smooth synthetic skin, relaxed neutral mouth, "
                "lips slightly parted, a hint of teeth visible, calm friendly expression, sharp focus"),
    "human": ("RAW photo, close-up of a young man's face, relaxed neutral mouth, lips slightly parted, "
              "a hint of upper teeth visible, natural lips, calm friendly expression, sharp focus, natural skin texture"),
}
NEG = "wide open mouth, big smile, grin, tongue, deformed lips, blurry, extra teeth, lipstick, painting"


def mouth_box(face_box):
    """Ellipse (x1, y1, x2, y2) over the mouth of a face box given as (y1, y2, x1, x2)."""
    y1, y2, x1, x2 = face_box
    w, h = x2 - x1, y2 - y1
    return (x1 + int(w * 0.22), y1 + int(h * 0.62), x2 - int(w * 0.22), y1 + int(h * 0.90))


def parse_args(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--src", type=Path, required=True, help="portrait png")
    ap.add_argument("--style", choices=sorted(PROMPTS), default="android")
    ap.add_argument("--coords-avatar", help="avatar id whose coords.pkl (frame 0) holds the face box of --src")
    ap.add_argument("--box", help="face box y1,y2,x1,x2 in pixels of --src (alternative to --coords-avatar)")
    ap.add_argument("-n", "--n-images", type=int, default=6)
    ap.add_argument("--out", type=Path, default=REPO / "avatar_src")
    args = ap.parse_args(argv)
    if bool(args.box) == bool(args.coords_avatar):
        ap.error("give exactly one of --coords-avatar and --box")
    return args


def main(argv=None):
    args = parse_args(argv)
    import numpy as np
    import torch
    from diffusers import StableDiffusionXLInpaintPipeline
    from PIL import Image, ImageDraw, ImageFilter

    if args.box:
        face = [int(v) for v in args.box.split(",")]
    else:
        coords = pickle.load(open(REPO / "LiveTalking/data/avatars" / args.coords_avatar / "coords.pkl", "rb"))
        face = [int(v) for v in coords[0]]            # first frame is the portrait itself
    img = Image.open(args.src).convert("RGB")
    box = mouth_box(face)
    mask = Image.new("L", img.size, 0)
    ImageDraw.Draw(mask).ellipse(box, fill=255)
    mask = mask.filter(ImageFilter.GaussianBlur(10))

    pipe = StableDiffusionXLInpaintPipeline.from_pretrained(
        "SG161222/RealVisXL_V5.0", dtype=torch.float16, variant="fp16", use_safetensors=True)
    pipe.enable_model_cpu_offload()
    args.out.mkdir(parents=True, exist_ok=True)
    for seed in range(args.n_images):
        res = pipe(PROMPTS[args.style], negative_prompt=NEG, image=img, mask_image=mask, strength=0.6, guidance_scale=5.0,
                   num_inference_steps=30, width=img.width, height=img.height,
                   generator=torch.Generator("cuda").manual_seed(500 + seed)).images[0]
        # keep everything outside the (soft) mask pixel-identical to the original
        m = np.asarray(mask, np.float32)[..., None] / 255.0
        out = (np.asarray(res, np.float32) * m + np.asarray(img, np.float32) * (1 - m)).astype(np.uint8)
        dst = args.out / f"{args.src.stem}_mouth_{seed}.png"
        Image.fromarray(out).save(dst)
        print("saved", dst.name, flush=True)
    print("mouth box", box)


if __name__ == "__main__":
    main()
