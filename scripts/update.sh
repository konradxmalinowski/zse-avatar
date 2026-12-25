#!/bin/bash
# Bridge for computers that still run the first version of the avatar (WSL, 2026).
# Their launcher follows the main branch and runs this file after every update. The first version no longer lives
# here, so the checkout goes back to its last commit and the old avatar keeps working until somebody installs the
# new program. Remove this file when no such computer is left.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
last=$(git log -1 --format=%H --diff-filter=D -- start.sh)
if [ -z "$last" ]; then
  echo "[aktualizacja] nie znaleziono poprzedniej wersji w historii"
  echo "ZSE_UPDATE=FAILED"; exit 12
fi
branch=$(git symbolic-ref -q --short HEAD || echo main)
git checkout -q -B "$branch" "$last^"
git rev-parse HEAD > "$(git rev-parse --absolute-git-dir)/zse-applied"
echo "[aktualizacja] Jest nowy program ZSE Avatar dla Windows, bez Ubuntu i przegladarki:"
echo "[aktualizacja]   https://github.com/konradxmalinowski/zse-avatar/releases/latest"
echo "[aktualizacja] Do czasu instalacji dziala dotychczasowa wersja."
echo "ZSE_UPDATE=NOCHANGE"
