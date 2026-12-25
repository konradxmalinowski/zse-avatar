"""Records the films of the project page: Konrad waiting, and Konrad answering aloud. Everything comes from the shipped
worker program and the shipped character, put together the way the window does it. Needs numpy, opencv-python-headless
and ffmpeg.

  python3 tools/site/record.py WORKER MODELS_DIR     (ZSE_ORT_LIB as in docs/BUDOWANIE.md)
"""
import json
import re
import struct
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

import cv2
import numpy as np

ROOT = Path(__file__).resolve().parents[2]
WORKER, MODELS = sys.argv[1:3]
CHARACTER = ROOT / "assets/characters/android"
OUT = ROOT / "site/film"
W, H, FPS, RATE = 1704, 800, 25, 22050
# Shortened entries of assets/knowledge/faq.md; site/index.html shows the same words.
ANSWERS = {
    "prawdziwy": "Jestem programem komputerowym, czyli sztuczną inteligencją, a nie prawdziwą osobą. Mój wygląd na ekranie jest wygenerowany.",
    "kierunki": "W technikum kształcimy w sześciu zawodach: technik informatyk, technik programista, technik elektronik, technik automatyk, technik elektryk i technik robotyk.",
    "mundurek": "Tak, w naszej szkole obowiązuje mundur: ciemna, gładka marynarka w odcieniu szarości, granatu albo czerni, z białymi paskami na mankietach. Tyle pasków, w której klasie jesteś.",
    "dowcip": "Dlaczego elektronik nie boi się kartkówek? Bo zawsze ma dobre połączenia!",
}


class Worker:
    def __init__(self, *args):
        self.p = subprocess.Popen([WORKER, *map(str, args)], stdin=subprocess.PIPE, stdout=subprocess.PIPE)
        while self.read()[0]["ev"] != "ready":
            pass

    def read(self):
        a, b = struct.unpack("<II", self.p.stdout.read(8))
        return json.loads(self.p.stdout.read(a)), self.p.stdout.read(b)

    def send(self, op, **k):
        j = json.dumps({"op": op, **k}).encode()
        self.p.stdin.write(struct.pack("<II", len(j), 0) + j)
        self.p.stdin.flush()


def synth(tts, text):
    tts.send("synth", id=1, text=text, speed=1.0)
    while True:
        m, b = tts.read()
        if m.get("id") == 1:
            assert m["rate"] == RATE, m["rate"]
            return np.frombuffer(b, "<f4"), m["phones"]


class Scene:
    """The room and the mask of the moving head, as in desktop/ui/src/style.css and characters.ts."""

    def __init__(self):
        x, y, size = json.loads((CHARACTER / "character.json").read_text())["box"]
        wide = cv2.imread(str(CHARACTER / "wide.jpg"))
        k = 1.04 * H / wide.shape[0]
        room = cv2.resize(wide, None, fx=k, fy=k, interpolation=cv2.INTER_AREA)
        left, top = (room.shape[1] - W) // 2, round(0.04 * H)
        self.room = np.zeros((H, W, 3), np.uint8)
        part = room[top : top + H, left : left + W]
        self.room[: len(part)] = part
        self.n = round(size * k)
        self.at = round((x + 832) * k) - left, round(y * k) - top
        r = np.linspace(0, 1, self.n)
        across = np.clip(np.minimum(r, 1 - r) / 0.05, 0, 1)
        down = np.clip(np.minimum(r / 0.04, (1 - r) / 0.1), 0, 1)
        self.mask = np.minimum(across[None, :], down[:, None])[..., None].astype(np.float32)

    def draw(self, jpeg):
        face = cv2.imdecode(np.frombuffer(jpeg, np.uint8), cv2.IMREAD_COLOR)
        face = cv2.resize(face, (self.n, self.n), interpolation=cv2.INTER_CUBIC)
        f = self.room.copy()
        x, y = self.at
        y0 = max(0, -y)
        under = f[y + y0 : y + self.n, x : x + self.n]
        m = self.mask[y0 : y0 + len(under)]
        under[:] = under * (1 - m) + face[y0 : y0 + len(under)] * m
        return f


def film(face, scene, name, parts, seconds):
    """`parts`: sentences as (start, utterance, phonemes, samples). Pictures arrive in real time and keep their time."""
    shots, stop = [], threading.Event()

    def listen():
        while not stop.is_set():
            m, b = face.read()
            if m["ev"] == "frame":
                shots.append((time.perf_counter(), b))

    face.send("hush")
    for _, u, phones, x in parts:
        face.send("speech", utt=u, phones=phones, seconds=len(x) / RATE)
    t = threading.Thread(target=listen)
    t.start()
    start = time.perf_counter()
    while (now := time.perf_counter() - start) < seconds + 0.1:
        for at, u, _, x in parts:
            if at <= now < at + len(x) / RATE:
                face.send("clock", utt=u, pos=now - at)
        time.sleep(0.02)
    stop.set()
    t.join()
    times = np.array([a - start for a, _ in shots])
    sound = np.zeros(round(seconds * RATE), np.float32)
    for at, _, _, x in parts:
        a = round(at * RATE)
        sound[a : a + len(x)] += x
    with tempfile.NamedTemporaryFile(suffix=".f32") as f:
        f.write(sound.astype("<f4").tobytes())
        f.flush()
        audio = ["-f", "f32le", "-ar", str(RATE), "-ac", "1", "-i", f.name, "-c:a", "aac", "-b:a", "64k", "-af", "loudnorm=I=-17:TP=-2", "-ar", "44100"] if parts else []
        enc = subprocess.Popen(["ffmpeg", "-y", "-v", "error", "-f", "rawvideo", "-pix_fmt", "bgr24", "-s", f"{W}x{H}", "-r", str(FPS), "-i", "-", *audio,
                                "-c:v", "libx264", "-preset", "slow", "-crf", "25", "-pix_fmt", "yuv420p", "-movflags", "+faststart", str(OUT / f"{name}.mp4")], stdin=subprocess.PIPE)
        frames = [scene.draw(shots[int(np.abs(times - k / FPS).argmin())][1]) for k in range(round(seconds * FPS))]
        if not parts:  # a loop: the end melts into the beginning
            n = FPS // 2
            for i in range(n):
                a = (i + 1) / (n + 1)
                frames[i] = cv2.addWeighted(frames[i], a, frames[len(frames) - n + i], 1 - a, 0)
            frames = frames[: len(frames) - n]
        for f in frames:
            enc.stdin.write(f.tobytes())
        enc.stdin.close()
        assert enc.wait() == 0
    if not parts:
        cv2.imwrite(str(OUT / "czeka.jpg"), frames[0], [cv2.IMWRITE_JPEG_QUALITY, 84])
    print(name, f"{seconds:.1f} s, {len(shots) / seconds:.1f} pictures/s")


if __name__ == "__main__":
    OUT.mkdir(exist_ok=True)
    tts = Worker("tts", "--model", f"{MODELS}/voice-mc-speech")
    face = Worker("face", "--character", CHARACTER, "--pack", CHARACTER / "motion.zsepack", "--fps", FPS)
    face.send("quality", fps=FPS, jpeg=95, size=512)
    scene, utt = Scene(), 0
    film(face, scene, "czeka", [], 10.5)
    for name, text in ANSWERS.items():
        parts, at = [], 0.35
        for s in re.findall(r"[^.!?]+[.!?]", text):
            x, phones = synth(tts, s.strip())
            utt += 1
            parts.append((at, utt, phones, x))
            at += len(x) / RATE + 0.12
        film(face, scene, name, parts, at + 0.6)
