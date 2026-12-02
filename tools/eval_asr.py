"""Compare faster-whisper variants on real Polish speech (FLEURS pl test subset): WER, latency, VRAM.
Usage: python eval_asr.py model:compute [model:compute ...]"""
import re, sys, time, subprocess
from pathlib import Path
import numpy as np, soundfile as sf
from faster_whisper import WhisperModel

D = Path.home() / "zse-avatar/eval/fleurs_pl"
refs = [l.rstrip("\n").split("\t") for l in open(D / "refs.tsv")]
PROMPT = ("Rozmowa z wirtualnym ambasadorem Zespołu Szkół Elektronicznych w Zduńskiej Woli.")


def norm(t):
    t = t.lower().replace("-", " ")
    return re.sub(r"[^\w\s]", "", t).split()


def wer(ref, hyp):
    r, h = norm(ref), norm(hyp)
    d = np.zeros((len(r) + 1, len(h) + 1), dtype=int)
    d[:, 0] = range(len(r) + 1); d[0, :] = range(len(h) + 1)
    for i in range(1, len(r) + 1):
        for j in range(1, len(h) + 1):
            d[i, j] = min(d[i-1, j] + 1, d[i, j-1] + 1, d[i-1, j-1] + (r[i-1] != h[j-1]))
    return d[len(r), len(h)], len(r)


def vram():
    return int(subprocess.check_output(["nvidia-smi", "--query-gpu=memory.used", "--format=csv,noheader,nounits"]).split()[0])


audio = []
for name, _ in refs:
    a, sr = sf.read(D / name, dtype="float32")
    assert sr == 16000
    audio.append(a)
total_audio = sum(len(a) for a in audio) / 16000

for spec in sys.argv[1:]:
    model_name, compute = spec.split(":")
    base = vram()
    m = WhisperModel(model_name, device="cuda", compute_type=compute)
    list(m.transcribe(audio[0], language="pl")[0])   # warm-up
    used = vram() - base
    errs = words = 0
    t = time.perf_counter()
    worst = []
    for (name, ref), a in zip(refs, audio):
        segs, _ = m.transcribe(a, language="pl", beam_size=1, condition_on_previous_text=False,
                               initial_prompt=PROMPT, temperature=0.0)
        hyp = " ".join(s.text.strip() for s in segs)
        e, n = wer(ref, hyp)
        errs += e; words += n
        worst.append((e / max(n, 1), ref, hyp))
    dt = time.perf_counter() - t
    print(f"{spec:32s} WER {100*errs/words:5.1f}%  | {dt/len(refs)*1000:5.0f} ms/utt  RTF {dt/total_audio:.3f} | VRAM +{used} MiB", flush=True)
    for w, r, h in sorted(worst, reverse=True)[:2]:
        print(f"    worst {w:.0%}: REF {r[:90]}\n               HYP {h[:90]}")
    del m
print(f"({len(refs)} utterances, {total_audio:.0f} s of audio)")
