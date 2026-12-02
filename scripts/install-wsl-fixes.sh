#!/bin/bash
# WSL2 only (run as root): stable clock for smooth audio/video.
# Problem seen: hv_utils time sync and systemd-timesyncd fought each other → clock stepped back ~2.3 s every ~32 s
# → WebRTC pacing froze. Fix: Hyper-V TSC clocksource + no NTP inside WSL (Hyper-V keeps the time).
# Revert: systemctl disable --now zse-clocksource; systemctl unmask systemd-timesyncd; systemctl enable --now systemd-timesyncd
set -euo pipefail
ZSE_HOME="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
CS=/sys/devices/system/clocksource/clocksource0
if ! grep -qw hyperv_clocksource_tsc_page $CS/available_clocksource; then
  echo "hyperv_clocksource_tsc_page niedostępny – pomijam"; exit 0
fi
cp "$ZSE_HOME/system/zse-clocksource.service" /etc/systemd/system/
systemctl daemon-reload
systemctl enable --now zse-clocksource.service
systemctl disable --now systemd-timesyncd 2>/dev/null || true
systemctl mask systemd-timesyncd
echo "clocksource: $(cat $CS/current_clocksource)"
