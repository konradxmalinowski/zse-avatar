#!/bin/bash
# Installs the .deb in an empty system, talks to the avatar, kills it, upgrades and removes it. Run in a container.
set -euo pipefail
export DEBIAN_FRONTEND=noninteractive
apt-get update -qq
apt-get install -y -qq xvfb dbus-x11 procps ca-certificates >/dev/null
ok() { echo "OK  $*"; }
apt-get install -y -qq ./in/*.deb >/dev/null; ok "pakiet zainstalowany z zależnościami"
RES="/usr/lib/ZSE Avatar"
for f in /usr/bin/zse-avatar /usr/bin/zse-worker "$RES/libonnxruntime.so" "$RES/catalog.json" "$RES/characters/android/motion.zsepack"; do
  [ -s "$f" ] || { echo "brak $f"; exit 1; }
done; ok "pliki na miejscu"

export ZSE_DATA_DIR=/tmp/zse HOME=/tmp/home; mkdir -p $HOME
export ZSE_WORKER=/usr/bin/zse-worker ZSE_RESOURCES="$RES"
chmod +x tool/zse-tool
tool/zse-tool install asr-parakeet vad-silero voice-mc-speech runtime-llm
ZSE_ORT_LIB="$RES/libonnxruntime.so" tool/zse-tool talk "Jakie kierunki mogę wybrać?" "Czy jest internat?" "Kim był Stanisław Staszic?"; ok "rozmowa głosowa"

unset ZSE_WORKER ZSE_RESOURCES
start() { xvfb-run -a dbus-run-session /usr/bin/zse-avatar >/tmp/app.log 2>&1 & }
LOG=/tmp/zse/logs/zse-avatar.log
start; sleep 8; pgrep -x zse-avatar >/dev/null || { cat /tmp/app.log; exit 1; }; ok "okno działa (pierwsze uruchomienie)"
pkill -x zse-avatar; sleep 2
echo '{"version":1,"setup_done":true,"llm":"none","check_updates":false,"volume":0.35}' > /tmp/zse/data/settings.json
: > $LOG; start
for _ in $(seq 60); do grep -q "asr: gotowy" $LOG && grep -q "face: gotowy" $LOG && break; sleep 1; done
grep "gotowy" $LOG; [ "$(pgrep -cx zse-worker)" = 4 ] || { cat $LOG; exit 1; }; ok "rozmowa uruchomiona, cztery procesy"
pkill -KILL -x zse-avatar; sleep 3
pgrep -x zse-worker && { echo "procesy zostały po awarii"; exit 1; }; ok "po zabiciu programu nic nie zostaje"

apt-get install -y -qq --reinstall ./in/*.deb >/dev/null
grep -q '"volume":0.35' /tmp/zse/data/settings.json && [ -f /tmp/zse/models/asr-parakeet/installed.json ]; ok "ponowna instalacja zachowuje dane"
apt-get remove -y -qq zse-avatar >/dev/null
[ ! -e /usr/bin/zse-avatar ] && [ ! -e "$RES" ]; ok "odinstalowany"

# AppImage without FUSE, as in a container
cp in/*.AppImage /tmp/a.AppImage; chmod +x /tmp/a.AppImage; cd /tmp
: > $LOG; APPIMAGE_EXTRACT_AND_RUN=1 xvfb-run -a dbus-run-session /tmp/a.AppImage >/tmp/app.log 2>&1 &
for _ in $(seq 60); do grep -q "asr: gotowy" $LOG && grep -q "face: gotowy" $LOG && break; sleep 1; done
grep -q "face: gotowy" $LOG || { cat $LOG /tmp/app.log; exit 1; }; ok "AppImage działa"
pkill -f zse-avatar || true
