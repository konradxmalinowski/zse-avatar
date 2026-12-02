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

# Ollama must be up; preload the model so the first answer is fast
for i in $(seq 30); do curl -sf "$OLLAMA_URL/api/version" >/dev/null && break; sleep 1; done
curl -sf "$OLLAMA_URL/api/version" >/dev/null || { echo "Ollama nie odpowiada pod $OLLAMA_URL (sudo systemctl start ollama)"; exit 1; }
curl -s "$OLLAMA_URL/api/generate" -d "{\"model\":\"$LLM_MODEL\",\"keep_alive\":-1}" >/dev/null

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
  "${CMD[@]}" 2>&1 | tee "$ZSE_HOME/server.log"
fi
