"""Open-mouth reference faces for wav2lip (better lip-sync amplitude).

wav2lip gets two inputs per frame: the face with the lower half masked, and a *reference* face. It largely copies
the mouth state of the reference, so an avatar recorded with closed lips articulates timidly. This tool re-renders
every avatar frame with parted lips (LivePortrait lip retargeting, same head pose) and stores 256x256 crops in
<avatar>/ref_imgs. LiveTalking (patched wav2lip_avatar.py) then uses them as the reference input.

Run with the LivePortrait venv (stop the avatar server first, it holds the GPU memory):
  cd LivePortrait && source .venv/bin/activate
  python ../tools/make_open_mouth_refs.py zse_android1 0.32
Lip ratio: 0.22 = slightly parted, 0.32 = clearly open (chosen), 0.5 = exaggerated.
"""
import glob
import os
import pickle
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
os.chdir(ROOT / "LivePortrait")
sys.path.insert(0, ".")
import cv2  # noqa: E402
from src.config.argument_config import ArgumentConfig  # noqa: E402
from src.config.crop_config import CropConfig  # noqa: E402
from src.config.inference_config import InferenceConfig  # noqa: E402
from src.gradio_pipeline import GradioPipeline  # noqa: E402


def partial_fields(cls, kw):
    return cls(**{k: v for k, v in kw.items() if hasattr(cls, k)})


def main():
    av, ratio = sys.argv[1], float(sys.argv[2]) if len(sys.argv) > 2 else 0.32
    avdir = ROOT / "LiveTalking/data/avatars" / av
    coords = pickle.load(open(avdir / "coords.pkl", "rb"))
    out = avdir / "ref_imgs"
    out.mkdir(exist_ok=True)
    args = ArgumentConfig()
    pipe = GradioPipeline(inference_cfg=partial_fields(InferenceConfig, args.__dict__),
                          crop_cfg=partial_fields(CropConfig, args.__dict__), args=args)
    frames = sorted(glob.glob(str(avdir / "full_imgs/*.png")), key=lambda p: int(Path(p).stem))
    for i, p in enumerate(frames):
        h, w = cv2.imread(p).shape[:2]
        eye, _ = pipe.init_retargeting_image(2.3, None, None, input_image=p)
        _, full = pipe.execute_image_retargeting(eye, ratio, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0,
                                                 p, 2.3, True, True)
        full = cv2.cvtColor(full, cv2.COLOR_RGB2BGR)
        if full.shape[:2] != (h, w):
            full = cv2.resize(full, (w, h), interpolation=cv2.INTER_AREA)
        y1, y2, x1, x2 = coords[i]
        face = cv2.resize(full[y1:y2, x1:x2], (256, 256), interpolation=cv2.INTER_AREA)
        cv2.imwrite(str(out / f"{i:08d}.png"), face)
        if i % 25 == 0:
            print(f"{i}/{len(frames)}", flush=True)
    print(f"done: {len(frames)} reference faces in {out}")


if __name__ == "__main__":
    main()
