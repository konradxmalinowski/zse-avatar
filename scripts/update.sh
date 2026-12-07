#!/bin/bash
# Kiosk self-update, run by the Windows launchers before every start (also fine by hand in WSL).
# Moves the checkout to its tracked branch on GitHub and installs only what the new commits need.
# An avatar download that fetch-assets.sh could not finish (exit 3) is resumed on every start; when it completes,
# the result is UPDATED so that the launcher restarts into that avatar.
#   bash scripts/update.sh                   fetch, back up local changes, move, install what changed
#   bash scripts/update.sh --sync-only       installer: fetch and move only (setup.sh installs the rest)
#   bash scripts/update.sh --mark-installed  installer: installed dependencies now match HEAD
# Result: last stdout line ZSE_UPDATE=<status> and the exit code:
#   0 NOCHANGE, 10 UPDATED (restart the server), 11 OFFLINE, 12 FAILED, 13 SKIPPED (ZSE_NO_UPDATE=1)
set -euo pipefail
ZSE_HOME="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ZSE_HOME"
LOG="$ZSE_HOME/update.log"
GITD=$(git rev-parse --absolute-git-dir)
# State lives in .git/, so it is never committed and never swept into a stash.
APPLIED_FILE="$GITD/zse-applied"            # commit whose dependencies are installed
EXTRA_FILE="$GITD/zse-update-extra"         # paths of stashed local edits, treated as changed
INSTALLER_FILE="$GITD/zse-needs-installer"  # changes that need sudo, i.e. the installer
PENDING_FILE="$GITD/zse-assets-pending"     # written by fetch-assets.sh (exit 3): avatar download to resume
ASSETS_RAN=
MODE=${1:-update}
DONE=
declare -A CODE=([NOCHANGE]=0 [UPDATED]=10 [OFFLINE]=11 [FAILED]=12 [SKIPPED]=13)

say() {
  printf '[aktualizacja] %s\n' "$*"
  printf '%s %s\n' "$(date '+%F %T')" "$*" >>"$LOG" 2>/dev/null || true
}

run() {
  "$@" 2>&1 | tee -a "$LOG"
  return "${PIPESTATUS[0]}"
}

finish() {
  local rc=${CODE[$1]}
  DONE=1
  if [ "$MODE" != --sync-only ] && [ -s "$INSTALLER_FILE" ]; then
    say "czeka na instalator: $(paste -sd ';' "$INSTALLER_FILE" | sed 's/;/; /g')"
    say "uruchom raz Zainstaluj-i-uruchom.cmd (potrzebne haslo do Ubuntu)"
  fi
  say "wynik: $1"
  echo "ZSE_UPDATE=$1"
  if [ "$MODE" = --sync-only ] && { [ "$1" = UPDATED ] || [ "$1" = NOCHANGE ]; }; then rc=0; fi
  exit "$rc"
}
trap '[ -n "$DONE" ] || { say "nieoczekiwany blad, szczegoly wyzej"; echo "ZSE_UPDATE=FAILED"; exit 12; }' EXIT

git_id() {
  if git config user.email >/dev/null; then git "$@"
  else git -c user.name="ZSE kiosk" -c user.email=kiosk@localhost "$@"; fi
}

# Default of VAR=${VAR:-value} in start.sh at a given commit (avatar, LLM model).
start_default() {
  git show "$2:start.sh" 2>/dev/null | sed -nE "s/^(export +)?$1=\\$\\{$1:-([^}]*)\\}.*/\\2/p" | head -n1 || true
}

# First KEY=VALUE line in the gitignored local.env (per-laptop settings, same rule as start.sh).
local_env() {
  [ -f "$ZSE_HOME/local.env" ] || return 0
  sed -nE "s/^[[:space:]]*$1[[:space:]]*=[[:space:]]*\"?([^\"\r]*)\"?\r?\$/\1/p" "$ZSE_HOME/local.env" | sed -n 1p
}

needs_installer() {
  grep -qxF "$1" "$INSTALLER_FILE" 2>/dev/null || echo "$1" >>"$INSTALLER_FILE"
}

