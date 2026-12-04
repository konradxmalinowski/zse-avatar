"""Speech-understanding test as visitors would experience it: does the avatar pick the SAME answer from spoken
input as from perfectly typed text?  Questions = qa_suite standard + held-out sets, spoken by 3 Piper voices
that are not Konrad's, clean and mixed with hall babble (other people talking + pink noise) at 10 and 5 dB SNR.
Runs the real pipeline: zse.asr.transcribe (Whisper + filters) -> zse.faq.match.

Stop the avatar server first (GPU memory).  Usage:
  source env.sh; cd LiveTalking; WHISPER_MODEL=large-v3 python ../tools/eval_asr_intent.py
"""
import os
import random
import re
import sys
import time
from pathlib import Path

import numpy as np
from scipy.signal import resample_poly

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "LiveTalking"))
sys.path.insert(0, str(ROOT / "tools"))
os.chdir(ROOT / "LiveTalking")
os.environ["QA_SET"] = ""
from piper import PiperVoice  # noqa: E402
from zse import asr, faq  # noqa: E402
from tts.piper import clean_for_speech  # noqa: E402  (so "ZSE" is spoken "zet es e", like a person says it)

src = (ROOT / "tools/qa_suite.py").read_text(encoding="utf-8")
ns = {}
exec(src[src.index("QUESTIONS = ["):src.index("import os  # noqa")], {"sys": sys, "Path": Path}, ns)
QUESTIONS = ns["QUESTIONS"] + ns["VISITORS"]
VOICES = ["pl_PL-gosia-medium", "pl_PL-darkman-medium", "pl_PL-meski_wg_glos-medium"]
BABBLE_TEXT = ("Słuchaj, a byłeś wczoraj na tym meczu? Nie, musiałem zostać w domu. Gdzie jest sala numer dwanaście? "
               "Chodźmy jeszcze zobaczyć robota na drugim piętrze. Mamo, zobacz, tu można porozmawiać z awatarem. "
               "Ile to jeszcze potrwa? Za chwilę zaczyna się pokaz w auli, chodźcie szybciej.")
rng = np.random.default_rng(0)


def load_voice(name):
    return PiperVoice.load(str(ROOT / f"models/piper/{name}.onnx"))


def synth(v, text):
    a = np.concatenate([c.audio_float_array for c in v.synthesize(text)])
    g = np.gcd(16000, v.config.sample_rate)
    return resample_poly(a, 16000 // g, v.config.sample_rate // g).astype(np.float32)


def pink(n):
    w = rng.standard_normal(n)
    f = np.fft.rfft(w)
    f /= np.sqrt(np.arange(1, len(f) + 1))
    p = np.fft.irfft(f, n)
    return (p / (np.abs(p).max() + 1e-9)).astype(np.float32)


def make_babble(voices, n):
    tracks = []
    for v in voices:
        b = synth(v, BABBLE_TEXT)
        tracks.append(np.roll(np.resize(b, n), rng.integers(0, n)))
    mix = np.sum(tracks, axis=0) + 0.3 * pink(n)
    return mix / (np.sqrt(np.mean(mix ** 2)) + 1e-9)


def at_snr(speech, noise, snr_db):
    ps = np.mean(speech ** 2)
    noise = noise[: len(speech)] * np.sqrt(ps / (10 ** (snr_db / 10)))
    out = speech + noise
    return (out / max(1.0, np.abs(out).max())).astype(np.float32)


def norm(t):
    return re.sub(r"[^\w ]", "", t.lower()).split()


def wer(ref, hyp):
    r, h = norm(ref), norm(hyp)
    d = np.arange(len(h) + 1)
    for i in range(1, len(r) + 1):
        prev, d = d, np.zeros(len(h) + 1, int)
        d[0] = i
        for j in range(1, len(h) + 1):
            d[j] = min(prev[j] + 1, d[j - 1] + 1, prev[j - 1] + (r[i - 1] != h[j - 1]))
    return d[-1] / max(1, len(r))


def main():
    faq.load()
    asr.get_whisper()
    voices = {n: load_voice(n) for n in VOICES}
    babble_voices = [load_voice("pl_PL-mc_speech-medium"), load_voice("pl_PL-jarvis_wg_glos-medium")]
    target = {q: (faq.match(q) or (None,))[0] for q in QUESTIONS}
    stats, fails = {}, []
    t_all = time.perf_counter()
    for vn, v in voices.items():
        for q in QUESTIONS:
            clean = np.concatenate([np.zeros(4000, np.float32), synth(v, clean_for_speech(q)),
                                    np.zeros(4000, np.float32)])
            noise = make_babble(babble_voices, len(clean))
            for cond, audio in (("czysto", clean), ("gwar 10 dB", at_snr(clean, noise, 10)),
                                ("gwar 5 dB", at_snr(clean, noise, 5))):
                t = time.perf_counter()
                hyp = asr.transcribe(audio)
                dt = time.perf_counter() - t
                key = (faq.match(hyp) or (None,))[0] if hyp else "<nic>"
                ok = key == target[q]
                s = stats.setdefault(cond, {"n": 0, "ok": 0, "wer": 0.0, "t": 0.0})
                s["n"] += 1; s["ok"] += ok; s["wer"] += wer(q, hyp); s["t"] += dt
                if not ok:
                    fails.append((cond, vn.split("-")[1], q, hyp, target[q], key))
    # false triggers: button held but nobody asks anything, only hall babble (3 s each)
    false_hits = []
    for i in range(40):
        noise = make_babble(babble_voices, 48000) * rng.uniform(0.02, 0.15)
        hyp = asr.transcribe(noise.astype(np.float32))
        if hyp:
            false_hits.append(hyp)
    model = os.environ.get("WHISPER_MODEL", "large-v3")
    print(f"\nSam gwar bez pytania: {len(false_hits)}/40 nagrań dało tekst: {false_hits[:8]}")
    print(f"\n## Whisper {model}: {len(QUESTIONS)} pytań x {len(VOICES)} głosy ({time.perf_counter()-t_all:.0f} s)")
    print("| warunki | ta sama odpowiedź co z tekstu | WER | czas ASR |\n|---|---|---|---|")
    for cond, s in stats.items():
        print(f"| {cond} | {s['ok']}/{s['n']} ({100*s['ok']/s['n']:.0f} %) | {100*s['wer']/s['n']:.1f} % | "
              f"{s['t']/s['n']:.2f} s |")
    print("\nRóżnice (warunki, głos, pytanie -> rozpoznano: oczekiwane FAQ / dostane):")
    for f in fails:
        print(f"- [{f[0]}, {f[1]}] {f[2]!r} -> {f[3]!r}: {f[4]} / {f[5]}")


if __name__ == "__main__":
    main()
