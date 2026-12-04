#!/bin/bash
# Maintainer (GPU laptop): build a new avatar from a generated portrait.
#   bash scripts/build-avatar.sh portraits [N] [SEED]     generate N candidate portraits (android style), pick the best by eye
#   bash scripts/build-avatar.sh build avatar_src/portrait_1003.png
# Env: AVATAR_ID (zse_android1), LP_DRIVING (LivePortrait driving video, required), LP_SECONDS (9), LIP_RATIO (0.32),
#      INPAINT_MOUTH (0), MOUTH_VARIANT (0), POSTER_FRAME (0), FORCE (0), LP_ARGS (extra LivePortrait flags),
#      LP_DIR, LP_PY, LT_DIR, OUT_DIR, GEN_STYLE (android)
set -euo pipefail
ZSE_HOME="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
set +u; source "$ZSE_HOME/env.sh"; set -u
AV=${AVATAR_ID:-zse_android1}
LT=${LT_DIR:-$ZSE_HOME/LiveTalking}
LP=${LP_DIR:-$ZSE_HOME/LivePortrait}
LP_PY=${LP_PY:-$LP/.venv/bin/python}
OUT=${OUT_DIR:-$ZSE_HOME/avatar_src}
LP_SECONDS=${LP_SECONDS:-9}
LIP_RATIO=${LIP_RATIO:-0.32}
AVDIR="$LT/data/avatars/$AV"
WORK="$OUT/build_$AV"

step() { printf '\n==> %s\n' "$*"; }
die() { printf 'BŁĄD: %s\n' "$*" >&2; exit 1; }

usage() {
  sed -n '2,7p' "$0" | sed 's/^# \{0,1\}//'
  exit 2
}

cmd_portraits() {
  step "Generowanie portretów (styl ${GEN_STYLE:-android})"
  python "$ZSE_HOME/tools/gen_portrait.py" --style "${GEN_STYLE:-android}" -n "${1:-6}" --seed "${2:-1000}" --out "$OUT"
  echo
  echo "Obejrzyj pliki w $OUT i wybierz portret z wyraźnymi oczami, ustami i bez niczego na twarzy."
  echo "Potem: bash scripts/build-avatar.sh build $OUT/portrait_<seed>.png"
}

lp_video() {   # portrait -> $WORK/head.mp4
  local portrait=$1 drv="$WORK/driving.mp4"
  step "LivePortrait: ruch głowy, ${LP_SECONDS} s"
  ffmpeg -y -loglevel error -i "$LP_DRIVING" -t "$LP_SECONDS" -an -c:v libx264 -pix_fmt yuv420p "$drv"
  rm -rf "$WORK/lp" "$WORK/head.mp4"
  # shellcheck disable=SC2086
  (cd "$LP" && "$LP_PY" inference.py -s "$portrait" -d "$drv" -o "$WORK/lp" ${LP_ARGS:-})
  local vid
  vid=$(find "$WORK/lp" -name '*.mp4' ! -name '*_concat.mp4' | head -n 1)
  [ -n "$vid" ] || die "LivePortrait nie utworzył filmu w $WORK/lp (sprawdź polecenie inference.py i LP_ARGS)."
  cp "$vid" "$WORK/head.mp4"
}

gen_avatar() {   # $WORK/head.mp4 -> $AVDIR
  step "wav2lip: genavatar (img_size 256, face_det_batch_size 2)"
  rm -rf "$AVDIR"
  if ! (cd "$LT/avatars/wav2lip" && python genavatar.py --video_path "$WORK/head.mp4" --img_size 256 \
        --face_det_batch_size 2 --avatar_id "$AV"); then
    die "genavatar zakończył się błędem. Najczęściej detektor twarzy (S3FD) nie znalazł twarzy w którejś klatce. Wybierz inny portret, najlepiej z wyraźnymi oczami i ustami, bez wizjery, maski i świecących elementów na twarzy."
  fi
  if [ ! -d "$AVDIR" ]; then
    local c
    for c in "$LT/avatars/wav2lip/results/avatars/$AV" "$LT/avatars/wav2lip/data/avatars/$AV"; do
      if [ -d "$c" ]; then mkdir -p "$LT/data/avatars" && mv "$c" "$AVDIR"; break; fi
    done
  fi
  [ -d "$AVDIR" ] || die "genavatar nie zostawił katalogu awatara w $AVDIR (ustaw LT_DIR albo przenieś wynik ręcznie)."
  step "Kontrola wykrycia twarzy w każdej klatce"
  python "$ZSE_HOME/tools/avatar_check.py" check "$AVDIR" || die "Twarz androida nie jest wykrywana stabilnie. Zmień portret i zacznij od nowa."
}