backup_ref() {
  local name
  name="backup/$(date '+%F_%H%M%S')"
  git show-ref -q --verify "refs/heads/$name" && name="$name-$$"
  git branch "$name" "$1"
  say "lokalne commity zapisane w galezi $name (powrot: git -C ~/zse-avatar checkout $name)"
}

# Sets SYNC (OK, OFFLINE, FAILED), OLD (HEAD before), MOVED (0/1).
sync_repo() {
  local cur upstream remote branch target err msg
  OLD=$(git rev-parse HEAD) MOVED=0
  cur=$(git symbolic-ref -q --short HEAD || true)
  upstream=$(git rev-parse -q --abbrev-ref --symbolic-full-name '@{u}' 2>/dev/null || true)
  if [ -n "$cur" ] && [ "${upstream#*/}" != "$upstream" ]; then
    remote=${upstream%%/*} branch=${upstream#*/} LOCAL_BRANCH=$cur
  else
    remote=origin branch=${ZSE_UPDATE_BRANCH:-main} LOCAL_BRANCH=${ZSE_UPDATE_BRANCH:-main}
  fi

  err=$(mktemp)
  if ! GIT_TERMINAL_PROMPT=0 GIT_HTTP_LOW_SPEED_LIMIT=1000 GIT_HTTP_LOW_SPEED_TIME=10 \
       GIT_SSH_COMMAND="${GIT_SSH_COMMAND:-ssh -o BatchMode=yes -o ConnectTimeout=10}" \
       timeout "${ZSE_UPDATE_TIMEOUT:-30}" \
       git fetch -q --no-tags "$remote" "+refs/heads/$branch:refs/remotes/$remote/$branch" 2>"$err"; then
    printf '%s git fetch %s %s: %s\n' "$(date '+%F %T')" "$remote" "$branch" "$(tr '\n' ' ' <"$err")" >>"$LOG" || true
    rm -f "$err"
    SYNC=OFFLINE; return 0
  fi
  rm -f "$err"
  target=$(git rev-parse --verify -q "refs/remotes/$remote/$branch^{commit}")

  if [ -n "$(git status --porcelain --untracked-files=all)" ]; then
    git status --porcelain --untracked-files=all | cut -c4- | sed 's/.* -> //' >>"$EXTRA_FILE"
    msg="zse-update $(date '+%F %T'): lokalne zmiany przed aktualizacja"
    if ! git_id stash push -q -u -m "$msg"; then
      say "BLAD: nie udalo sie zapisac lokalnych zmian, aktualizacja przerwana (nic nie zmieniono)"
      SYNC=FAILED; return 0
    fi
    say "lokalne zmiany zapisane w git stash: \"$msg\""
    say "podglad: git -C ~/zse-avatar stash show -p stash@{0}; przywrocenie: git -C ~/zse-avatar stash pop"
    MOVED=1
  fi

  if { [ -z "$cur" ] || [ "$cur" = "$LOCAL_BRANCH" ]; } && [ -n "$(git rev-list -n1 "$target..HEAD")" ]; then
    backup_ref HEAD
  fi
  if [ -n "$cur" ] && [ "$cur" != "$LOCAL_BRANCH" ] && git show-ref -q --verify "refs/heads/$LOCAL_BRANCH" \
     && [ -n "$(git rev-list -n1 "$target..refs/heads/$LOCAL_BRANCH")" ]; then
    backup_ref "refs/heads/$LOCAL_BRANCH"
  fi

  if [ "$cur" != "$LOCAL_BRANCH" ] || [ "$OLD" != "$target" ]; then
    if ! git checkout -q -B "$LOCAL_BRANCH" "$target"; then
      say "BLAD: nie udalo sie przejsc na $remote/$branch"
      SYNC=FAILED; return 0
    fi
    git branch -q --set-upstream-to="$remote/$branch" "$LOCAL_BRANCH" || true
    say "nowa wersja: ${OLD:0:7} -> ${target:0:7} ($remote/$branch)"
    git log --oneline --no-decorate -n 5 "$OLD..$target" 2>/dev/null | sed 's/^/    /' || true
    MOVED=1
  fi
  SYNC=OK
}

