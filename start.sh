#!/bin/bash
# Start the ZSE avatar (LiveTalking + wav2lip + Piper + faster-whisper + Ollama).
# Usage: bash start.sh            (foreground, log also in server.log)
#        bash start.sh --bg       (background, detached)
#        bash start.sh --stop     (stop the server and its restart loop; used by the launchers after an update)
#        bash start.sh --is-stale (exit 0 if the running server differs from what a start would run now)
# Env overrides: AVATAR_ID, VOICE, LLM_MODEL, WHISPER_MODEL, BATCH_SIZE, STUN, OLLAMA_URL (see README)
# Per-laptop settings: local.env (gitignored, KEY=VALUE lines); explicit environment > local.env > defaults below.
set -e
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
source "$HERE/scripts/avatar-default.sh"

if [ -f "$HERE/local.env" ]; then
  while IFS='=' read -r k v || [ -n "$k" ]; do
    k=${k//[[:space:]]/} v=${v%$'\r'}
    [[ $k =~ ^[A-Za-z_][A-Za-z0-9_]*$ ]] || continue
    v=${v#"${v%%[![:space:]]*}"} && v=${v%"${v##*[![:space:]]}"}
    v=${v#\"} v=${v%\"}
    [ -n "${!k:-}" ] || export "$k=$v"     # first line wins; a variable set (non-empty) in the environment wins
  done <"$HERE/local.env"
fi

# Avatar actually started: AVATAR_ID or the default, but the fallback while the chosen one is not on disk
# (the default is not published yet; a fresh machine has only the fallback from assets-v1).
AVATAR_ID=${AVATAR_ID:-$ZSE_DEFAULT_AVATAR}
AVATAR_NOTE=
_avs="$HERE/LiveTalking/data/avatars"
if [ ! -d "$_avs/$AVATAR_ID/ref_imgs" ] && [ "$AVATAR_ID" != "$ZSE_FALLBACK_AVATAR" ] \
   && [ -d "$_avs/$ZSE_FALLBACK_AVATAR/ref_imgs" ]; then
  if [ -s "$HERE/.git/zse-assets-pending" ] || [ -s "${DL_DIR:-$HERE/downloads}/.assets-pending" ]; then
    AVATAR_NOTE="pobieranie awatara $AVATAR_ID nie zostalo dokonczone, startuje $ZSE_FALLBACK_AVATAR; skrot wznowi pobieranie przy nastepnym uruchomieniu"
  else
    AVATAR_NOTE="awatar $AVATAR_ID nie jest zbudowany ani pobrany, startuje $ZSE_FALLBACK_AVATAR; zbuduj go: Zbuduj-awatara.cmd"
  fi
  AVATAR_ID=$ZSE_FALLBACK_AVATAR
fi

# .git/zse-running holds what the server was started from (commit, local.env, avatar); the launchers restart it
# when a start now would differ.
running_file() { local d; d=$(git -C "$HERE" rev-parse --absolute-git-dir 2>/dev/null) && echo "$d/zse-running"; }
running_id() {
  git -C "$HERE" rev-parse HEAD 2>/dev/null || true
  if [ -f "$HERE/local.env" ]; then echo "local.env $(sha1sum <"$HERE/local.env" | cut -c1-12)"; fi
  echo "avatar $AVATAR_ID"
}
record_running() { local f; if f=$(running_file); then running_id >"$f" 2>/dev/null || true; fi; }
if [ "${1:-}" = "--is-stale" ]; then
  pgrep -u "$(id -u)" -f "app.py --transport webrtc" >/dev/null || exit 1
  f=$(running_file) || exit 1
  if [ ! -s "$f" ]; then echo "Dzialajacy serwer nie zapisal swojej wersji (starszy start.sh), ponowne uruchomienie."; exit 0; fi
  [ "$(cat "$f")" = "$(running_id)" ] && exit 1
  echo "Dzialajacy serwer ma inna wersje kodu, ustawien (local.env) albo awatara niz teraz: ponowne uruchomienie."
  exit 0
fi
# Restart loops of other foreground starts ("bash start.sh" ends the command line), not this script nor its own
# subshells (a command substitution is a forked copy of this script with the same command line).
other_loops() {
  local p pat="/$(basename "$HERE")/start\.sh\$"
  for p in $(pgrep -u "$(id -u)" -f "$pat" || true); do
    [ "$p" = "$$" ] || [ "$(ps -o ppid= -p "$p" 2>/dev/null | tr -d ' ')" = "$$" ] || echo "$p"
  done
}
# Stop a running server together with its restart loop. Killing only the server is not enough: the loop would start
# it again, load the models into GPU memory once more and fail on the busy port, over and over.
stop_running() {
  local loops
  loops=$(other_loops)
  # TERM first reaches the restart loop below (its trap sets STOP), so the loop ends instead of restarting.
  [ -z "$loops" ] || kill $loops 2>/dev/null || true
  [ -z "$loops" ] || sleep 1
  pkill -u "$(id -u)" -f "app.py --transport webrtc" 2>/dev/null || true
  for i in $(seq 15); do pgrep -u "$(id -u)" -f "app.py --transport webrtc" >/dev/null || break; sleep 1; done
  pkill -9 -u "$(id -u)" -f "app.py --transport webrtc" 2>/dev/null || true
  for i in $(seq 10); do [ -n "$(other_loops)" ] || break; sleep 1; done
}
if [ "${1:-}" = "--stop" ]; then
  stop_running
  f=$(running_file) && rm -f "$f"
  echo "Serwer zatrzymany."
  exit 0
fi
source "$(dirname "${BASH_SOURCE[0]}")/env.sh"
cd "$ZSE_HOME/LiveTalking"
export PYTORCH_CUDA_ALLOC_CONF=expandable_segments:True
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
# Same num_ctx as the app's requests: a different value makes Ollama reload the model on the first question.
for i in $(seq 30); do curl -sf "$OLLAMA_URL/api/version" >/dev/null && break; sleep 1; done
curl -sf "$OLLAMA_URL/api/version" >/dev/null || { echo "Ollama nie odpowiada pod $OLLAMA_URL (sudo systemctl start ollama)"; exit 1; }
curl -s "$OLLAMA_URL/api/generate" -d "{\"model\":\"$LLM_MODEL\",\"keep_alive\":0}" >/dev/null   # unload stale copy
(
  for i in $(seq 180); do curl -sf -o /dev/null "http://127.0.0.1:${PORT:-8010}/zse/index.html" && break; sleep 1; done
  curl -s "$OLLAMA_URL/api/generate" \
       -d "{\"model\":\"$LLM_MODEL\",\"keep_alive\":-1,\"options\":{\"num_ctx\":${LLM_NUM_CTX:-4096}}}" >/dev/null
) &

# One server per machine: a new start replaces the running one (and its restart loop, see stop_running).
if pgrep -u "$(id -u)" -f "app.py --transport webrtc" >/dev/null || [ -n "$(other_loops)" ]; then
  echo "Zatrzymuję poprzednio uruchomiony serwer awatara."
  stop_running
  sleep 1
fi
CMD=(python app.py --transport webrtc --model wav2lip --avatar_id "$AVATAR_ID" --tts piper --REF_FILE "$VOICE"
     --batch_size "${BATCH_SIZE:-8}" --max_session "${MAX_SESSION:-2}" --listenport "${PORT:-8010}" --stun "${STUN:-}")
if [ "$1" = "--bg" ]; then
  # setsid + </dev/null: fully detached, survives closing the wsl.exe / terminal that started it
  [ -z "$AVATAR_NOTE" ] || echo "$AVATAR_NOTE"
  record_running
  setsid nohup "${CMD[@]}" < /dev/null > "$ZSE_HOME/server.log" 2>&1 &
  echo "Uruchomiono w tle (PID $!). Log: $ZSE_HOME/server.log  ->  http://localhost:${PORT:-8010}/"
elif [ -n "$ZSE_DOCKER" ]; then
  [ -z "$AVATAR_NOTE" ] || echo "$AVATAR_NOTE"
  exec "${CMD[@]}"
else
  # all-day show: if the server ever crashes, start it again (Ctrl+C / closing the window stops for good)
  : > "$ZSE_HOME/server.log"
  [ -z "$AVATAR_NOTE" ] || echo "$(date '+%F %T') [start.sh] $AVATAR_NOTE" | tee -a "$ZSE_HOME/server.log"
  STOP=
  trap 'STOP=1' INT TERM HUP

  # The loop below only sees the process exit, so a hung server is killed here after WATCHDOG_FAILS failed polls.
  # Connection refused means down or still loading, not a failure.
  WATCHDOG_INTERVAL=${WATCHDOG_INTERVAL:-10}
  WATCHDOG_FAILS=${WATCHDOG_FAILS:-3}
  WATCHDOG_START_S=${WATCHDOG_START_S:-600}
  (
    url="http://127.0.0.1:${PORT:-8010}/zse/health"
    healthy_once= fails=0 since=$SECONDS
    while sleep "$WATCHDOG_INTERVAL"; do
      curl -sf -m 5 -o /dev/null "$url" && rc=0 || rc=$?   # set -e is inherited here
      if [ $rc = 0 ]; then
        healthy_once=1 fails=0
      elif [ $rc = 7 ]; then          # connection refused: restarting or still loading
        healthy_once= fails=0 since=$SECONDS
      elif [ -n "$healthy_once" ] || [ $((SECONDS - since)) -ge "$WATCHDOG_START_S" ]; then
        fails=$((fails + 1))
        if [ "$fails" -ge "$WATCHDOG_FAILS" ]; then
          echo "$(date '+%F %T') [start.sh] /zse/health nie odpowiada ($fails prób z rzędu), zabijam serwer" \
            | tee -a "$ZSE_HOME/server.log"
          pids=$(pgrep -f "app.py --transport webrtc" || true)
          # SIGTERM is ignored while the event loop is blocked, hence SIGKILL on the same PIDs (not on the restarted server)
          [ -n "$pids" ] && { kill $pids 2>/dev/null || true; sleep 5; kill -9 $pids 2>/dev/null || true; }
          healthy_once= fails=0 since=$SECONDS
        fi
      fi
    done
  ) &
  WATCHDOG=$!
  trap 'kill $WATCHDOG 2>/dev/null; f=$(running_file) && rm -f "$f"' EXIT
  while :; do
    record_running
    "${CMD[@]}" 2>&1 | tee -a "$ZSE_HOME/server.log"
    rc=${PIPESTATUS[0]}
    { [ -n "$STOP" ] || [ "$rc" = 0 ] || [ "$rc" = 130 ]; } && break
    echo "$(date '+%F %T') [start.sh] serwer zakończył się błędem (kod $rc), ponowne uruchomienie za 3 s" \
      | tee -a "$ZSE_HOME/server.log"
    sleep 3
  done
fi
