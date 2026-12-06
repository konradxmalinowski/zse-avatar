#!/bin/bash
# Maintainer (GPU laptop, WSL Ubuntu, no sudo): build the android avatar in two commands after a one-time setup.
#   bash scripts/build-avatar.sh setup                    once: LivePortrait, its venv (torch cu128) and weights
#   bash scripts/build-avatar.sh portraits [N] [SEED]     generate N candidate portraits (android style), pick the best by eye
#   bash scripts/build-avatar.sh build avatar_src/portraits_zse_android1/portrait_1003.png   (or "auto": the first portrait that passes a face check)
#   bash scripts/build-avatar.sh status                   ZSE_LP_READY, ZSE_PORTRAITS, ZSE_AVATAR_BUILT lines for scripts
# Exit codes: 0 ok, 3 face detection failed for the portrait (try another), 4 setup missing or broken, other: error.
# Env: AVATAR_ID (zse_android1), LP_DRIVING (default: calm LivePortrait example, see LP_DEFAULT_DRIVING), LP_SECONDS (9),
#      LIP_RATIO (0.32), INPAINT_MOUTH (0), MOUTH_VARIANT (0), POSTER_FRAME (0), FORCE (0), LP_ARGS (extra inference.py flags),
#      LP_PY, LT_DIR, OUT_DIR, PORTRAITS_DIR (OUT_DIR/portraits_AVATAR_ID), GEN_STYLE (android), ORT_SPEC (pip spec of onnxruntime-gpu), SKIP_PRECHECK (0)
set -euo pipefail
ZSE_HOME="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
set +u
# shellcheck disable=SC1091
source "$ZSE_HOME/env.sh"
set -u
AV=${AVATAR_ID:-zse_android1}
LT=${LT_DIR:-$ZSE_HOME/LiveTalking}
LP="$ZSE_HOME/LivePortrait"     # tools/make_open_mouth_refs.py expects this path
# Pinned LivePortrait (KwaiVGI moved to KlingAIResearch, the old URL redirects); inference flags below were read at this commit.
LP_REPO=https://github.com/KlingAIResearch/LivePortrait.git
LP_COMMIT=9b294b3d0536135442ea73cb01e6cb3ca7029dd3
LP_HF_REPO=KlingTeam/LivePortrait
# Calm head motion, mostly closed mouth, 8.3 s; played back and forth when shorter than LP_SECONDS.
LP_DEFAULT_DRIVING=d19.mp4
# onnxruntime-gpu for CUDA 12 builds; LivePortrait pins 1.18.0 (CUDA 11.8), which does not run on Blackwell.
ORT_SPEC=${ORT_SPEC:-onnxruntime-gpu==1.22.0}
LP_PY=${LP_PY:-$LP/.venv/bin/python}
OUT=${OUT_DIR:-$ZSE_HOME/avatar_src}
# Candidates of this avatar only: avatar_src/ also holds older portraits (e.g. the human zse_kuba3 ones), which "build auto"
# and the Windows script would otherwise pick up as android candidates.
PORTRAITS=${PORTRAITS_DIR:-$OUT/portraits_$AV}
LP_SECONDS=${LP_SECONDS:-9}
LP_DRIVING=${LP_DRIVING:-$LP/assets/examples/driving/$LP_DEFAULT_DRIVING}
LIP_RATIO=${LIP_RATIO:-0.32}
AVDIR="$LT/data/avatars/$AV"
WORK="$OUT/build_$AV"

step() { printf '\n==> %s\n' "$*"; }
fail() { local code=$1; shift; printf 'BŁĄD: %s\n' "$*" >&2; exit "$code"; }
die() { fail 1 "$@"; }
EX_FACE=3
EX_SETUP=4
LP_WEIGHTS=(insightface/models/buffalo_l/2d106det.onnx insightface/models/buffalo_l/det_10g.onnx
  liveportrait/base_models/appearance_feature_extractor.pth liveportrait/base_models/motion_extractor.pth
  liveportrait/base_models/spade_generator.pth liveportrait/base_models/warping_module.pth
  liveportrait/landmark.onnx liveportrait/retargeting_models/stitching_retargeting_module.pth)

usage() {
  sed -n '2,10p' "$0" | sed 's/^# \{0,1\}//'
  exit 2
}

stop_server() {
  if pgrep -u "$(id -u)" -f "app.py --transport webrtc" >/dev/null; then
    echo "Serwer awatara zajmuje GPU, zatrzymuję go (start.sh --stop). Po budowie uruchom go ponownie."
    bash "$ZSE_HOME/start.sh" --stop
  fi
}

