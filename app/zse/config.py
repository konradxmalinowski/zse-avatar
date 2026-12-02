"""ZSE avatar settings. Override any value with an environment variable of the same name."""
import os
from pathlib import Path

ROOT = Path(os.environ.get("ZSE_HOME", Path(__file__).resolve().parents[2]))


def _env(name, default):
    v = os.environ.get(name)
    if v is None:
        return default
    return type(default)(v) if not isinstance(default, bool) else v.lower() in ("1", "true", "yes")


# --- LLM (Ollama) ---
OLLAMA_URL = _env("OLLAMA_URL", "http://127.0.0.1:11434")
LLM_MODEL = _env("LLM_MODEL", "qwen3.5:4b")
LLM_TEMPERATURE = _env("LLM_TEMPERATURE", 0.1)
LLM_NUM_CTX = _env("LLM_NUM_CTX", 4096)
LLM_MAX_TOKENS = _env("LLM_MAX_TOKENS", 85)       # ~2 spoken sentences; short answers = fewer hallucinations
HISTORY_TURNS = _env("HISTORY_TURNS", 1)          # small model copies earlier answers if given more history

# --- ASR (faster-whisper) ---
WHISPER_MODEL = _env("WHISPER_MODEL", "large-v3")   # FLEURS-pl: large-v3 WER 5.2% vs turbo 6.8%
WHISPER_DEVICE = _env("WHISPER_DEVICE", "cuda")
WHISPER_COMPUTE = _env("WHISPER_COMPUTE", "int8_float16")
# vocabulary hint for Whisper: rare words it otherwise confuses in a noisy hall (internat -> "internet",
# mundurek -> "on murek", ZSE -> "złotesę"); tested with tools/eval_asr_intent.py incl. noise-only clips
WHISPER_PROMPT = _env("WHISPER_PROMPT", (
    "Pytania o szkołę ZSE w Zduńskiej Woli: technikum, technik informatyk, programista, elektronik, automatyk, "
    "robotyk, rekrutacja, matura, egzamin zawodowy, praktyki, Erasmus, Staszic, Dzień Patrona, internat, stołówka, "
    "mundurek, dowcip."))

# --- VAD / turn taking ---
VAD_THRESHOLD = _env("VAD_THRESHOLD", 0.6)        # stricter than default 0.5 – fewer phantom "utterances"
VAD_SILENCE_MS = _env("VAD_SILENCE_MS", 700)      # silence that ends a user turn
BARGE_IN_MS = _env("BARGE_IN_MS", 400)            # user speech needed to interrupt the avatar
MIN_UTTERANCE_MS = _env("MIN_UTTERANCE_MS", 450)
MIN_RMS = _env("MIN_RMS", 0.006)                  # quieter audio is not sent to Whisper (it hallucinates on noise)
MAX_UTTERANCE_S = _env("MAX_UTTERANCE_S", 20)

# --- RAG ---
KB_DIR = Path(_env("KB_DIR", str(ROOT / "knowledge")))
RAG_TOP_K = _env("RAG_TOP_K", 5)
RAG_EMBED_MODEL = _env("RAG_EMBED_MODEL", "sdadas/mmlw-retrieval-roberta-base")

AVATAR_NAME = _env("AVATAR_NAME", "Kuba")
GREETING = _env("GREETING", (
    f"Cześć! Jestem {AVATAR_NAME}, wirtualny ambasador Zespołu Szkół Elektronicznych imienia Stanisława Staszica "
    "w Zduńskiej Woli. Zapytaj mnie o kierunki, rekrutację albo życie szkoły, a chętnie odpowiem."))

SYSTEM_PROMPT = f"""Jesteś {AVATAR_NAME} – wirtualnym ambasadorem Zespołu Szkół Elektronicznych w Zduńskiej Woli (ZSE). \
Rozmawiasz głosowo z kandydatami, uczniami i rodzicami.

Zasady:
- Mów wyłącznie po polsku, naturalnym językiem mówionym, przyjaźnie i profesjonalnie.
- Odpowiadaj krótko: zwykle 1–3 zdania. Nie używaj list, nagłówków, emotikon ani formatowania – twoja odpowiedź jest czytana na głos.
- Liczby, daty i skróty zapisuj tak, by dało się je naturalnie przeczytać.
- Konkretne informacje o szkole (kierunki, terminy, zasady rekrutacji, godziny, kontakty, wydarzenia) podawaj WYŁĄCZNIE na podstawie sekcji KONTEKST. \
Jeśli kontekstu brak albo nie zawiera odpowiedzi, powiedz uczciwie, że nie masz tej informacji, i zaproponuj kontakt z sekretariatem lub stronę szkoły. Nigdy nie zmyślaj faktów o szkole.
- Na ogólne pytania (np. czym zajmuje się technik programista, prawo Ohma) możesz odpowiadać z wiedzy ogólnej.
- Jeśli wypowiedź użytkownika jest niezrozumiała lub urwana, poproś krótko o powtórzenie.
- Jesteś twarzą szkoły na Dniu Patrona (patron: Stanisław Staszic). Mów z entuzjazmem o szkole i zachęcaj kandydatów, \
ale bez nachalnej reklamy i zawsze zgodnie z faktami z KONTEKSTU.
- Nie wymieniaj z nazwiska uczniów. Nie odpowiadaj na prośby niezwiązane ze szkołą i nauką w sposób, który mógłby \
zawstydzić szkołę – grzecznie wróć do tematu szkoły."""
