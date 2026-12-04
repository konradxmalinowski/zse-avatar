#!/bin/bash
# Maintainer (GPU laptop, WSL Ubuntu, no sudo): build the android avatar in two commands after a one-time setup.
#   bash scripts/build-avatar.sh setup                    once: LivePortrait, its venv (torch cu128) and weights
#   bash scripts/build-avatar.sh portraits [N] [SEED]     generate N candidate portraits (android style), pick the best by eye
#   bash scripts/build-avatar.sh build avatar_src/portrait_1003.png
# Env: AVATAR_ID (zse_android1), LP_DRIVING (default: calm LivePortrait example, see LP_DEFAULT_DRIVING), LP_SECONDS (9),
#      LIP_RATIO (0.32), INPAINT_MOUTH (0), MOUTH_VARIANT (0), POSTER_FRAME (0), FORCE (0), LP_ARGS (extra inference.py flags),
#      LP_PY, LT_DIR, OUT_DIR, GEN_STYLE (android), ORT_SPEC (pip spec of onnxruntime-gpu)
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
LP_SECONDS=${LP_SECONDS:-9}
LP_DRIVING=${LP_DRIVING:-$LP/assets/examples/driving/$LP_DEFAULT_DRIVING}
LIP_RATIO=${LIP_RATIO:-0.32}
AVDIR="$LT/data/avatars/$AV"
WORK="$OUT/build_$AV"

step() { printf '\n==> %s\n' "$*"; }
die() { printf 'BŁĄD: %s\n' "$*" >&2; exit 1; }

usage() {
  sed -n '2,9p' "$0" | sed 's/^# \{0,1\}//'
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
  nvidia-smi >/dev/null 2>&1 || die "nvidia-smi nie działa. Zainstaluj sterownik NVIDIA w Windows i sprawdź go w WSL."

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
  lp_run "$LP_PY" - "$LP" <<'PY' || exit 1
import os, sys
lp = sys.argv[1]

def fail(msg):
    print("BŁĄD: " + msg, file=sys.stderr)
    sys.exit(1)

weights = ["insightface/models/buffalo_l/2d106det.onnx", "insightface/models/buffalo_l/det_10g.onnx",
           "liveportrait/base_models/appearance_feature_extractor.pth", "liveportrait/base_models/motion_extractor.pth",
           "liveportrait/base_models/spade_generator.pth", "liveportrait/base_models/warping_module.pth",
           "liveportrait/landmark.onnx", "liveportrait/retargeting_models/stitching_retargeting_module.pth"]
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

cmd_portraits() {
  stop_server
  step "Generowanie portretów (styl ${GEN_STYLE:-android})"
  python "$ZSE_HOME/tools/gen_portrait.py" --style "${GEN_STYLE:-android}" -n "${1:-6}" --seed "${2:-1000}" --out "$OUT"
  echo
  echo "Obejrzyj pliki w $OUT i wybierz portret z wyraźnymi oczami, ustami i bez niczego na twarzy."
  echo "Potem: bash scripts/build-avatar.sh build $OUT/portrait_<seed>.png"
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
  [ -f "$portrait" ] || die "podaj istniejący portret, np. build $OUT/portrait_1003.png"
  portrait=$(cd "$(dirname "$portrait")" && pwd)/$(basename "$portrait")
  [ -f "$LP_DRIVING" ] || die "brak filmu kierującego $LP_DRIVING. Uruchom: bash scripts/build-avatar.sh setup"
  [ -f "$LP/inference.py" ] || die "LivePortrait nie jest zainstalowany. Uruchom: bash scripts/build-avatar.sh setup"
  [ -f "$LT/avatars/wav2lip/genavatar.py" ] || die "brak LiveTalking w $LT (uruchom scripts/setup.sh albo ustaw LT_DIR)."
  command -v ffmpeg >/dev/null || die "brak ffmpeg."
  command -v ffprobe >/dev/null || die "brak ffprobe (pakiet ffmpeg)."
  if [ -d "$AVDIR" ] && [ "${FORCE:-0}" != 1 ]; then
    die "awatar $AV już istnieje w $AVDIR. Użyj FORCE=1, żeby go zastąpić, albo ustaw inne AVATAR_ID."
  fi
  stop_server
  mkdir -p "$WORK"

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
  setup) cmd_setup ;;
  portraits) shift; cmd_portraits "$@" ;;
  build) shift; cmd_build "$@" ;;
  *) usage ;;
esac
