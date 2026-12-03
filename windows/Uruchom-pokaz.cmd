@echo off
rem Tryb pokazowy: uruchamia awatara ZSE i otwiera go w Microsoft Edge na pelnym ekranie (kiosk).
rem Wyjscie z kiosku: Alt+F4. Serwer dziala w osobnym oknie, zamkniecie tego okna wylacza awatara.
rem Osobny profil przegladarki (ZSE-kiosk) + automatyczna zgoda na mikrofon tylko w tym profilu.
rem zachecaj=90: gdy nikt nie rozmawia, Kuba co 90 s zaprasza przechodzacych (usun ten parametr, aby wylaczyc).
set "URL=http://localhost:8010/zse/index.html?kiosk=1&zachecaj=90"
set "CHECK=http://localhost:8010/zse/index.html"
curl.exe -s -o nul --connect-timeout 2 --max-time 3 "%CHECK%" && goto ready
echo Uruchamianie awatara ZSE... (start trwa ok. 30-90 s)
start "Awatar ZSE: serwer (zamknij to okno, aby wylaczyc)" wsl -d Ubuntu -- bash -lc "bash ~/zse-avatar/start.sh"
set /a n=0
:wait
curl.exe -s -o nul --connect-timeout 2 --max-time 3 "%CHECK%" && goto ready
set /a n+=1
if %n% GEQ 90 goto fail
ping -n 3 127.0.0.1 >nul
goto wait
:ready
echo Serwer gotowy, otwieram tryb pokazowy (Alt+F4 zamyka).
start "" msedge --kiosk "%URL%" --edge-kiosk-type=fullscreen --user-data-dir="%LOCALAPPDATA%\ZSE-kiosk" ^
  --no-first-run --use-fake-ui-for-media-stream --autoplay-policy=no-user-gesture-required
exit /b 0
:fail
echo Serwer nie odpowiada, sprawdz okno "Awatar ZSE: serwer".
exit /b 1