step_pip() {
  local pip="$ZSE_HOME/.venv/bin/pip" line
  [ -x "$pip" ] || { say "BLAD: brak srodowiska .venv, uruchom instalator"; return 1; }
  export PIP_DEFAULT_TIMEOUT=30 PIP_RETRIES=2 PIP_DISABLE_PIP_VERSION_CHECK=1
  if [ "$1" = 1 ]; then
    line=$(grep -m1 -E '^[[:space:]]*pip install .*torch==' scripts/setup.sh || true)
    if [ -n "$line" ]; then
      say "instaluje PyTorch: $line"
      run bash -c "source '$ZSE_HOME/.venv/bin/activate' && $line" || { say "BLAD: instalacja PyTorch nie powiodla sie"; return 1; }
    fi
  fi
  say "instaluje zaleznosci Pythona (requirements.lock)"
  run "$pip" install -q -r "$ZSE_HOME/requirements.lock" || { say "BLAD: pip install nie powiodl sie"; return 1; }
}

# Undo the patch of the previously installed commit, then let link-livetalking.sh apply the new one.
# Only tracked files are reset: LiveTalking/data and models are untracked and stay.
step_livetalking() {
  local lt="$ZSE_HOME/LiveTalking" applied=$1 old_patch prev bk
  if [ -d "$lt/.git" ] && [ "$(git -C "$lt" rev-parse HEAD)" = "$(cat patches/LIVETALKING_COMMIT)" ] \
     && git -C "$lt" apply -R --check "$ZSE_HOME/patches/livetalking.patch" 2>/dev/null; then
    run bash scripts/link-livetalking.sh || return 1
    return 0
  fi
  old_patch="$GITD/zse-livetalking-old.patch"
  : >"$old_patch"
  prev=
  if [ -d "$lt/.git" ]; then
    prev=$(git -C "$lt" rev-parse HEAD)
    git show "$applied:patches/livetalking.patch" >"$old_patch" 2>/dev/null || true
    if [ -s "$old_patch" ] && git -C "$lt" apply -R --check --whitespace=nowarn "$old_patch" 2>/dev/null; then
      git -C "$lt" apply -R --whitespace=nowarn "$old_patch"
      say "LiveTalking: cofnieto poprzedni patch"
    elif ! git -C "$lt" diff --quiet; then
      bk="$lt/zse-lokalne-zmiany-$(date '+%F_%H%M%S').diff"
      git -C "$lt" diff >"$bk"
      git -C "$lt" reset -q --hard
      say "LiveTalking: patch nie pasowal, zmiany zapisane w $bk, pliki upstreamu przywrocone"
    fi
  fi
  say "LiveTalking: nakladam nowy patch"
  run bash scripts/link-livetalking.sh && return 0

  say "BLAD: nie udalo sie przygotowac LiveTalking"
  if [ -n "$prev" ] && git -C "$lt" diff --quiet && git -C "$lt" checkout -q "$prev" 2>/dev/null \
     && { [ ! -s "$old_patch" ] || git -C "$lt" apply --whitespace=nowarn "$old_patch" 2>/dev/null; }; then
    say "LiveTalking przywrocony do poprzedniej wersji (nowy kod moze z nia nie wspolpracowac)"
  else
    say "UWAGA: LiveTalking jest bez patcha ZSE, awatar moze nie dzialac. Uruchom instalator (Zainstaluj-i-uruchom.cmd)"
  fi
  return 1
}

# Default avatar at a commit: scripts/avatar-default.sh, or the start.sh line of commits before that file.
default_avatar() {
  local d
  d=$(git show "$1:scripts/avatar-default.sh" 2>/dev/null | sed -n 's/^ZSE_DEFAULT_AVATAR=//p' || true)
  echo "${d:-$(start_default AVATAR_ID "$1")}"
}

