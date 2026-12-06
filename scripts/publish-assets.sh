#!/bin/bash
# Maintainer: pack an avatar + wav2lip weights and upload them as a GitHub Release (needs gh with repo scope).
# Examples: bash scripts/publish-assets.sh                         (default avatar zse_android1 into assets-v2,
#                                                                    wav2lip.pth is uploaded there again)
#           AVATAR_ID=zse_kuba3 bash scripts/publish-assets.sh      (zse_kuba3 into assets-v1)
# assets.sha256 keeps the lines of other avatars; the lines of the uploaded files are replaced or appended.
set -euo pipefail
ZSE_HOME="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ZSE_HOME"
source scripts/avatar-default.sh
REPO=${ZSE_REPO:-konradxmalinowski/zse-avatar}
AV=${AVATAR_ID:-$ZSE_DEFAULT_AVATAR}
case "$AV" in zse_android*) DEFAULT_TAG=assets-v2 ;; *) DEFAULT_TAG=assets-v1 ;; esac
TAG=${ASSETS_TAG:-$DEFAULT_TAG}
[ -d "LiveTalking/data/avatars/$AV/ref_imgs" ] || { echo "no finished avatar $AV in LiveTalking/data/avatars (run scripts/build-avatar.sh)" >&2; exit 1; }
mkdir -p downloads
tar --exclude=.local-build --exclude=.release-sha256 -czf downloads/$AV.tar.gz -C LiveTalking/data/avatars $AV
cp LiveTalking/models/wav2lip.pth downloads/wav2lip.pth
NEW=$(mktemp)
trap 'rm -f "$NEW"' EXIT
(cd downloads && sha256sum wav2lip.pth $AV.tar.gz) > "$NEW"
[ ! -d models/piper ] || (cd models/piper && sha256sum pl_PL-mc_speech-medium.onnx pl_PL-mc_speech-medium.onnx.json) >> "$NEW"
touch assets.sha256
awk 'NR==FNR { h[$2] = $1; order[++n] = $2; next }
     { if ($2 in h) { print h[$2] "  " $2; seen[$2] = 1 } else print }
     END { for (i = 1; i <= n; i++) if (!(order[i] in seen)) print h[order[i]] "  " order[i] }' "$NEW" assets.sha256 > assets.sha256.tmp
mv assets.sha256.tmp assets.sha256
cat assets.sha256
gh release view "$TAG" -R "$REPO" >/dev/null 2>&1 || \
  gh release create "$TAG" -R "$REPO" --title "Assets ${TAG#assets-} (avatar + wav2lip)" \
     --notes "Large binary assets for scripts/fetch-assets.sh. Not for public redistribution (see the licence section in README)."
gh release upload "$TAG" -R "$REPO" --clobber downloads/wav2lip.pth downloads/$AV.tar.gz
echo "uploaded to $TAG. Commit assets.sha256."
