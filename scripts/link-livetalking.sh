#!/bin/bash
# Check out upstream LiveTalking at the pinned commit, apply our patch, link our code (app/) into it.
# Development: edit files in app/ (they are symlinked). After changing upstream files, refresh the patch:
#   (cd LiveTalking && git diff > ../patches/livetalking.patch)
set -euo pipefail
ZSE_HOME="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
LT="$ZSE_HOME/LiveTalking"
COMMIT=$(cat "$ZSE_HOME/patches/LIVETALKING_COMMIT")

if [ ! -d "$LT/.git" ]; then
  git clone -q https://github.com/lipku/LiveTalking.git "$LT"
fi
cd "$LT"
if [ "$(git rev-parse HEAD)" != "$COMMIT" ]; then
  git fetch -q origin && git checkout -q "$COMMIT"
fi
if git diff --quiet; then
  git apply "$ZSE_HOME/patches/livetalking.patch"
  echo "patch applied"
elif git apply --reverse --check "$ZSE_HOME/patches/livetalking.patch" 2>/dev/null; then
  echo "patch already applied"
else
  echo "UWAGA: LiveTalking ma lokalne zmiany niezgodne z patches/livetalking.patch – sprawdź 'git diff' w $LT"; exit 1
fi

ln -sfn ../app/zse "$LT/zse"
ln -sfn ../../app/tts/piper.py "$LT/tts/piper.py"
ln -sfn ../../app/web/zse "$LT/web/zse"
mkdir -p "$LT/data/avatars" "$LT/models"
echo "LiveTalking @ ${COMMIT:0:10} ready"