step_assets() {
  local av
  # Same precedence as start.sh: environment > local.env > default. Only an explicit choice is passed on, so that
  # fetch-assets.sh can fall back while the default avatar is not published; a locally built one is skipped there.
  local rc=0
  av=${AVATAR_ID:-$(local_env AVATAR_ID)}
  ASSETS_RAN=1
  say "pobieram nowe pliki awatara i modeli (fetch-assets.sh, awatar ${av:-domyslny})"
  if [ -n "$av" ]; then
    AVATAR_ID=$av run bash scripts/fetch-assets.sh || rc=$?
  else
    run env -u AVATAR_ID bash scripts/fetch-assets.sh || rc=$?
  fi
  case "$rc" in
    0) ;;
    3) say "awatar czeka na dokonczenie pobierania, pokaz dziala na starszej twarzy; ponowna proba przy kazdym starcie" ;;
    *) say "BLAD: fetch-assets.sh nie powiodl sie"; return 1 ;;
  esac
}

# Resumes a download that fetch-assets.sh could not finish; succeeds once the avatar is in place.
retry_pending() {
  [ -s "$PENDING_FILE" ] || return 1
  say "wznawiam przerwane pobieranie awatara $(cat "$PENDING_FILE")"
  step_assets || true
  [ ! -s "$PENDING_FILE" ]
}

