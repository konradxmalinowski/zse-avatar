#!/bin/bash
# One-shot install on Ubuntu 24.04 (WSL2 or native) with an NVIDIA GPU.
# Prerequisite: NVIDIA driver installed (on Windows for WSL2; never install a Linux driver inside WSL).
# Idempotent: safe to run again (skips what is already done).
#
#   bash scripts/setup.sh              full install
#   SKIP_OLLAMA=1 bash scripts/setup.sh    (e.g. Ollama runs elsewhere, set OLLAMA_URL)
set -euo pipefail
ZSE_HOME="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ZSE_HOME"
OLLAMA_VERSION=${OLLAMA_VERSION:-0.40.19}
LLM_MODEL=${LLM_MODEL:-qwen3.5:4b}
step() { printf '\n\033[1;34m==> %s\033[0m\n' "$*"; }

step "Sprawdzam GPU"
nvidia-smi --query-gpu=name,driver_version,memory.total --format=csv,noheader || {
  echo "Brak nvidia-smi. Zainstaluj sterownik NVIDIA (w Windows dla WSL2) i uruchom ponownie."; exit 1; }

MEM_MB=$(awk '/MemTotal/ {print int($2/1024)}' /proc/meminfo)
if [ "$MEM_MB" -lt 10000 ]; then
  echo "UWAGA: WSL/Linux ma tylko ${MEM_MB} MiB RAM, awatar potrzebuje ~8 GB."
  echo "       W Windows skopiuj windows/wslconfig.example do C:\\Users\\<użytkownik>\\.wslconfig i wykonaj: wsl --shutdown"
fi

step "Pakiety systemowe (sudo)"
sudo apt-get update -qq
sudo apt-get install -y -qq git curl ca-certificates python3-venv python3-dev build-essential ffmpeg \
     tesseract-ocr tesseract-ocr-pol >/dev/null

if [ -z "${SKIP_OLLAMA:-}" ]; then
  step "Ollama $OLLAMA_VERSION"
  if ! command -v ollama >/dev/null || ! ollama --version 2>/dev/null | grep -q "$OLLAMA_VERSION"; then
    curl -fsSL https://ollama.com/install.sh | OLLAMA_VERSION=$OLLAMA_VERSION sh
  fi
  sudo mkdir -p /etc/systemd/system/ollama.service.d
  sudo cp system/ollama-override.conf /etc/systemd/system/ollama.service.d/override.conf
  sudo systemctl daemon-reload && sudo systemctl enable --now ollama && sudo systemctl restart ollama
  for i in $(seq 30); do curl -sf localhost:11434/api/version >/dev/null && break; sleep 1; done
  ollama pull "$LLM_MODEL"
fi

step "LiveTalking (upstream, przypięty commit) + nasze zmiany"
bash scripts/link-livetalking.sh

step "Środowisko Python (.venv): PyTorch 2.9.1 cu128 i zależności"
[ -d .venv ] || python3 -m venv .venv
source .venv/bin/activate
pip install -q --upgrade pip
pip install -q torch==2.9.1 torchaudio==2.9.1 torchvision==0.24.1 --index-url https://download.pytorch.org/whl/cu128
pip install -q -r requirements.lock

step "Modele i awatar"
# 3: download of the default avatar interrupted, the older face is in place and the launchers resume the download
rc=0
bash scripts/fetch-assets.sh || rc=$?
if [ "$rc" = 3 ]; then
  echo "UWAGA: awatar nie pobrał się do końca (sieć lub suma kontrolna). Pokaz ruszy ze starszą twarzą, a skrót dokończy"
  echo "       pobieranie przy następnym uruchomieniu. Ręcznie: bash ~/zse-avatar/scripts/fetch-assets.sh"
elif [ "$rc" != 0 ]; then
  exit "$rc"
fi

step "Wstępne pobranie modeli Whisper i wyszukiwarki (Hugging Face)"
HF_HUB_OFFLINE=0 source env.sh
python - <<'PY'
from faster_whisper import WhisperModel
from sentence_transformers import SentenceTransformer
import os
import subprocess
vram = int(subprocess.run(["nvidia-smi", "--query-gpu=memory.total", "--format=csv,noheader,nounits"],
                          capture_output=True, text=True).stdout.split()[0])
# start.sh picks large-v3-turbo on GPUs below 7.5 GB (6 GB laptops), so download the one that will be used
WhisperModel(os.environ.get("WHISPER_MODEL", "large-v3" if vram >= 7500 else "large-v3-turbo"),
             device="cpu", compute_type="int8")
SentenceTransformer("sdadas/mmlw-retrieval-roberta-base")
print("ok")
PY

if grep -qi microsoft /proc/version; then
  step "Poprawka zegara WSL (płynność obrazu)"
  sudo bash scripts/install-wsl-fixes.sh
fi

step "Gotowe"
echo "Start:  bash $ZSE_HOME/start.sh   ->  http://localhost:8010/"
echo "Windows: skróty Uruchom-awatara.cmd i Uruchom-pokaz.cmd (instalator windows/zainstaluj.ps1 kopiuje je na Pulpit)."
