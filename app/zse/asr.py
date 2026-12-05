"""Speech recognition: Silero VAD (streaming, CPU) + faster-whisper (GPU)."""
import re
import threading
import time

import numpy as np
import torch

from utils.logger import logger
from . import config as C
from . import logtext

SR = 16000
VAD_CHUNK = 512  # Silero requirement at 16 kHz (32 ms)

_whisper = None
_whisper_lock = threading.Lock()
_vad_model = None

# Whisper hallucinations on silence or noise in Polish.
_HALLUCINATIONS = re.compile(
    r"(napisy|subtitles|dzi[eę]kuj[eęi]\w* (za|wam|państwu|bardzo)|zapraszam na (kolejny|następny)|"
    r"^(dzi[eę]kuj[eę]( bardzo)?|aha|mhm|yhm|hmm+|eee+)[.!?]*$|"
    r"zdjęcia i montaż|montaż i|tłumaczenie|korekta|subskryb|łapk[ęi] w górę|do zobaczenia w (następn|kolejn)\w*|"
    r"(kolejn|następn)\w* odcin|wielkie dzięki|dzięki za (uwagę|obejrzenie|oglądanie)|"
    r"amara\.org|transkrypcja|www\.|\.pl$|♪|muzyka|\[.*\]|\(.*\))", re.I)


def get_whisper():
    global _whisper
    if _whisper is None:
        with _whisper_lock:
            if _whisper is None:
                from faster_whisper import WhisperModel
                t = time.perf_counter()
                _whisper = WhisperModel(C.WHISPER_MODEL, device=C.WHISPER_DEVICE, compute_type=C.WHISPER_COMPUTE)
                # warm-up: the first real utterance would otherwise pay for CUDA init
                list(_whisper.transcribe(np.zeros(SR, np.float32), language="pl")[0])
                logger.info(f"[zse-asr] whisper {C.WHISPER_MODEL}/{C.WHISPER_COMPUTE} on {C.WHISPER_DEVICE} "
                            f"ready in {time.perf_counter()-t:.1f}s")
    return _whisper


def get_vad_model():
    global _vad_model
    if _vad_model is None:
        from silero_vad import load_silero_vad
        torch.set_num_threads(max(1, torch.get_num_threads()))
        _vad_model = load_silero_vad(onnx=True)
    return _vad_model


def is_echo(text: str, recent_avatar_text: str) -> bool:
    """True when the text is mostly the avatar's own words (speaker leaking into the microphone)."""
    words = [w for w in re.findall(r"\w+", text.lower()) if len(w) > 2]
    if not words or not recent_avatar_text:
        return False
    avatar = set(re.findall(r"\w+", recent_avatar_text.lower()))
    return sum(w in avatar for w in words) / len(words) >= 0.6


_PROMPT_STEMS = {w[:6] for w in re.findall(r"\w+", C.WHISPER_PROMPT.lower())}


def _copies_prompt(text: str) -> bool:
    """On noise Whisper often 'hears' its own initial prompt (e.g. 'Zespołu Szkół Elektronik...')."""
    words = [w for w in re.findall(r"\w+", text.lower()) if len(w) > 2]
    return bool(words) and len(words) <= 8 and sum(w[:6] in _PROMPT_STEMS for w in words) / len(words) >= 0.7


