#!/bin/bash
# Start the ZSE avatar (LiveTalking + wav2lip + Piper + faster-whisper + Ollama).
# Usage: bash start.sh            (foreground, log also in server.log)
#        bash start.sh --bg       (background, detached)
# Env overrides: AVATAR_ID, VOICE, LLM_MODEL, WHISPER_MODEL, BATCH_SIZE, STUN, OLLAMA_URL (see README)
set -e
source "$(dirname "${BASH_SOURCE[0]}")/env.sh"
cd "$ZSE_HOME/LiveTalking"
export PYTORCH_CUDA_ALLOC_CONF=expandable_segments:True
AVATAR_ID=${AVATAR_ID:-zse_kuba3}
VOICE=${VOICE:-pl_PL-mc_speech-medium}
export LLM_MODEL=${LLM_MODEL:-qwen3.5:4b}
export OLLAMA_URL=${OLLAMA_URL:-http://127.0.0.1:11434}

# GPU memory profile: cards below ~7.5 GB (e.g. laptop RTX PRO 500 Blackwell, 6 GB) get the lighter Whisper
# (large-v3-turbo: ~0.7 GB less VRAM, ~3x faster decoding, WER 6.8 % vs 5.2 %) and a smaller LLM context.
VRAM_MB=$(nvidia-smi --query-gpu=memory.total --format=csv,noheader,nounits 2>/dev/null | head -1 | tr -dc 0-9)
if [ "${ZSE_PROFILE:-auto}" = "6gb" ] || { [ "${ZSE_PROFILE:-auto}" = "auto" ] && [ -n "$VRAM_MB" ] && [ "$VRAM_MB" -lt 7500 ]; }; then
  echo "Profil 6 GB (VRAM ${VRAM_MB:-?} MiB): Whisper large-v3-turbo, kontekst LLM 3072"
  export WHISPER_MODEL=${WHISPER_MODEL:-large-v3-turbo}
  export LLM_NUM_CTX=${LLM_NUM_CTX:-3072}
  BATCH_SIZE=${BATCH_SIZE:-4}
fi

# Ollama must be up. The model is preloaded only after the app has taken its GPU memory (Whisper, wav2lip),
# so Ollama fits into what is left (on 6 GB cards it may keep a few layers on the CPU instead of running out of memory).
# Same num_ctx as the app's requests – a different value would make Ollama reload the model on the first question.
for i in $(seq 30); do curl -sf "$OLLAMA_URL/api/version" >/dev/null && break; sleep 1; done
curl -sf "$OLLAMA_URL/api/version" >/dev/null || { echo "Ollama nie odpowiada pod $OLLAMA_URL (sudo systemctl start ollama)"; exit 1; }
curl -s "$OLLAMA_URL/api/generate" -d "{\"model\":\"$LLM_MODEL\",\"keep_alive\":0}" >/dev/null   # unload stale copy
(
  for i in $(seq 180); do curl -sf -o /dev/null "http://127.0.0.1:${PORT:-8010}/zse/index.html" && break; sleep 1; done
  curl -s "$OLLAMA_URL/api/generate" \
       -d "{\"model\":\"$LLM_MODEL\",\"keep_alive\":-1,\"options\":{\"num_ctx\":${LLM_NUM_CTX:-4096}}}" >/dev/null
) &

pkill -f "app.py --transport webrtc" 2>/dev/null && sleep 2 || true
CMD=(python app.py --transport webrtc --model wav2lip --avatar_id "$AVATAR_ID" --tts piper --REF_FILE "$VOICE"
     --batch_size "${BATCH_SIZE:-8}" --max_session "${MAX_SESSION:-2}" --listenport "${PORT:-8010}" --stun "${STUN:-}")
if [ "$1" = "--bg" ]; then
  # setsid + </dev/null: fully detached, survives closing the wsl.exe / terminal that started it
  setsid nohup "${CMD[@]}" < /dev/null > "$ZSE_HOME/server.log" 2>&1 &
  echo "Uruchomiono w tle (PID $!). Log: $ZSE_HOME/server.log  ->  http://localhost:${PORT:-8010}/"
elif [ -n "$ZSE_DOCKER" ]; then
  exec "${CMD[@]}"
else
  # all-day show: if the server ever crashes, start it again (Ctrl+C / closing the window stops for good)
  : > "$ZSE_HOME/server.log"
  STOP=
  trap 'STOP=1' INT TERM HUP
  while :; do
    "${CMD[@]}" 2>&1 | tee -a "$ZSE_HOME/server.log"
    rc=${PIPESTATUS[0]}
    { [ -n "$STOP" ] || [ "$rc" = 0 ] || [ "$rc" = 130 ]; } && break
    echo "$(date '+%F %T') [start.sh] serwer zakończył się błędem (kod $rc) – ponowne uruchomienie za 3 s" \
      | tee -a "$ZSE_HOME/server.log"
    sleep 3
  done
fi
