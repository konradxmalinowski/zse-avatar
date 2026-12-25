"""How well the avatar understands speech in a noisy hall. Maintainer tool, needs numpy only.

50 visitor questions are read by two voices that are not Konrad's, clean and mixed with other people talking plus
pink noise. Everything goes through the shipped worker program. Reported: word error rate, recognition time, and
whether the spoken question leads to the same FAQ entry as the typed one (`zse-tool faq`).

  python3 tools/eval_speech.py WORKER ZSE_TOOL MODELS_DIR
"""
import json
import re
import struct
import subprocess
import sys

import numpy as np

WORKER, TOOL, MODELS = sys.argv[1:4]
QUESTIONS = [q["q"] for q in json.load(open("crates/zse-core/tests/data/questions.json", encoding="utf-8"))]
BABBLE = ("Słuchaj, a byłeś wczoraj na tym meczu? Nie, musiałem zostać w domu. Gdzie jest sala numer dwanaście? "
          "Chodźmy jeszcze zobaczyć robota na drugim piętrze. Mamo, zobacz, tu można porozmawiać z awatarem. "
          "Ile to jeszcze potrwa? Za chwilę zaczyna się pokaz w auli, chodźcie szybciej.")
rng = np.random.default_rng(0)


class Worker:
    def __init__(self, *args):
        self.p = subprocess.Popen([WORKER, *args], stdin=subprocess.PIPE, stdout=subprocess.PIPE)
        self.n = 0
        while self.read()[0]["ev"] != "ready":
            pass

    def read(self):
        a, b = struct.unpack("<II", self.p.stdout.read(8))
        return json.loads(self.p.stdout.read(a)), self.p.stdout.read(b)

    def ask(self, op, data=b"", **k):
        self.n += 1
        j = json.dumps({"op": op, "id": self.n, **k}).encode()
        self.p.stdin.write(struct.pack("<II", len(j), len(data)) + j + data)
        self.p.stdin.flush()
        while True:
            m, b = self.read()
            if m.get("id") == self.n:
                return m, b


def synth(v, text):
    m, b = v.ask("synth", text=text, speed=1.0)
    x = np.frombuffer(b, "<f4")
    n = int(len(x) * 16000 / m["rate"])
    return np.interp(np.arange(n) * m["rate"] / 16000, np.arange(len(x)), x).astype(np.float32)


def pink(n):
    f = np.fft.rfft(rng.standard_normal(n)) / np.sqrt(np.arange(1, n // 2 + 2))
    p = np.fft.irfft(f, n)
    return p / np.abs(p).max()


def words(t):
    return re.sub(r"[^\w ]", "", t.lower()).split()


def wer(ref, hyp):
    r, h = words(ref), words(hyp)
    d = list(range(len(h) + 1))
    for i, a in enumerate(r, 1):
        p, d = d, [i]
        for j, b in enumerate(h, 1):
            d.append(min(p[j] + 1, d[-1] + 1, p[j - 1] + (a != b)))
    return d[-1] / max(1, len(r))


def faq(texts):
    out = subprocess.run([TOOL, "faq"], input="\n".join(t or "-" for t in texts), capture_output=True, text=True, check=True).stdout
    return out.splitlines()


voices = {n: Worker("tts", "--model", f"{MODELS}/voice-{n}") for n in ("gosia", "darkman", "mc-speech")}
asr = Worker("asr", "--model", f"{MODELS}/asr-parakeet", "--threads", "2")
crowd = [synth(voices["mc-speech"], BABBLE), synth(voices["darkman"], BABBLE), synth(voices["gosia"], BABBLE)]
speak = [q.replace("ZSE", "zet es e") for q in QUESTIONS]
want = faq(QUESTIONS)
print("| Warunki | Ta sama odpowiedź co z tekstu | Błędne słowa | Czas rozpoznania |\n|---|---|---|---|")
missed = []
for name, snr in (("cicho", None), ("gwar 10 dB", 10), ("gwar 5 dB, głośna sala", 5)):
    e, t, same, n = 0, 0, 0, 0
    for v in ("gosia", "darkman"):
        heard = []
        for q, s in zip(QUESTIONS, speak):
            x = np.concatenate([np.zeros(4000, np.float32), synth(voices[v], s), np.zeros(4000, np.float32)])
            if snr is not None:
                noise = sum(np.roll(np.resize(c, len(x)), rng.integers(0, len(x))) for c in crowd) + 0.3 * pink(len(x))
                x = x + noise * np.sqrt(np.mean(x ** 2) / np.mean(noise ** 2) / 10 ** (snr / 10))
                x = x / max(1.0, np.abs(x).max())
            m, _ = asr.ask("transcribe", x.astype("<f4").tobytes())
            heard.append(m["text"])
            e += wer(q, m["text"].replace("zet es e", "ZSE"))
            t += m["ms"]
            n += 1
        for q, h, a, b in zip(QUESTIONS, heard, want, faq(heard)):
            same += a == b
            if a != b:
                missed.append(f"- {name}, {v}: „{q}” usłyszane jako „{h}”: {a} / {b}")
    print(f"| {name} | {same}/{n} ({100 * same / n:.0f}%) | {100 * e / n:.1f}% | {t / n:.0f} ms |")
hits = 0
for _ in range(30):
    noise = sum(np.roll(c, rng.integers(0, len(c)))[:48000] for c in crowd) * rng.uniform(0.02, 0.15)
    hits += bool(asr.ask("transcribe", noise.astype("<f4").tobytes())[0]["text"].strip())
print(f"\nSam gwar bez pytania: {hits} z 30 nagrań dało jakiś tekst.\n\nRóżnice:")
print("\n".join(missed))
