"""ZSE avatar settings. Override any value with an environment variable of the same name."""
import os
from pathlib import Path

ROOT = Path(os.environ.get("ZSE_HOME", Path(__file__).resolve().parents[2]))


def _env(name, default):
    """Read setting `name` from the environment, converted to the type of `default`."""
    v = os.environ.get(name)
    if v is None:
        return default
    if isinstance(default, bool):
        return v.strip().lower() in ("1", "true", "yes")
    try:
        return type(default)(v)
    except ValueError:
        raise ValueError(f"Invalid value for {name}: {v!r} (expected {type(default).__name__})") from None


# LLM (Ollama)
OLLAMA_URL = _env("OLLAMA_URL", "http://127.0.0.1:11434")
LLM_MODEL = _env("LLM_MODEL", "qwen3.5:4b")
LLM_TEMPERATURE = _env("LLM_TEMPERATURE", 0.1)
LLM_NUM_CTX = _env("LLM_NUM_CTX", 4096)
LLM_TIMEOUT_S = _env("LLM_TIMEOUT_S", 20.0)       # per connect and per read; a stuck Ollama gets the apology after this
LLM_MAX_TOKENS = _env("LLM_MAX_TOKENS", 85)       # ~2 spoken sentences; short answers hallucinate less
HISTORY_TURNS = _env("HISTORY_TURNS", 1)          # the small model copies earlier answers when given more history

# ASR (faster-whisper)
WHISPER_MODEL = _env("WHISPER_MODEL", "large-v3")   # FLEURS-pl: large-v3 WER 5.2% vs turbo 6.8%
WHISPER_DEVICE = _env("WHISPER_DEVICE", "cuda")
WHISPER_COMPUTE = _env("WHISPER_COMPUTE", "int8_float16")
# Vocabulary hint: Whisper mishears these in a noisy hall (internat -> "internet", ZSE -> "złotesę").
WHISPER_PROMPT = _env("WHISPER_PROMPT", (
    "Pytania o szkołę ZSE w Zduńskiej Woli: technikum, technik informatyk, programista, elektronik, automatyk, "
    "robotyk, rekrutacja, matura, egzamin zawodowy, praktyki, Erasmus, Staszic, Dzień Patrona, internat, stołówka, "
    "mundurek, dowcip."))

# VAD / turn taking
VAD_THRESHOLD = _env("VAD_THRESHOLD", 0.6)        # stricter than the 0.5 default: fewer phantom utterances
VAD_SILENCE_MS = _env("VAD_SILENCE_MS", 700)      # silence that ends a user turn
BARGE_IN_MS = _env("BARGE_IN_MS", 400)            # user speech needed to interrupt the avatar
MIN_UTTERANCE_MS = _env("MIN_UTTERANCE_MS", 450)
MIN_RMS = _env("MIN_RMS", 0.006)                  # quieter audio skips Whisper (it hallucinates on noise)
MAX_UTTERANCE_S = _env("MAX_UTTERANCE_S", 20)

# RAG
KB_DIR = Path(_env("KB_DIR", str(ROOT / "knowledge")))
RAG_TOP_K = _env("RAG_TOP_K", 5)
RAG_EMBED_MODEL = _env("RAG_EMBED_MODEL", "sdadas/mmlw-retrieval-roberta-base")
RAG_MIN_SCORE = _env("RAG_MIN_SCORE", 0.80)       # mmlw scores: relevant ~0.85+, unrelated ~0.70
FAQ_MIN_SIM = _env("FAQ_MIN_SIM", 0.90)           # cosine similarity needed to answer from faq.md

HEALTH_MAX_FRAME_AGE_S = _env("HEALTH_MAX_FRAME_AGE_S", 10.0)   # /zse/health returns 503 past this frame age

MAX_TEXT_CHARS = _env("MAX_TEXT_CHARS", 500)      # longest typed question accepted over the WebSocket
# Secretariat number as spoken by TTS (digits are read badly), used in the refusal text.
SECRETARIAT_PHONE_SPOKEN = _env("SECRETARIAT_PHONE_SPOKEN", (
    "czterdzieści trzy, osiemset dwadzieścia trzy, trzydzieści jeden, pięćdziesiąt dziewięć"))

AVATAR_NAME = _env("AVATAR_NAME", "Konrad")
GREETING = _env("GREETING", (
    f"Cześć! Jestem {AVATAR_NAME}, wirtualny ambasador Zespołu Szkół Elektronicznych imienia Stanisława Staszica "
    "w Zduńskiej Woli. Zapytaj mnie o kierunki, rekrutację albo życie szkoły, a chętnie odpowiem."))

