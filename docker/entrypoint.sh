#!/bin/bash
# Container start: download missing assets/models (first run only, kept in volumes), then run the avatar.
# Without AVATAR_ID the default avatar is used, or zse_kuba3 while the default is not published (fetch-assets.sh).
set -euo pipefail
cd /opt/zse
# 3: the default avatar download was interrupted; start with the older one, the next container start resumes it
rc=0
bash scripts/fetch-assets.sh || rc=$?
[ "$rc" = 0 ] || [ "$rc" = 3 ] || exit "$rc"

LLM_MODEL=${LLM_MODEL:-qwen3.5:4b}
echo "waiting for Ollama at $OLLAMA_URL ..."
for i in $(seq 60); do curl -sf "$OLLAMA_URL/api/version" >/dev/null && break; sleep 2; done
if ! curl -sf "$OLLAMA_URL/api/show" -d "{\"model\":\"$LLM_MODEL\"}" >/dev/null; then
  echo "pulling $LLM_MODEL (first run, ~3 GB) ..."
  curl -sf "$OLLAMA_URL/api/pull" -d "{\"model\":\"$LLM_MODEL\",\"stream\":false}" >/dev/null
fi
exec bash start.sh
