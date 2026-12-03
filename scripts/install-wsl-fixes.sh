#!/bin/bash
# WSL2 only (run as root).
# 1) Memory: WSL keeps Linux file cache (models read at start, ~9 GB) away from Windows, and the running avatar never
#    lets the CPU go idle, so autoMemoryReclaim does not kick in. A timer drops the clean file cache every 5 minutes
#    (measured: WSL VM 15.4 -> 8.4 GB, Windows free RAM 2.9 -> 9.9 GB, the avatar keeps running).
#    Revert: systemctl disable --now zse-dropcache.timer
# 2) Clock: hv_utils time sync and systemd-timesyncd fought each other: the clock stepped back ~2.3 s every ~32 s
#    and WebRTC pacing froze. Fix: Hyper-V TSC clocksource and no NTP inside WSL (Hyper-V keeps the time).
#    Revert: systemctl disable --now zse-clocksource; systemctl unmask systemd-timesyncd; systemctl enable --now systemd-timesyncd
set -euo pipefail
ZSE_HOME="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

cp "$ZSE_HOME/system/zse-dropcache.service" "$ZSE_HOME/system/zse-dropcache.timer" /etc/systemd/system/
systemctl daemon-reload
systemctl enable --now zse-dropcache.timer
echo "dropcache timer: $(systemctl is-active zse-dropcache.timer)"

CS=/sys/devices/system/clocksource/clocksource0
if ! grep -qw hyperv_clocksource_tsc_page $CS/available_clocksource; then
  echo "hyperv_clocksource_tsc_page niedostępny, pomijam poprawkę zegara"; exit 0
fi
cp "$ZSE_HOME/system/zse-clocksource.service" /etc/systemd/system/
systemctl daemon-reload
systemctl enable --now zse-clocksource.service
systemctl disable --now systemd-timesyncd 2>/dev/null || true
systemctl mask systemd-timesyncd
echo "clocksource: $(cat $CS/current_clocksource)"