step_model() {
  local url=${OLLAMA_URL:-http://127.0.0.1:11434}
  if command -v ollama >/dev/null && curl -sf -m 3 -o /dev/null "$url/api/version"; then
    say "pobieram model jezykowy $1"
    run ollama pull "$1" </dev/null && return 0
    say "BLAD: ollama pull $1 nie powiodl sie"
    return 1
  fi
  say "BLAD: Ollama nie odpowiada, nie moge pobrac modelu $1 (ponowna proba przy nastepnym starcie)"
  return 1
}

step_wsl_fixes() {
  if ! grep -qi microsoft /proc/version 2>/dev/null; then say "poprawki WSL pominiete (to nie jest WSL)"; return 0; fi
  if sudo -n true 2>/dev/null; then
    say "instaluje poprawki systemowe WSL"
    run sudo -n bash scripts/install-wsl-fixes.sh && return 0
  fi
  needs_installer "poprawki systemowe WSL (system/, install-wsl-fixes.sh)"
}

step_ollama_conf() {
  if sudo -n true 2>/dev/null && sudo -n mkdir -p /etc/systemd/system/ollama.service.d \
     && sudo -n cp system/ollama-override.conf /etc/systemd/system/ollama.service.d/override.conf \
     && sudo -n systemctl daemon-reload && sudo -n systemctl restart ollama; then
    say "zaktualizowano konfiguracje Ollamy"
    return 0
  fi
  needs_installer "konfiguracja Ollamy (system/ollama-override.conf)"
}

apply_changes() {
  local head applied changed setup_diff torch=0 failed=0 old_m new_m
  head=$(git rev-parse HEAD)
  applied=$(cat "$APPLIED_FILE" 2>/dev/null || true)
  if ! git cat-file -e "${applied:-none}^{commit}" 2>/dev/null; then
    say "nieznany poprzedni stan instalacji, sprawdzam tylko lokalne zmiany"
    applied=$head
  fi
  changed=$( { git diff --name-only "$applied" "$head"; cat "$EXTRA_FILE" 2>/dev/null || true; } | sort -u)
  has() { grep -qxE "$1" <<<"$changed"; }

  setup_diff=$(git diff "$applied" "$head" -- scripts/setup.sh | grep -E '^[+-]' | grep -vE '^(\+\+\+|---) ' || true)
  grep -q 'torch==' <<<"$setup_diff" && torch=1
  if [ "$torch" = 1 ] || has 'requirements\.lock'; then step_pip "$torch" || failed=1; fi
  if has 'patches/.*|scripts/link-livetalking\.sh'; then step_livetalking "$applied" || failed=1; fi
  if has 'assets\.sha256|scripts/fetch-assets\.sh|scripts/avatar-default\.sh' \
     || [ "$(default_avatar "$applied")" != "$(default_avatar "$head")" ]; then
    step_assets || failed=1
  fi
  if [ -z "$ASSETS_RAN" ] && [ -s "$PENDING_FILE" ]; then retry_pending || true; fi
  old_m=$(start_default LLM_MODEL "$applied")
  new_m=$(start_default LLM_MODEL "$head")
  if [ -n "$new_m" ] && [ "$old_m" != "$new_m" ]; then step_model "$new_m" || failed=1; fi
  if has 'system/zse-.*|scripts/install-wsl-fixes\.sh'; then step_wsl_fixes; fi
  if has 'system/ollama-override\.conf'; then step_ollama_conf; fi
  if [ -n "$(grep -vE 'torch==|LLM_MODEL=|^[+-][[:space:]]*(#|$)' <<<"$setup_diff" || true)" ]; then
    needs_installer "zmiany w scripts/setup.sh (pakiety systemowe, Ollama albo modele)"
  fi

  if [ "$failed" = 1 ]; then
    say "nie wszystko sie udalo, ponowna proba przy nastepnym starcie (log: ~/zse-avatar/update.log)"
    finish FAILED
  fi
  echo "$head" >"$APPLIED_FILE"
  rm -f "$EXTRA_FILE"
  finish UPDATED
}

main() {
  case "$MODE" in
    --mark-installed)
      git rev-parse HEAD >"$APPLIED_FILE"
      rm -f "$INSTALLER_FILE" "$EXTRA_FILE"
      finish NOCHANGE ;;
    --apply) apply_changes ;;
    --sync-only|update) ;;
    *) echo "uzycie: $0 [--sync-only|--mark-installed]" >&2; DONE=1; exit 2 ;;
  esac
  if [ -n "${ZSE_NO_UPDATE:-}" ] && [ "$ZSE_NO_UPDATE" != 0 ]; then
    say "aktualizacja pominieta (ZSE_NO_UPDATE)"
    finish SKIPPED
  fi

  # The fd stays open across the exec below, so --apply keeps holding the lock.
  if command -v flock >/dev/null; then
    exec 9>"$GITD/zse-update.lock"
    flock -w 900 9 || { say "inna aktualizacja wciaz trwa, pomijam"; finish SKIPPED; }
  fi
  if [ -f "$LOG" ] && [ "$(wc -l <"$LOG")" -gt 5000 ]; then
    tail -n 2000 "$LOG" >"$GITD/zse-update-log.tmp" && mv "$GITD/zse-update-log.tmp" "$LOG"
  fi

  sync_repo
  case "$SYNC" in
    OFFLINE)
      say "GitHub nieosiagalny (brak internetu?), start bez aktualizacji"
      if [ -f "$APPLIED_FILE" ] && [ "$(cat "$APPLIED_FILE")" != "$(git rev-parse HEAD)" ]; then
        say "uwaga: poprzednia aktualizacja nie zostala dokonczona, ponowna proba przy starcie z internetem"
      fi
      [ ! -s "$PENDING_FILE" ] || say "pobieranie awatara $(cat "$PENDING_FILE") wznowi sie przy starcie z internetem"
      finish OFFLINE ;;
    FAILED) finish FAILED ;;
  esac
  if [ "$MODE" = --sync-only ]; then
    [ "$MOVED" = 1 ] && finish UPDATED
    finish NOCHANGE
  fi

  # First run: whatever was checked out before is what the installer set up.
  [ -s "$APPLIED_FILE" ] || echo "$OLD" >"$APPLIED_FILE"
  if [ "$MOVED" = 0 ] && [ "$(cat "$APPLIED_FILE")" = "$(git rev-parse HEAD)" ] && [ ! -s "$EXTRA_FILE" ]; then
    if retry_pending; then
      say "awatar pobrany, serwer uruchomi sie z nim ponownie"
      finish UPDATED
    fi
    say "brak zmian"
    finish NOCHANGE
  fi
  [ "$MOVED" = 1 ] || say "poprzednia aktualizacja nie byla dokonczona, ponawiam"
  # Install steps come from the version just checked out, not from this (possibly older) copy.
  if [ -f "$ZSE_HOME/scripts/update.sh" ]; then
    exec bash "$ZSE_HOME/scripts/update.sh" --apply
  fi
  apply_changes
}

main "$@"
