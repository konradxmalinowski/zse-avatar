"""Objective TTS comparison for Polish: Whisper large-v3 language probability (accent proxy) + WER (intelligibility).
Piper voices are synthesized here; other engines' samples are read from probki_glosow/."""
import re, sys, wave
from pathlib import Path
import numpy as np, soundfile as sf
from scipy.signal import resample_poly
from faster_whisper import WhisperModel
import subprocess


def decode_audio(path):
    raw = subprocess.check_output(["ffmpeg", "-v", "error", "-i", path, "-f", "f32le", "-ac", "1", "-ar", "16000", "-"])
    return np.frombuffer(raw, np.float32).copy()
from piper import PiperVoice, SynthesisConfig

SAMPLES = Path("/mnt/c/Users/malin/OneDrive/Desktop/zse-avatar/probki_glosow")
TEXTS = ["Cześć! Jestem Konrad, wirtualny ambasador Zespołu Szkół Elektronicznych w Zduńskiej Woli.",
         "W technikum możesz wybrać zawód technika informatyka, programisty, elektronika, automatyka, elektryka lub robotyka.",
         "Podania można było składać od dwudziestego siódmego kwietnia do dwudziestego pierwszego maja.",
         "Patronem naszej szkoły jest Stanisław Staszic, jeden z najwybitniejszych przedstawicieli polskiego oświecenia.",
         "Uczniowie klas trzecich i czwartych mogą wyjechać na praktyki zawodowe do Grecji i Włoch w ramach programu Erasmus.",
         "Jeśli masz pytania, zadzwoń do sekretariatu albo napisz wiadomość, chętnie pomożemy.",
         "Szczególnie polecam kierunek technik robotyk, bo przemysł potrzebuje specjalistów od automatyzacji.",
         "Przyjdź na dzień otwarty, zobaczysz nasze pracownie i porozmawiasz z nauczycielami."]

def norm(t): return re.sub(r"[^\w\s]", "", t.lower()).split()
def wer(r, h):
    r, h = norm(r), norm(h)
    d = np.arange(len(h) + 1)
    for i in range(1, len(r) + 1):
        prev, d[0] = d[0], i
        for j in range(1, len(h) + 1):
            cur = min(d[j] + 1, d[j-1] + 1, prev + (r[i-1] != h[j-1]))
            prev, d[j] = d[j], cur
    return d[len(h)], len(r)

model = WhisperModel("large-v3", device="cuda", compute_type="int8_float16")

def score(name, items):
    pls, rus, errs, words = [], [], 0, 0
    for audio, ref in items:
        _, probs = model.detect_language(audio)[0:2] if False else (None, None)
        segs, info = model.transcribe(audio, beam_size=1, temperature=0.0)   # language auto-detected
        hyp = " ".join(s.text.strip() for s in segs)
        probs = dict(info.all_language_probs or [])
        pls.append(probs.get("pl", 0)); rus.append(probs.get("ru", 0) + probs.get("uk", 0))
        segs2, _ = model.transcribe(audio, language="pl", beam_size=1, temperature=0.0)
        e, n = wer(ref, " ".join(s.text.strip() for s in segs2)); errs += e; words += n
    print(f"{name:28s} P(pl) {np.mean(pls):.3f} (min {np.min(pls):.2f})  P(ru+uk) {np.mean(rus):.3f}  WER {100*errs/words:4.1f}%  n={len(items)}", flush=True)

cfg = SynthesisConfig(noise_scale=0.5, noise_w_scale=0.333)
for onnx in sorted((Path.home() / "zse-avatar/models/piper").glob("pl_PL-*.onnx")):
    v = PiperVoice.load(str(onnx))
    items = []
    for i, t in enumerate(TEXTS):
        a = np.concatenate([c.audio_float_array for c in v.synthesize(t, cfg)])
        a16 = resample_poly(a, 320, 441).astype(np.float32)
        items.append((a16, t))
        if i < 3:
            sf.write(SAMPLES / f"piper_{onnx.stem.replace('pl_PL-','').replace('-medium','')}_{i+1}.wav", a, v.config.sample_rate)
    score("piper " + onnx.stem.replace("pl_PL-", ""), items)

for prefix in ["edge_MarekNeural", "edge_ZofiaNeural", "chatterbox_domyslny"]:
    files = sorted(SAMPLES.glob(prefix + "_*"))
    if files:
        score(prefix, [(decode_audio(str(f)), TEXTS[int(f.stem[-1]) - 1]) for f in files])
