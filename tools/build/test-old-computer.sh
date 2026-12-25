#!/bin/bash
# A computer with the first version of the avatar updates to the current commit: it must end on its last working code.
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
git clone -q --bare "$root" "$tmp/hub"
git -C "$tmp/hub" update-ref refs/heads/main "$(git -C "$root" rev-parse HEAD)"
last=$(git -C "$root" log -1 --format=%H --diff-filter=D -- start.sh)^
git clone -q "$tmp/hub" "$tmp/laptop" 2>/dev/null
cd "$tmp/laptop"
git checkout -q -B main "$last"
git branch -q --set-upstream-to=origin/main main
for n in 1 2; do
  rc=0; out=$(bash scripts/update.sh 2>&1) || rc=$?
  echo "$out"
  [ "$rc" = 0 ] || { echo "kod wyjścia $rc"; exit 1; }
  [ -f start.sh ] && [ -f windows/zse-launcher.cmd ] && [ -f app/zse/dialog.py ] || { echo "zabrakło plików starej wersji"; exit 1; }
  [ "$(git rev-parse HEAD)" = "$(git rev-parse "$last")" ] || { echo "zła wersja"; exit 1; }
done
echo "stary komputer działa dalej"