def transcribe(audio: np.ndarray) -> str:
    model = get_whisper()
    t = time.perf_counter()
    rms = float(np.sqrt(np.mean(audio ** 2))) if len(audio) else 0.0
    if rms < C.MIN_RMS:
        logger.info(f"[zse-asr] too quiet (rms {rms:.4f}), ignored")
        return ""
    with _whisper_lock:
        dur = len(audio) / SR
        segments, info = model.transcribe(
            audio, language="pl", beam_size=1, vad_filter=False,
            condition_on_previous_text=False, initial_prompt=C.WHISPER_PROMPT,
            no_speech_threshold=0.5, temperature=0.0,
            max_new_tokens=int(12 + dur * 9))   # ~4 tokens/s of Polish speech; the cap also stops repetition loops
        segs = list(segments)
    kept = [s for s in segs if s.no_speech_prob < 0.5 and s.avg_logprob > -1.0]
    if len(kept) < len(segs):
        logger.info(f"[zse-asr] dropped {len(segs)-len(kept)} uncertain segment(s): "
                    + "; ".join(f"{logtext.shown(s.text.strip())} nsp={s.no_speech_prob:.2f} lp={s.avg_logprob:.2f}"
                                for s in segs if s not in kept))
    text = " ".join(s.text.strip() for s in kept).strip()
    # large-v3-turbo on noise sometimes starts with the prompt itself ("Pytania o szkołę, ...")
    text = re.sub(r"^\s*pytania o szkoł\w*( ZSE)?( w Zduńskiej Woli)?[\s,:.]*", "", text, flags=re.I).strip()
    if text and _copies_prompt(text):
        logger.info(f"[zse-asr] dropped prompt echo: {logtext.shown(text)}")
        text = ""
    if _HALLUCINATIONS.search(text) and len(text) < 60:
        logger.info(f"[zse-asr] dropped hallucination: {logtext.shown(text)}")
        text = ""
    # repetition loop ("A, w A, w A, w ..."): keep the first occurrence
    m = re.match(r"^(.{6,}?)(?:[\s,.]*\1){2,}", text)
    if m:
        logger.info(f"[zse-asr] collapsed repetition loop: {logtext.shown(text[:80])}")
        text = m.group(1).strip(" ,")
    logger.info(f"[zse-asr] {len(audio)/SR:.1f}s audio -> {time.perf_counter()-t:.2f}s: {logtext.shown(text)}")
    return text


class StreamingVAD:
    """Feeds 16 kHz float32 audio; reports speech start, barge-in and finished utterances."""

    def __init__(self):
        from silero_vad import VADIterator
        self.it = VADIterator(get_vad_model(), threshold=C.VAD_THRESHOLD, sampling_rate=SR,
                              min_silence_duration_ms=C.VAD_SILENCE_MS, speech_pad_ms=150)
        self.pending = np.zeros(0, np.float32)
        self.preroll = np.zeros(0, np.float32)
        self.speech = []
        self.in_speech = False
        self.speech_samples = 0
        self.barge_sent = 0

    def current_audio(self) -> np.ndarray:
        """Speech captured so far in the ongoing utterance (for barge-in verification)."""
        return np.concatenate(self.speech) if self.speech else np.zeros(0, np.float32)

    def reset(self):
        self.it.reset_states()
        self.speech, self.in_speech, self.speech_samples, self.barge_sent = [], False, 0, 0

    def feed(self, audio: np.ndarray):
        """Returns events: ('start',), ('barge',), ('noise',), ('utterance', np.ndarray)."""
        events = []
        self.pending = np.concatenate([self.pending, audio])
        while len(self.pending) >= VAD_CHUNK:
            chunk, self.pending = self.pending[:VAD_CHUNK], self.pending[VAD_CHUNK:]
            res = self.it(torch.from_numpy(chunk), return_seconds=False)
            if res and "start" in res and not self.in_speech:
                self.in_speech = True
                self.speech = [self.preroll.copy()]
                self.speech_samples = 0
                self.barge_sent = 0
                events.append(("start",))
            if self.in_speech:
                self.speech.append(chunk)
                self.speech_samples += VAD_CHUNK
                # barge-in checks at BARGE_IN_MS and again at 1 s, in case the first was unclear
                marks = (SR * C.BARGE_IN_MS // 1000, SR)
                if self.barge_sent < len(marks) and self.speech_samples >= marks[self.barge_sent]:
                    self.barge_sent += 1
                    events.append(("barge",))
                too_long = self.speech_samples >= SR * C.MAX_UTTERANCE_S
                if (res and "end" in res) or too_long:
                    self.in_speech = False
                    audio_utt = np.concatenate(self.speech)
                    self.speech = []
                    if too_long:
                        self.it.reset_states()
                    if self.speech_samples >= SR * C.MIN_UTTERANCE_MS / 1000:
                        events.append(("utterance", audio_utt))
                    else:
                        events.append(("noise",))
            else:
                self.preroll = np.concatenate([self.preroll, chunk])[-int(SR * 0.3):]
        return events
