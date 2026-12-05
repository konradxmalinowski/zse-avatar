"""Generate candidate portraits of the fictional ZSE ambassador (local SDXL, no API).
Usage: python gen_portrait.py [--style android|human] [-n 6] [--seed 1000] [--out DIR]
Output: <ZSE_HOME>/avatar_src/portrait_<seed>.png (ZSE_HOME defaults to the repo root)."""
import argparse
import os
import time
from pathlib import Path

REPO = Path(os.environ.get("ZSE_HOME", Path(__file__).resolve().parents[1]))

# CLIP reads only the first 77 tokens, so the face and the panel details come first and the styling last.
# The face must stay human enough for the S3FD detector: visible mouth, two eyes, nothing across the face.
STYLES = {
    "android": {
        # "male" early (otherwise the model draws a woman, the avatar is Konrad), the android details before the hair
        # (after it they fall out of attention and the face comes out fully human).
        "prompt": ("front view head and shoulders portrait of a young male humanoid android robot, realistic human face "
                   "with thin panel seams on forehead and cheeks, smooth synthetic skin, white and light grey robotic neck "
                   "and shoulder panels, soft glowing accents at the temples, short brown hair, closed lips, gentle smile, "
                   "eyes looking at camera, light grey-blue background, studio light"),
        "negative": ("woman, female, makeup, long hair, open mouth, teeth, mask, helmet, visor, goggles, "
                     "faceless, no mouth, blank face, metal jaw, "
                     "chrome face, skull, exposed wires, glowing eyes, extra eyes, tilted head, profile, looking away, "
                     "hands, text, watermark, cartoon, painting, deformed, blurry, lowres"),
    },
    # Prompt of zse_kuba3, kept so that the old avatar can be reproduced.
    "human": {
        "prompt": ("RAW photo, front-facing medium close-up portrait of a friendly 23 year old Polish man, short neat brown hair, "
                   "clean shaven, warm natural gentle smile with closed lips, looking straight into the camera, "
                   "wearing a navy blue blazer over a light grey crew-neck t-shirt, smart casual, head and shoulders and upper chest "
                   "centered, soft even studio lighting, plain light grey-blue studio background, sharp focus on face, "
                   "natural skin texture, 85mm lens, high detail, professional headshot"),
        "negative": ("open mouth, teeth, glasses, hat, beard, mustache, tilted head, profile, looking away, hands, text, "
                     "watermark, logo, cartoon, 3d render, painting, illustration, deformed, blurry, lowres, extra limbs, "
                     "duplicate, cropped head"),
    },
}


def parse_args(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--style", choices=sorted(STYLES), default="android", help="android (default) or human (zse_kuba3)")
    ap.add_argument("-n", "--n-images", type=int, default=6)
    ap.add_argument("--seed", type=int, default=1000, help="first seed; portrait i uses seed+i")
    ap.add_argument("--out", type=Path, default=REPO / "avatar_src")
    args = ap.parse_args(argv)
    if args.n_images < 1:
        ap.error("-n must be at least 1")
    return args


def main(argv=None):
    args = parse_args(argv)
    import torch
    from diffusers import DPMSolverMultistepScheduler, StableDiffusionXLPipeline

    args.out.mkdir(parents=True, exist_ok=True)
    style = STYLES[args.style]
    pipe = StableDiffusionXLPipeline.from_pretrained(
        "SG161222/RealVisXL_V5.0", dtype=torch.float16, variant="fp16", use_safetensors=True)
    pipe.scheduler = DPMSolverMultistepScheduler.from_config(pipe.scheduler.config, use_karras_sigmas=True)
    pipe.enable_model_cpu_offload()

    for i in range(args.n_images):
        seed = args.seed + i
        t = time.perf_counter()
        img = pipe(style["prompt"], negative_prompt=style["negative"], width=832, height=1088, num_inference_steps=30,
                   guidance_scale=5.0, generator=torch.Generator("cuda").manual_seed(seed)).images[0]
        p = args.out / f"portrait_{seed}.png"
        img.save(p)
        print(f"{p.name} in {time.perf_counter()-t:.1f}s, peak VRAM {torch.cuda.max_memory_allocated()/2**30:.2f} GB",
              flush=True)


if __name__ == "__main__":
    main()
