"""Chatterbox Multilingual (Polish) test: speed, VRAM, samples. Run in ~/zse-avatar/tts-venv."""
import sys, time, subprocess
from pathlib import Path
import torch, soundfile as sf
from chatterbox.mtl_tts import ChatterboxMultilingualTTS

OUT = Path("/mnt/c/Users/malin/OneDrive/Desktop/zse-avatar/probki_glosow")
OUT.mkdir(parents=True, exist_ok=True)
TEXTS = ["Cześć! Jestem Konrad, wirtualny ambasador Zespołu Szkół Elektronicznych w Zduńskiej Woli.",
         "W technikum możesz wybrać zawód technika informatyka, programisty, elektronika, automatyka, elektryka lub robotyka.",
         "Podania można było składać od dwudziestego siódmego kwietnia do dwudziestego pierwszego maja."]

def vram():
    return int(subprocess.check_output(["nvidia-smi", "--query-gpu=memory.used", "--format=csv,noheader,nounits"]).split()[0])

base = vram()
t = time.perf_counter()
model = ChatterboxMultilingualTTS.from_pretrained(device="cuda")
print(f"load {time.perf_counter()-t:.1f}s, VRAM +{vram()-base} MiB", flush=True)
refs = {"domyslny": None}
for extra in sys.argv[1:]:
    refs[Path(extra).stem] = extra
for rname, ref in refs.items():
    for i, text in enumerate(TEXTS):
        t = time.perf_counter()
        wav = model.generate(text, language_id="pl", audio_prompt_path=ref, exaggeration=0.4, cfg_weight=0.5)
        dt = time.perf_counter() - t
        dur = wav.shape[-1] / model.sr
        p = OUT / f"chatterbox_{rname}_{i+1}.wav"
        sf.write(str(p), wav.squeeze().cpu().numpy(), model.sr)
        print(f"{rname} #{i+1}: {dur:.1f}s audio in {dt:.2f}s (RTF {dt/dur:.2f}), peak VRAM +{vram()-base} MiB", flush=True)
