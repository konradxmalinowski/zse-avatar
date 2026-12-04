#!/bin/bash
# Download large assets that are not in git:
#   - Piper voice pl_PL-mc_speech-medium (CC0, Hugging Face rhasspy/piper-voices v1.0.0)
#   - avatar AVATAR_ID + wav2lip256 weights (public GitHub Release ASSETS_TAG of this repo, no login needed)
#     defaults: zse_kuba3 from "assets-v1"; any zse_android* avatar comes from "assets-v2" unless ASSETS_TAG is set
# All files are verified with SHA-256 (assets.sha256).
set -euo pipefail
ZSE_HOME="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
REPO=${ZSE_REPO:-konradxmalinowski/zse-avatar}
AV=${AVATAR_ID:-zse_kuba3}
case "$AV" in zse_android*) DEFAULT_TAG=assets-v2 ;; *) DEFAULT_TAG=assets-v1 ;; esac
TAG=${ASSETS_TAG:-$DEFAULT_TAG}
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
  # --ignore-missing would pass silently for an archive that has no line in assets.sha256
  grep -q "  $AV.tar.gz\$" "$SUMS" || { echo "assets.sha256 has no checksum for $AV.tar.gz (publish it first)" >&2; exit 1; }
  for name in wav2lip.pth "$AV.tar.gz"; do
    curl -fL --retry 3 -o "$DL/$name" "https://github.com/$REPO/releases/download/$TAG/$name"
  done
  (cd "$DL" && sha256sum -c --ignore-missing "$SUMS")
  cp "$DL/wav2lip.pth" "$LT_DATA/models/wav2lip.pth"
  tar -xzf "$DL/$AV.tar.gz" -C "$LT_DATA/data/avatars"
fi
echo "assets ok"