lp_run() {   # run with the CUDA libraries of the LivePortrait venv visible (onnxruntime-gpu needs them)
  local libs
  libs=$("$LP_PY" -c 'import glob, os, sysconfig; print(":".join(sorted(glob.glob(os.path.join(sysconfig.get_paths()["purelib"], "nvidia", "*", "lib")))))')
  LD_LIBRARY_PATH="$libs:${LD_LIBRARY_PATH:-}" "$@"
}

cmd_setup() {
  local venv="$LP/.venv"
  command -v git >/dev/null || die "brak gita (sudo apt-get install git)."
  command -v ffmpeg >/dev/null || die "brak ffmpeg (sudo apt-get install ffmpeg)."
  python3 -c 'import venv, ensurepip' 2>/dev/null || die "brak python3-venv (sudo apt-get install python3-venv python3-dev build-essential)."
  nvidia-smi >/dev/null 2>&1 || fail $EX_SETUP "nvidia-smi nie działa. Zainstaluj sterownik NVIDIA w Windows i sprawdź go w WSL."

  step "LivePortrait: kod w $LP (commit ${LP_COMMIT:0:7})"
  if [ -e "$LP" ] && [ ! -d "$LP/.git" ] && [ -n "$(ls -A "$LP" 2>/dev/null)" ]; then
    die "$LP istnieje i nie jest repozytorium git. Usuń go albo przenieś."
  fi
  mkdir -p "$LP"
  [ -d "$LP/.git" ] || git -C "$LP" init -q
  if [ "$(git -C "$LP" rev-parse HEAD 2>/dev/null || true)" != "$LP_COMMIT" ]; then
    git -C "$LP" fetch -q --depth 1 "$LP_REPO" "$LP_COMMIT" || die "nie udało się pobrać LivePortrait z $LP_REPO."
    git -C "$LP" checkout -q --detach FETCH_HEAD
  fi

  step "Środowisko Python w $venv"
  [ -x "$venv/bin/python" ] || python3 -m venv "$venv"
  local pip=("$LP_PY" -m pip install -q)
  "${pip[@]}" -U pip
  # Same build as scripts/setup.sh: Blackwell (RTX 5060, RTX PRO 500) needs CUDA 12.8 wheels.
  if ! "$LP_PY" -c 'import torch; assert torch.__version__.startswith("2.9.1") and torch.version.cuda.startswith("12.8")' 2>/dev/null; then
    "${pip[@]}" torch==2.9.1 torchaudio==2.9.1 torchvision==0.24.1 --index-url https://download.pytorch.org/whl/cu128
  fi
  printf 'torch==2.9.1\ntorchaudio==2.9.1\ntorchvision==0.24.1\n' > "$venv/zse-constraints.txt"
  # requirements_base.txt without torch/onnxruntime; gradio stays, make_open_mouth_refs.py imports GradioPipeline.
  grep -v -i -E '^(torch|torchvision|torchaudio|onnxruntime)' "$LP/requirements_base.txt" > "$venv/zse-requirements.txt" || true
  "${pip[@]}" -c "$venv/zse-constraints.txt" -r "$venv/zse-requirements.txt"
  "$LP_PY" -m pip uninstall -q -y onnxruntime 2>/dev/null || true
  "${pip[@]}" -c "$venv/zse-constraints.txt" "$ORT_SPEC" "huggingface_hub>=0.25,<1.0"

  step "Wagi LivePortrait (ok. 630 MB, tylko model dla ludzi)"
  "$LP_PY" - "$LP_HF_REPO" "$LP/pretrained_weights" <<'PY'
import sys
from huggingface_hub import snapshot_download
snapshot_download(sys.argv[1], local_dir=sys.argv[2], allow_patterns=["insightface/*", "liveportrait/*"])
PY

  step "Kontrola instalacji"
  lp_run "$LP_PY" - "$LP" "${LP_WEIGHTS[@]}" <<'PY' || exit $EX_SETUP
import os, sys
lp = sys.argv[1]

def fail(msg):
    print("BŁĄD: " + msg, file=sys.stderr)
    sys.exit(1)

weights = sys.argv[2:]
missing = [w for w in weights if not os.path.isfile(os.path.join(lp, "pretrained_weights", w))
           or os.path.getsize(os.path.join(lp, "pretrained_weights", w)) == 0]
if missing:
    fail("brakuje wag LivePortrait w %s/pretrained_weights. Uruchom setup ponownie (sprawdź internet i miejsce na dysku)." % lp)
try:
    import torch
    if not torch.cuda.is_available():
        fail("PyTorch nie widzi karty graficznej. Sprawdź nvidia-smi i sterownik NVIDIA w Windows.")
    (torch.zeros(1, device="cuda") + 1).item()
except ImportError as e:
    fail("nie działa import torch: %s" % e)
except Exception as e:
    fail("PyTorch nie uruchomił obliczeń na GPU (%s). Wymagana jest wersja cu128." % e)
try:
    import onnxruntime as ort
    s = ort.InferenceSession(os.path.join(lp, "pretrained_weights/liveportrait/landmark.onnx"), providers=["CUDAExecutionProvider"])
    if s.get_providers()[0] != "CUDAExecutionProvider":
        raise RuntimeError("używany jest %s" % s.get_providers()[0])
except Exception as e:
    fail("onnxruntime nie działa na GPU (%s). Spróbuj innej wersji, np. ORT_SPEC='onnxruntime-gpu==1.23.2' bash scripts/build-avatar.sh setup." % e)
os.chdir(lp)
sys.path.insert(0, lp)
try:
    import src.gradio_pipeline  # noqa: F401
    import src.live_portrait_pipeline  # noqa: F401
except Exception as e:
    fail("nie działa import kodu LivePortrait (%s)." % e)
print("ok: torch %s (CUDA %s), onnxruntime na GPU, wagi i kod LivePortrait" % (torch.__version__, torch.version.cuda))
PY
  echo
  echo "Gotowe. Teraz: bash scripts/build-avatar.sh portraits"
}

