#!/bin/bash
# Maintainer: pack the avatar + wav2lip weights and upload them as GitHub Release "assets-v1" (needs gh with repo scope).
set -euo pipefail
ZSE_HOME="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ZSE_HOME"
REPO=${ZSE_REPO:-konradxmalinowski/zse-avatar}
TAG=${ASSETS_TAG:-assets-v1}
AV=${AVATAR_ID:-zse_kuba3}
mkdir -p downloads
tar -czf downloads/$AV.tar.gz -C LiveTalking/data/avatars $AV
cp LiveTalking/models/wav2lip.pth downloads/wav2lip.pth
(cd downloads && sha256sum wav2lip.pth $AV.tar.gz) > assets.sha256
(cd models/piper && sha256sum pl_PL-mc_speech-medium.onnx pl_PL-mc_speech-medium.onnx.json) >> assets.sha256
cat assets.sha256
gh release view "$TAG" -R "$REPO" >/dev/null 2>&1 || \
  gh release create "$TAG" -R "$REPO" --title "Assets v1 (avatar + wav2lip)" \
     --notes "Large binary assets for scripts/fetch-assets.sh. Not for public redistribution (see the licence section in README)."
gh release upload "$TAG" -R "$REPO" --clobber downloads/wav2lip.pth downloads/$AV.tar.gz
echo "uploaded. Commit assets.sha256."
