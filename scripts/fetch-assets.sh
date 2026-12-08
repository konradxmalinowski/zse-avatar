#!/bin/bash
# Download large assets that are not in git:
#   - Piper voice pl_PL-mc_speech-medium (CC0, Hugging Face rhasspy/piper-voices v1.0.0)
#   - avatar AVATAR_ID (public GitHub Release of this repo, no login needed): zse_android* from "assets-v2",
#     others from "assets-v1"; ASSETS_TAG overrides the tag of the requested avatar
#   - wav2lip256 weights, always from "assets-v1" (identical in every Release)
# Without AVATAR_ID the default from scripts/avatar-default.sh is used. Exit codes:
#   0  everything in place (also: default not published yet, the fallback avatar is used)
#   3  default is published but its download failed (network, checksum): fallback in place, a marker
#      (.git/zse-assets-pending) makes update.sh resume the download on every later start
#   1  error, e.g. an AVATAR_ID asked for explicitly that cannot be obtained
# Downloads resume from <name>.part, also across runs. All files are verified with SHA-256 (assets.sha256).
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
if [ -d "$ZSE_HOME/.git" ]; then PENDING="$ZSE_HOME/.git/zse-assets-pending"; else PENDING="$DL/.assets-pending"; fi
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

sha_ok() { [ -f "$1" ] && [ "$(sha256sum <"$1" | cut -d' ' -f1)" = "$2" ]; }

# download TAG NAME: resumable into $DL/NAME.part, checked against its own line in assets.sha256 (an unlisted file
# is never accepted), then moved to $DL/NAME. Returns 0 ok, 2 not published (no checksum line or HTTP 404),
# 1 failed (network, timeout, checksum mismatch; a partial file is kept for the next run).
download() {
  local hash part="$DL/$2.part" code rc attempt
  hash=$(grep "  $2\$" "$SUMS" | cut -d' ' -f1 || true)
  [ -n "$hash" ] || { echo "assets.sha256 nie ma sumy dla $2 (nie jest jeszcze opublikowany)" >&2; return 2; }
  sha_ok "$DL/$2" "$hash" && return 0
  if ! sha_ok "$part" "$hash"; then
    # Retries are a loop here, not curl --retry: curl truncates the output file back to its size at the start of the
    # run before each retry, which would throw away what was already downloaded. Each attempt resumes from .part.
    for attempt in 1 2 3 4 5 6; do
      rc=0
      code=$(curl -fL --connect-timeout 20 --speed-limit 10240 --speed-time 60 -C - -o "$part" -w '%{http_code}' \
                  "https://github.com/$REPO/releases/download/$1/$2") || rc=$?
      if [ "$code" = 404 ]; then
        rm -f "$part"; echo "$2 nie ma w Release $1 (nie jest jeszcze opublikowany)" >&2; return 2
      fi
      # 416 / exit 33: "-C -" on a file that is already complete; the checksum below decides
      if [ "$rc" = 0 ] || [ "$rc" = 33 ] || [ "$code" = 416 ]; then break; fi
      if [ "$attempt" = 6 ]; then
        echo "pobieranie $2 przerwane (curl $rc), czesciowy plik zostaje do wznowienia: $part" >&2; return 1
      fi
      echo "pobieranie $2 przerwane (curl $rc), ponawiam za 5 s (proba $((attempt + 1)) z 6)" >&2
      sleep "${FETCH_RETRY_DELAY:-5}"
    done
    if ! sha_ok "$part" "$hash"; then
      rm -f "$part"; echo "zla suma kontrolna $2, plik usuniety (nastepna proba pobierze go od nowa)" >&2; return 1
    fi
  fi
  mv -f "$part" "$DL/$2"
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

# Returns like download(); KEPT_OLD=1 when a failed download left an older copy of the avatar in use.
KEPT_OLD=
get_avatar() {
  local dir="$LT_DATA/data/avatars/$1" old rc=0
  avatar_ready "$1" && return 0
  download "$(tag_of "$1")" "$1.tar.gz" || rc=$?
  if [ "$rc" != 0 ]; then
    [ -d "$dir/ref_imgs" ] || return "$rc"
    echo "UWAGA: nie udalo sie pobrac $1, zostaje wersja, ktora jest na dysku."
    [ "$rc" = 2 ] || KEPT_OLD=1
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
  download "${WAV2LIP_TAG:-assets-v1}" wav2lip.pth || { echo "BLAD: nie udalo sie pobrac wav2lip.pth." >&2; exit 1; }
  cp "$DL/wav2lip.pth" "$LT_DATA/models/wav2lip.pth"
fi

rc=0
get_avatar "$AV" || rc=$?
if [ "$rc" = 0 ] && [ -z "$KEPT_OLD" ]; then
  rm -f "$PENDING"
  echo "assets ok"
  exit 0
fi
if [ "$rc" = 0 ]; then
  echo "$AV" >"$PENDING"
  echo "UWAGA: nowa wersja $AV nie pobrala sie, pokaz startuje z poprzednia; pobieranie zostanie wznowione przy nastepnym uruchomieniu."
  exit 3
fi
if [ -n "$EXPLICIT" ] || [ "$AV" = "$ZSE_FALLBACK_AVATAR" ]; then
  echo "BLAD: awatara $AV nie ma na tym komputerze i nie udalo sie go pobrac." >&2
  exit 1
fi
get_avatar "$ZSE_FALLBACK_AVATAR" || { echo "BLAD: nie udalo sie pobrac takze $ZSE_FALLBACK_AVATAR." >&2; exit 1; }
if [ "$rc" = 2 ]; then
  rm -f "$PENDING"
  echo "UWAGA: domyslny awatar $AV nie jest jeszcze opublikowany ani zbudowany tutaj, uzywam $ZSE_FALLBACK_AVATAR;"
  echo "       start.sh uzyje go sam. Androida zbudujesz przez Zbuduj-awatara.cmd."
  exit 0
fi
echo "$AV" >"$PENDING"
echo "UWAGA: pobieranie $AV przerwane (siec albo suma kontrolna); pokaz startuje ze starsza twarza ($ZSE_FALLBACK_AVATAR),"
echo "       pobieranie zostanie wznowione przy nastepnym uruchomieniu."
exit 3