cmd_build() {
  local portrait=${1:-}
  [ -n "$portrait" ] && [ -f "$portrait" ] || die "podaj istniejący portret, np. build $OUT/portrait_1003.png"
  portrait=$(cd "$(dirname "$portrait")" && pwd)/$(basename "$portrait")
  [ -n "${LP_DRIVING:-}" ] && [ -f "$LP_DRIVING" ] || die "ustaw LP_DRIVING na film kierujący ruchem głowy (LivePortrait driving video)."
  [ -f "$LP/inference.py" ] || die "brak LivePortrait w $LP (ustaw LP_DIR)."
  [ -f "$LT/avatars/wav2lip/genavatar.py" ] || die "brak LiveTalking w $LT (uruchom scripts/setup.sh albo ustaw LT_DIR)."
  command -v ffmpeg >/dev/null || die "brak ffmpeg."
  if pgrep -f "app.py --transport webrtc" >/dev/null; then
    die "serwer awatara działa i zajmuje GPU. Zatrzymaj go przed budową."
  fi
  if [ -d "$AVDIR" ] && [ "${FORCE:-0}" != 1 ]; then
    die "awatar $AV już istnieje w $AVDIR. Użyj FORCE=1, żeby go zastąpić, albo ustaw inne AVATAR_ID."
  fi
  mkdir -p "$WORK"

  lp_video "$portrait"
  gen_avatar

  if [ "${INPAINT_MOUTH:-0}" = 1 ]; then
    step "Neutralne usta (inpaint) i druga runda"
    python "$ZSE_HOME/tools/inpaint_mouth.py" --src "$portrait" --coords-avatar "$AV" --style android --out "$WORK/mouth"
    local variant="$WORK/mouth/$(basename "${portrait%.png}")_mouth_${MOUTH_VARIANT:-0}.png"
    [ -f "$variant" ] || die "brak $variant (sprawdź MOUTH_VARIANT)."
    lp_video "$variant"
    gen_avatar
  fi

  step "Referencje z rozchylonymi ustami (lip_ratio $LIP_RATIO)"
  "$LP_PY" "$ZSE_HOME/tools/make_open_mouth_refs.py" "$AV" "$LIP_RATIO"
  local rc=0
  python "$ZSE_HOME/tools/avatar_check.py" refs "$AVDIR" || rc=$?
  [ "$rc" = 1 ] && die "referencje ust są niekompletne."
  [ "$rc" = 2 ] && echo "Sprawdź ręcznie $AVDIR/ref_imgs przed publikacją."

  step "Plakat ekranu startowego"
  python "$ZSE_HOME/tools/avatar_check.py" poster "$AVDIR" "$OUT/poster_$AV.jpg" --frame "${POSTER_FRAME:-0}"

  step "Pakowanie"
  mkdir -p "$ZSE_HOME/downloads"
  tar -czf "$ZSE_HOME/downloads/$AV.tar.gz" -C "$LT/data/avatars" "$AV"
  ls -lh "$ZSE_HOME/downloads/$AV.tar.gz"

  cat <<MSG

Gotowe. Dalej:
  1. Obejrzyj plakat $OUT/poster_$AV.jpg i podmień obecny:
       cp $OUT/poster_$AV.jpg $ZSE_HOME/app/web/zse/poster.jpg
  2. Sprawdź awatara lokalnie: AVATAR_ID=$AV bash start.sh
  3. Opublikuj: AVATAR_ID=$AV ASSETS_TAG=assets-v2 bash scripts/publish-assets.sh
  4. Przełącz domyślny awatar (README, sekcja "Nowy awatar: android Konrad").
MSG
}

case "${1:-}" in
  portraits) shift; cmd_portraits "$@" ;;
  build) shift; cmd_build "$@" ;;
  *) usage ;;
esac