portrait_files() {   # candidates from portraits, without the inpainted mouth variants
  { find "$PORTRAITS" -maxdepth 1 -name 'portrait_*.png' ! -name '*_mouth_*' 2>/dev/null || true; } | sort
}

lp_problem() {   # Polish reason when setup is missing or broken, nothing when ready
  local w
  [ -f "$LT/avatars/wav2lip/genavatar.py" ] || { echo "brak LiveTalking w $LT (uruchom scripts/setup.sh)"; return; }
  [ -f "$LP/inference.py" ] || { echo "LivePortrait nie jest zainstalowany"; return; }
  [ -x "$LP_PY" ] || { echo "brak środowiska Python LivePortrait"; return; }
  [ -f "$LP_DRIVING" ] || { echo "brak filmu kierującego $LP_DRIVING"; return; }
  for w in "${LP_WEIGHTS[@]}"; do
    [ -s "$LP/pretrained_weights/$w" ] || { echo "brak wag LivePortrait ($w)"; return; }
  done
  lp_run "$LP_PY" -c 'import sys, torch; sys.exit(0 if torch.cuda.is_available() else 1)' 2>/dev/null \
    || echo "PyTorch w środowisku LivePortrait nie widzi GPU"
}

cmd_status() {
  local count built=""
  count=$(portrait_files | wc -l | tr -d ' ')
  if [ -s "$AVDIR/coords.pkl" ] && [ -f "$AVDIR/poster.jpg" ] && [ -n "$(ls -A "$AVDIR/ref_imgs" 2>/dev/null)" ]; then
    built=$AV
  fi
  if [ -z "$(lp_problem)" ]; then echo "ZSE_LP_READY=1"; else echo "ZSE_LP_READY=0"; fi
  echo "ZSE_PORTRAITS=$count"
  echo "ZSE_AVATAR_BUILT=$built"
}

cmd_portraits() {
  stop_server
  step "Generowanie portretów (styl ${GEN_STYLE:-android})"
  python "$ZSE_HOME/tools/gen_portrait.py" --style "${GEN_STYLE:-android}" -n "${1:-6}" --seed "${2:-1000}" --out "$PORTRAITS"
  echo
  echo "Obejrzyj pliki w $PORTRAITS i wybierz portret z wyraźnymi oczami, ustami i bez niczego na twarzy."
  echo "Potem: bash scripts/build-avatar.sh build $PORTRAITS/portrait_<seed>.png (albo build auto)"
  if command -v wslpath >/dev/null; then echo "ZSE_PORTRAITS_DIR=$(wslpath -w "$PORTRAITS")"; fi
}

