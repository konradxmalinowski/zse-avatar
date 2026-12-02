@echo off
rem Uruchamia wirtualnego ambasadora ZSE (WSL Ubuntu) i otwiera strone w przegladarce.
rem Serwer dziala w osobnym oknie - zamkniecie tego okna wylacza awatara.
curl.exe -s -o nul --connect-timeout 2 --max-time 3 http://localhost:8010/zse/index.html && (
  echo Awatar juz dziala.
  goto ready
)
echo Uruchamianie awatara ZSE... (start trwa ok. 30-90 s)
start "Awatar ZSE - serwer (zamknij to okno, aby wylaczyc)" wsl -d Ubuntu -- bash -lc "bash ~/zse-avatar/start.sh"
set /a n=0
:wait
curl.exe -s -o nul --connect-timeout 2 --max-time 3 http://localhost:8010/zse/index.html && goto ready
set /a n+=1
if %n% GEQ 90 goto fail
ping -n 3 127.0.0.1 >nul
goto wait
:ready
echo Serwer gotowy - otwieram przegladarke.
start "" http://localhost:8010/
exit /b 0
:fail
echo Serwer nie odpowiada - sprawdz okno "Awatar ZSE - serwer".
exit /b 1
