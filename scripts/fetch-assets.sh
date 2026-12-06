#!/bin/bash
# Download large assets that are not in git:
#   - Piper voice pl_PL-mc_speech-medium (CC0, Hugging Face rhasspy/piper-voices v1.0.0)
#   - avatar AVATAR_ID (public GitHub Release of this repo, no login needed): zse_android* from "assets-v2",
#     others from "assets-v1"; ASSETS_TAG overrides the tag of the requested avatar
#   - wav2lip256 weights, always from "assets-v1" (identical in every Release)
# Without AVATAR_ID the default from scripts/avatar-default.sh is used, and while it is not built here and cannot be
# downloaded (not published yet), the fallback avatar is fetched instead (exit 0). An AVATAR_ID that was asked for
# explicitly and cannot be obtained is an error (exit 1).
# All files are verified with SHA-256 (assets.sha256).
set -euo pipefail
ZSE_HOME="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
source "$ZSE_HOME/scripts/avatar-default.sh"
REPO=${ZSE_REPO:-konradxmalinowski/zse-avatar}
AV=${AVATAR_ID:-$ZSE_DEFAULT_AVATAR}
EXPLICIT=${AVATAR_ID:+1}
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

tag_of() {
  if [ "$1" = "$AV" ] && [ -n "${ASSETS_TAG:-}" ]; then echo "$ASSETS_TAG"; return; fi
  case "$1" in zse_android*) echo assets-v2 ;; *) echo assets-v1 ;; esac
}

# download TAG NAME: into $DL, checked against its own line in assets.sha256 (none: fail without downloading;
# --ignore-missing would pass an unlisted file silently)
download() {
  local line
  line=$(grep "  $2\$" "$SUMS" || true)
  [ -n "$line" ] || { echo "assets.sha256 nie ma sumy dla $2 (najpierw publish-assets.sh)" >&2; return 1; }
  curl -fL --retry 3 -o "$DL/$2" "https://github.com/$REPO/releases/download/$1/$2" || { rm -f "$DL/$2"; return 1; }
  (cd "$DL" && sha256sum -c - <<<"$line") || { rm -f "$DL/$2"; return 1; }
}

# An avatar folder unpacked from a Release holds .release-sha256 (its line of assets.sha256), one built by
# build-avatar.sh holds .local-build. A folder with neither (e.g. built by an older build-avatar.sh, possibly from the
# wrong portrait) or from an older Release is replaced by the published archive; the old one is moved to <id>.old-<time>.
sum_line() { grep "  $1.tar.gz\$" "$SUMS" || true; }
avatar_ready() {
  local dir="$LT_DATA/data/avatars/$1" line
  [ -d "$dir/ref_imgs" ] || return 1
  [ -f "$dir/.local-build" ] && return 0
  line=$(sum_line "$1")
  [ -n "$line" ] || return 0      # nothing published to compare with: keep what is here
  [ "$(cat "$dir/.release-sha256" 2>/dev/null)" = "$line" ] && return 0
  echo "awatar $1 na dysku rozni sie od opublikowanego, pobieram aktualny"
  return 1
}

get_avatar() {
  local dir="$LT_DATA/data/avatars/$1" old
  avatar_ready "$1" && return 0
  if ! download "$(tag_of "$1")" "$1.tar.gz"; then
    [ -d "$dir/ref_imgs" ] || return 1
    echo "UWAGA: nie udalo sie pobrac $1, zostaje wersja, ktora jest na dysku."
    return 0
  fi
  if [ -d "$dir" ]; then
    old="$dir.old-$(date +%Y%m%d-%H%M%S)"
    mv "$dir" "$old"
    echo "poprzedni $1 przeniesiony do $old"
  fi
  tar -xzf "$DL/$1.tar.gz" -C "$LT_DATA/data/avatars"
  sum_line "$1" > "$dir/.release-sha256"
}

if [ ! -s "$LT_DATA/models/wav2lip.pth" ]; then
  download "${WAV2LIP_TAG:-assets-v1}" wav2lip.pth
  cp "$DL/wav2lip.pth" "$LT_DATA/models/wav2lip.pth"
fi

if ! get_avatar "$AV"; then
  if [ -n "$EXPLICIT" ] || [ "$AV" = "$ZSE_FALLBACK_AVATAR" ]; then
    echo "BLAD: awatara $AV nie ma na tym komputerze i nie udalo sie go pobrac." >&2
    exit 1
  fi
  echo "UWAGA: domyslny awatar $AV nie jest jeszcze opublikowany ani zbudowany tutaj, pobieram $ZSE_FALLBACK_AVATAR;"
  echo "       start.sh uzyje go sam. Androida zbudujesz przez Zbuduj-awatara.cmd."
  get_avatar "$ZSE_FALLBACK_AVATAR" || { echo "BLAD: nie udalo sie pobrac takze $ZSE_FALLBACK_AVATAR." >&2; exit 1; }
fi
echo "assets ok"
