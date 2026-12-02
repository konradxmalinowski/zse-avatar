###############################################################################
#  Piper TTS (local, CPU, ONNX) — Polish voices for the ZSE avatar.
#  Voices: rhasspy/piper-voices (pl_PL darkman / mc_speech / gosia, all CC0).
#  --REF_FILE = path to *.onnx voice (or bare voice name looked up in models/piper)
###############################################################################
import os
import re
import time
from pathlib import Path

import numpy as np
from scipy.signal import resample_poly

from utils.logger import logger
from registry import register
from .base_tts import BaseTTS, State

_VOICE_DIR = Path(os.environ.get("PIPER_VOICE_DIR", Path(os.environ.get("ZSE_HOME", Path(__file__).resolve().parents[2])) / "models/piper"))
_DEFAULT_VOICE = "pl_PL-darkman-medium"
_voice_cache = {}


def _load_voice(name_or_path: str):
    from piper import PiperVoice
    p = Path(name_or_path)
    if not p.suffix:
        p = _VOICE_DIR / f"{name_or_path}.onnx"
    key = str(p)
    if key not in _voice_cache:
        t = time.perf_counter()
        _voice_cache[key] = PiperVoice.load(key)
        logger.info(f"[piper] loaded {p.name} in {time.perf_counter() - t:.2f}s")
    return _voice_cache[key]


_EMOJI = re.compile("[\U0001F000-\U0001FAFF☀-➿️]")


# acronyms espeak reads as a word ("ZSE" -> "sse"); spelled the Polish way
_ACRONYMS = {"ZSE": "zet es e", "UE": "u e", "PLC": "pe el ce", "IT": "aj ti", "CNC": "ce en ce",
             "PDF": "pe de ef", "SMS": "es em es", "USB": "u es be"}
_ACR = re.compile(r"\b(" + "|".join(_ACRONYMS) + r")\b")


def clean_for_speech(text: str) -> str:
    text = _EMOJI.sub("", text)
    text = re.sub(r"https?://\S+|www\.\S+", "stronę internetową", text)
    text = _ACR.sub(lambda m: _ACRONYMS[m.group(1)], text)
    text = re.sub(r"(\d{4})\s?r\.", r"\1 roku", text)                    # 2019r. -> 2019 roku
    text = re.sub(r"\bgodz\.\s?", "", text)                               # "od godz. 8" -> "od 8"
    text = re.sub(r"\b(\d{1,2}):00\b", r"\1", text)                       # 8:00 -> 8
    text = re.sub(r"\b(\d{1,2}):(\d{2})\b", r"\1 \2", text)               # 7:45 -> 7 45
    text = re.sub(r"[*_#`>|]+", "", text)
    text = text.replace("–", ",").replace("—", ",")
    return re.sub(r"\s+", " ", text).strip()


@register("tts", "piper")
class PiperTTS(BaseTTS):
    def __init__(self, opt, parent):
        super().__init__(opt, parent)
        ref = opt.REF_FILE if opt.REF_FILE and not str(opt.REF_FILE).startswith("zh-") else _DEFAULT_VOICE
        self.voice = _load_voice(ref)
        from piper import SynthesisConfig
        self.syn_config = SynthesisConfig(
            length_scale=float(os.environ.get("PIPER_LENGTH_SCALE", "1.0")),
            noise_scale=0.5, noise_w_scale=0.333)
        self.src_sr = self.voice.config.sample_rate

    def _resample(self, audio: np.ndarray) -> np.ndarray:
        if self.src_sr == self.sample_rate:
            return audio
        g = np.gcd(self.src_sr, self.sample_rate)
        return resample_poly(audio, self.sample_rate // g, self.src_sr // g).astype(np.float32)

    def txt_to_audio(self, msg):
        self.busy = True
        try:
            self._txt_to_audio(msg)
        finally:
            self.busy = False

    def _txt_to_audio(self, msg):
        text, textevent = msg
        speech = clean_for_speech(text)
        if not speech:
            return
        t = time.perf_counter()
        pieces = []
        for chunk in self.voice.synthesize(speech, self.syn_config):
            if self.state != State.RUNNING:
                return
            pieces.append(chunk.audio_float_array)
        if not pieces:
            return
        # 120 ms pause between sentences sounds more natural
        stream = np.concatenate([self._resample(np.concatenate(pieces)),
                                 np.zeros(int(0.12 * self.sample_rate), np.float32)])
        logger.info(f"[piper] {len(speech)} chars -> {len(stream)/self.sample_rate:.1f}s audio in {time.perf_counter()-t:.2f}s")

        idx, streamlen = 0, stream.shape[0]
        while streamlen >= self.chunk and self.state == State.RUNNING:
            eventpoint = {}
            streamlen -= self.chunk
            if idx == 0:
                eventpoint = {"status": "start", "text": text}
            elif streamlen < self.chunk:
                eventpoint = {"status": "end", "text": text}
            eventpoint.update(**textevent)
            self.parent.put_audio_frame(stream[idx:idx + self.chunk], eventpoint)
            idx += self.chunk
