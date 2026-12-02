"""Generate candidate portraits of the fictional ZSE ambassador (local SDXL, no API).
Usage: python gen_portrait.py [n_images] [seed]"""
import sys, time
from pathlib import Path
import torch
from diffusers import StableDiffusionXLPipeline, DPMSolverMultistepScheduler

OUT = Path.home() / "zse-avatar/avatar_src"
OUT.mkdir(parents=True, exist_ok=True)
N = int(sys.argv[1]) if len(sys.argv) > 1 else 6
SEED = int(sys.argv[2]) if len(sys.argv) > 2 else 1000

PROMPT = ("RAW photo, front-facing medium close-up portrait of a friendly 23 year old Polish man, short neat brown hair, "
          "clean shaven, warm natural gentle smile with closed lips, looking straight into the camera, "
          "wearing a navy blue blazer over a light grey crew-neck t-shirt, smart casual, head and shoulders and upper chest "
          "centered, soft even studio lighting, plain light grey-blue studio background, sharp focus on face, "
          "natural skin texture, 85mm lens, high detail, professional headshot")
NEG = ("open mouth, teeth, glasses, hat, beard, mustache, tilted head, profile, looking away, hands, text, watermark, logo, "
       "cartoon, 3d render, painting, illustration, deformed, blurry, lowres, extra limbs, duplicate, cropped head")

pipe = StableDiffusionXLPipeline.from_pretrained(
    "SG161222/RealVisXL_V5.0", dtype=torch.float16, variant="fp16", use_safetensors=True)
pipe.scheduler = DPMSolverMultistepScheduler.from_config(pipe.scheduler.config, use_karras_sigmas=True)
pipe.enable_model_cpu_offload()

for i in range(N):
    seed = SEED + i
    t = time.perf_counter()
    img = pipe(PROMPT, negative_prompt=NEG, width=832, height=1088, num_inference_steps=30, guidance_scale=5.0,
               generator=torch.Generator("cuda").manual_seed(seed)).images[0]
    p = OUT / f"portrait_{seed}.png"
    img.save(p)
    print(f"{p.name} in {time.perf_counter()-t:.1f}s, peak VRAM {torch.cuda.max_memory_allocated()/2**30:.2f} GB", flush=True)