rank_portraits() {   # best first on stdout; skipped portraits and the reasons on stderr
  local out rc=0
  if [ "${SKIP_PRECHECK:-0}" = 1 ]; then printf '%s\n' "$@"; return; fi
  out=$(cd "$LT" && PYTHONPATH="$LT" python "$ZSE_HOME/tools/portrait_precheck.py" rank "$@") || rc=$?
  if [ "$rc" = 5 ]; then
    echo "Kontrola portretów pominięta (brak detektora S3FD), zostaje kontrola po genavatar." >&2
    printf '%s\n' "$@"
    return
  fi
  [ "$rc" = 0 ] || die "kontrola portretów nie powiodła się (kod $rc)."
  printf '%s\n' "$out" | sed -n 's/^SKIP \(.*\) | \(.*\)$/Pominięto \1: \2/p' >&2
  printf '%s\n' "$out" | sed -n 's/^OK [^ ]* //p'
}

lp_video() {   # portrait -> $WORK/head.mp4
  local portrait=$1 drv="$WORK/driving.mp4"
  step "LivePortrait: ruch głowy, ${LP_SECONDS} s"
  local len
  len=$(ffprobe -v error -show_entries format=duration -of csv=p=0 "$LP_DRIVING")
  if awk -v l="$len" -v n="$LP_SECONDS" 'BEGIN { exit !(l < n) }'; then
    # shorter than needed: play forward, then backward, so the loop has no jump
    ffmpeg -y -loglevel error -i "$LP_DRIVING" -filter_complex "[0:v]split[a][b];[b]reverse[r];[a][r]concat=n=2:v=1[v]" \
      -map "[v]" -t "$LP_SECONDS" -r 25 -an -c:v libx264 -pix_fmt yuv420p "$drv"
  else
    ffmpeg -y -loglevel error -i "$LP_DRIVING" -t "$LP_SECONDS" -r 25 -an -c:v libx264 -pix_fmt yuv420p "$drv"
  fi
  rm -rf "$WORK/lp" "$WORK/head.mp4"
  # inference.py defaults: pasteback and relative motion on, so the output keeps the portrait size and pose
  # shellcheck disable=SC2086
  (cd "$LP" && lp_run "$LP_PY" inference.py -s "$portrait" -d "$drv" -o "$WORK/lp" ${LP_ARGS:-})
  local vid
  vid=$(find "$WORK/lp" -name '*.mp4' ! -name '*_concat.mp4' | head -n 1)
  [ -n "$vid" ] || die "LivePortrait nie utworzył filmu w $WORK/lp (sprawdź polecenie inference.py i LP_ARGS)."
  cp "$vid" "$WORK/head.mp4"
}

face_failed() {   # drop the half-built avatar so that another portrait can be tried
  rm -rf "$AVDIR"
  fail $EX_FACE "$1 Wybierz inny portret, najlepiej z wyraźnymi oczami i ustami, bez wizjery, maski i świecących elementów na twarzy."
}

gen_avatar() {   # $WORK/head.mp4 -> $AVDIR
  step "wav2lip: genavatar (img_size 256, face_det_batch_size 2)"
  rm -rf "$AVDIR"
  # run as a module from the LiveTalking root: genavatar imports avatars.wav2lip
  if ! (cd "$LT" && PYTHONPATH="$LT" python -m avatars.wav2lip.genavatar --video_path "$WORK/head.mp4" --img_size 256 \
        --face_det_batch_size 2 --avatar_id "$AV" --save_path "$LT/data/avatars"); then
    face_failed "genavatar zakończył się błędem, najczęściej detektor twarzy (S3FD) zawiódł."
  fi
  [ -d "$AVDIR" ] || die "genavatar nie zostawił katalogu awatara w $AVDIR."
  step "Kontrola wykrycia twarzy w każdej klatce"
  python "$ZSE_HOME/tools/avatar_check.py" check "$AVDIR" || face_failed "Twarz androida nie jest wykrywana stabilnie."
}

