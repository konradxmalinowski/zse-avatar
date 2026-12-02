#!/bin/bash
# Download large assets that are not in git:
#   - Piper voice pl_PL-mc_speech-medium (CC0, Hugging Face rhasspy/piper-voices v1.0.0)
#   - avatar "zse_kuba3" + wav2lip256 weights (GitHub Release "assets-v1" of this repo; private → needs
#     `gh auth login` or GH_TOKEN with read access to the repo)
# All files are verified with SHA-256 (assets.sha256).
set -euo pipefail
ZSE_HOME="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
REPO=${ZSE_REPO:-konradxmalinowski/zse-avatar}
TAG=${ASSETS_TAG:-assets-v1}
AV=${AVATAR_ID:-zse_kuba3}
LT_DATA=${LT_DATA:-$ZSE_HOME/LiveTalking}       # where data/avatars and models/wav2lip.pth go
VOICES=${PIPER_VOICE_DIR:-$ZSE_HOME/models/piper}
DL=${DL_DIR:-$ZSE_HOME/downloads}
SUMS="$ZSE_HOME/assets.sha256"
mkdir -p "$VOICES" "$LT_DATA/models" "$LT_DATA/data/avatars" "$DL"

HF=https://huggingface.co/rhasspy/piper-voices/resolve/v1.0.0/pl/pl_PL/mc_speech/medium
for f in pl_PL-mc_speech-medium.onnx pl_PL-mc_speech-medium.onnx.json; do
  [ -s "$VOICES/$f" ] || curl -fL --retry 3 -o "$VOICES/$f" "$HF/$f"
done
(cd "$VOICES" && sha256sum -c --ignore-missing "$SUMS")

if [ ! -s "$LT_DATA/models/wav2lip.pth" ] || [ ! -d "$LT_DATA/data/avatars/$AV/ref_imgs" ]; then
  if command -v gh >/dev/null && gh auth status >/dev/null 2>&1; then
    gh release download "$TAG" -R "$REPO" -D "$DL" --clobber -p wav2lip.pth -p "$AV.tar.gz"
  else
    : "${GH_TOKEN:?Brak dostępu do GitHub Release – zaloguj się (gh auth login) albo ustaw GH_TOKEN}"
    api="https://api.github.com/repos/$REPO/releases"
    json=$(curl -fsSL -H "Authorization: Bearer $GH_TOKEN" "$api/tags/$TAG")
    for name in wav2lip.pth "$AV.tar.gz"; do
      id=$(printf '%s' "$json" | python3 -c "import json,sys; print(next(a['id'] for a in json.load(sys.stdin)['assets'] if a['name']==sys.argv[1]))" "$name")
      curl -fL --retry 3 -H "Authorization: Bearer $GH_TOKEN" -H "Accept: application/octet-stream" \
           -o "$DL/$name" "$api/assets/$id"
    done
  fi
  (cd "$DL" && sha256sum -c --ignore-missing "$SUMS")
  cp "$DL/wav2lip.pth" "$LT_DATA/models/wav2lip.pth"
  tar -xzf "$DL/$AV.tar.gz" -C "$LT_DATA/data/avatars"
fi
echo "assets ok"
