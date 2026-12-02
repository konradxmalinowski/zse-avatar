# Usage: source env.sh   (from anywhere)
# Activates the project venv and exposes CUDA libs (cuBLAS/cuDNN from pip wheels) for faster-whisper.
export ZSE_HOME="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
[ -f "$ZSE_HOME/.venv/bin/activate" ] && source "$ZSE_HOME/.venv/bin/activate"
_NV="$(python3 -c 'import os,sys; print(next((os.path.join(p,"nvidia") for p in sys.path if os.path.isdir(os.path.join(p,"nvidia"))), ""))' 2>/dev/null)"
[ -n "$_NV" ] && export LD_LIBRARY_PATH="$_NV/cublas/lib:$_NV/cudnn/lib:${LD_LIBRARY_PATH:-}"
export HF_HOME="${HF_HOME:-$ZSE_HOME/models/hf}"
export PIPER_VOICE_DIR="${PIPER_VOICE_DIR:-$ZSE_HOME/models/piper}"
# Models are downloaded once by scripts/setup.sh; afterwards never touch the network at start-up
# (the show may run without internet). setup.sh / Docker first run set HF_HUB_OFFLINE=0.
export HF_HUB_OFFLINE="${HF_HUB_OFFLINE:-1}"
export TRANSFORMERS_OFFLINE="${TRANSFORMERS_OFFLINE:-$HF_HUB_OFFLINE}"