build_core() {   # one portrait -> finished avatar in $AVDIR
  local portrait=$1
  lp_video "$portrait"
  gen_avatar

  if [ "${INPAINT_MOUTH:-0}" = 1 ]; then
    step "Neutralne usta (inpaint) i druga runda"
    python "$ZSE_HOME/tools/inpaint_mouth.py" --src "$portrait" --coords-avatar "$AV" --style android --out "$WORK/mouth"
    local variant
    variant="$WORK/mouth/$(basename "${portrait%.png}")_mouth_${MOUTH_VARIANT:-0}.png"
    [ -f "$variant" ] || die "brak $variant (sprawdź MOUTH_VARIANT)."
    lp_video "$variant"
    gen_avatar
  fi

  step "Referencje z rozchylonymi ustami (lip_ratio $LIP_RATIO)"
  lp_run "$LP_PY" "$ZSE_HOME/tools/make_open_mouth_refs.py" "$AV" "$LIP_RATIO"
  local rc=0
  python "$ZSE_HOME/tools/avatar_check.py" refs "$AVDIR" || rc=$?
  [ "$rc" = 1 ] && die "referencje ust są niekompletne."
  [ "$rc" = 2 ] && echo "Sprawdź ręcznie $AVDIR/ref_imgs przed publikacją."

  step "Plakat ekranu startowego"
  python "$ZSE_HOME/tools/avatar_check.py" poster "$AVDIR" "$OUT/poster_$AV.jpg" --frame "${POSTER_FRAME:-0}"
  cp "$OUT/poster_$AV.jpg" "$AVDIR/poster.jpg"
  # fetch-assets.sh keeps a local build and does not replace it with the published one
  rm -f "$AVDIR/.release-sha256" && date '+%F %T' > "$AVDIR/.local-build"

  step "Pakowanie"
  mkdir -p "$ZSE_HOME/downloads"
  tar -czf "$ZSE_HOME/downloads/$AV.tar.gz" -C "$LT/data/avatars" "$AV"
  ls -lh "$ZSE_HOME/downloads/$AV.tar.gz"
}

cmd_build() {
  local arg=${1:-} problem p rc
  if [ "$arg" != auto ]; then
    [ -f "$arg" ] || die "podaj istniejący portret albo auto, np. build $PORTRAITS/portrait_1003.png"
    arg=$(cd "$(dirname "$arg")" && pwd)/$(basename "$arg")
  fi
  problem=$(lp_problem)
  [ -z "$problem" ] || fail $EX_SETUP "$problem. Uruchom: bash scripts/build-avatar.sh setup"
  command -v ffmpeg >/dev/null || die "brak ffmpeg."
  command -v ffprobe >/dev/null || die "brak ffprobe (pakiet ffmpeg)."
  if [ -d "$AVDIR" ] && [ "${FORCE:-0}" != 1 ]; then
    die "awatar $AV już istnieje w $AVDIR. Użyj FORCE=1, żeby go zastąpić, albo ustaw inne AVATAR_ID."
  fi
  stop_server
  mkdir -p "$WORK"

  local candidates=() ranked=()
  if [ "$arg" = auto ]; then
    while IFS= read -r p; do [ -z "$p" ] || candidates+=("$p"); done < <(portrait_files)
    [ ${#candidates[@]} -gt 0 ] || die "brak portretów w $PORTRAITS. Najpierw: bash scripts/build-avatar.sh portraits"
  else
    candidates=("$arg")
  fi
  step "Kontrola twarzy na portretach (${#candidates[@]})"
  while IFS= read -r p; do [ -z "$p" ] || ranked+=("$p"); done < <(rank_portraits "${candidates[@]}")
  [ ${#ranked[@]} -gt 0 ] || fail $EX_FACE "żaden portret nie ma jednej wyraźnej twarzy widocznej z przodu."

  for p in "${ranked[@]}"; do
    echo "Wybrano portret: $p"
    echo "ZSE_PORTRAIT_CHOSEN=$p"
    set +e
    (set -e; build_core "$p")
    rc=$?
    set -e
    [ "$rc" = 0 ] && break
    [ "$rc" = "$EX_FACE" ] || exit "$rc"
    echo "Detektor twarzy nie radzi sobie z tym portretem."
  done
  [ "$rc" = 0 ] || fail $EX_FACE "żaden z portretów nie przeszedł kontroli twarzy w klatkach."

  cat <<MSG

Gotowe. Awatar $AV jest zbudowany, a jego plakat serwer pokazuje sam (nic nie trzeba kopiować do app/web).
ZSE_AVATAR_BUILT=$AV
Dalej:
  1. Sprawdź lokalnie: AVATAR_ID=$AV bash start.sh
  2. Opublikuj (opcjonalnie, dla innych komputerów): AVATAR_ID=$AV ASSETS_TAG=assets-v2 bash scripts/publish-assets.sh
  3. Przełącz domyślny awatar (README, sekcja "Nowy awatar: android Konrad").
MSG
}

case "${1:-}" in
  setup) cmd_setup ;;
  status) cmd_status ;;
  portraits) shift; cmd_portraits "$@" ;;
  build) shift; cmd_build "$@" ;;
  *) usage ;;
esac