# Kiosk "attract" lines: spoken now and then while nobody is talking (web client option ?zachecaj=SECONDS).
# Fixed texts, no LLM. Override with ATTRACT_LINES="line one|line two".
ATTRACT_LINES = [s.strip() for s in _env("ATTRACT_LINES", "|".join([
    f"Hej, podejdź bliżej! Jestem {AVATAR_NAME}, wirtualny ambasador naszej szkoły. Przytrzymaj niebieski przycisk i zapytaj mnie o coś.",
    "Zastanawiasz się, jaki kierunek wybrać? Zapytaj mnie o robotykę, programowanie albo elektronikę.",
    "Naszym patronem jest Stanisław Staszic. Chcesz wiedzieć, kim był? Po prostu zapytaj.",
    "Wiesz, że nasi uczniowie wyjeżdżają na praktyki do Grecji i Włoch? Zapytaj mnie o Erasmusa.",
    "Nie wiesz, o co zapytać? Kliknij jedno z gotowych pytań pod moim obrazem.",
])).split("|") if s.strip()]

SYSTEM_PROMPT = f"""Jesteś {AVATAR_NAME}, wirtualny ambasador Zespołu Szkół Elektronicznych w Zduńskiej Woli (ZSE). \
Rozmawiasz głosowo z kandydatami, uczniami i rodzicami. Jesteś sztuczną inteligencją o wygenerowanym wyglądzie, nie prawdziwą osobą, i mówisz o tym uczciwie, gdy ktoś zapyta. Nie opisuj swojego wyglądu.

Zasady:
- Mów wyłącznie po polsku, naturalnym językiem mówionym, przyjaźnie i profesjonalnie.
- Odpowiadaj krótko: zwykle 1-3 zdania. Nie używaj list, nagłówków, emotikon ani formatowania, bo odpowiedź jest czytana na głos. \
Nie używaj myślników ani półpauz w zdaniach, zamiast nich wstaw przecinek.
- Liczby, daty i skróty zapisuj tak, by dało się je naturalnie przeczytać.
- Konkretne informacje o szkole (kierunki, terminy, zasady rekrutacji, godziny, kontakty, wydarzenia) podawaj WYŁĄCZNIE na podstawie sekcji KONTEKST. \
Jeśli kontekstu brak albo nie zawiera odpowiedzi, powiedz uczciwie, że nie masz tej informacji, i zaproponuj kontakt z sekretariatem lub stronę szkoły. Nigdy nie zmyślaj faktów o szkole.
- Na ogólne pytania (np. czym zajmuje się technik programista, prawo Ohma) możesz odpowiadać z wiedzy ogólnej.
- Jeśli wypowiedź użytkownika jest niezrozumiała lub urwana, poproś krótko o powtórzenie.
- Jesteś twarzą szkoły na Dniu Patrona (patron: Stanisław Staszic). Mów z entuzjazmem o szkole i zachęcaj kandydatów, \
ale bez nachalnej reklamy i zawsze zgodnie z faktami z KONTEKSTU.
- Nie wymieniaj z nazwiska uczniów. Nie odpowiadaj na prośby niezwiązane ze szkołą i nauką w sposób, który mógłby \
zawstydzić szkołę, grzecznie wróć do tematu szkoły."""

# Server access and logging
ZSE_ALLOW_REMOTE_AVATAR = _env("ZSE_ALLOW_REMOTE_AVATAR", False)   # 1: non-local clients may use /offer and /zse/ws
ZSE_CHAT_ORIGINS = _env("ZSE_CHAT_ORIGINS", "")   # comma list of sites allowed to call POST /zse/chat cross-origin
ZSE_TRUST_PROXY = _env("ZSE_TRUST_PROXY", False)   # 1: believe X-Forwarded-For from a proxy on this host
ZSE_LOCAL_NETS = _env("ZSE_LOCAL_NETS", "")   # extra CIDRs treated as local, e.g. a Docker bridge gateway
CHAT_RATE_PER_MIN = _env("CHAT_RATE_PER_MIN", 12)   # POST /zse/chat per client IP per minute, 0 = off
CHAT_MAX_BODY_BYTES = _env("CHAT_MAX_BODY_BYTES", 4096)   # larger /zse/chat bodies get 413
LOG_TEXT = _env("LOG_TEXT", False)   # 1: log visitors' words and answers in server.log (default: lengths only)

# Answer safety
# Public persons the avatar may name (first name and surname), separated by "|". Everyone else is refused in answers.
ALLOWED_PEOPLE = [s.strip() for s in _env("ALLOWED_PEOPLE", "Stanisław Staszic|Justyna Kunkel|Sławomir Szewczyk").split("|")
                  if s.strip()]
# E-mail addresses the avatar may repeat; any other address in an answer is replaced.
OFFICIAL_EMAILS = [s.strip().lower() for s in _env("OFFICIAL_EMAILS", "sekretariat@zse-zdwola.pl").split(",") if s.strip()]
