@echo off
rem Launcher awatara ZSE. Uruchamiaja go skroty Uruchom-awatara.cmd i Uruchom-pokaz.cmd, zawsze z kopii w %LOCALAPPDATA%\ZSE:
rem cmd czyta wykonywany plik na biezaco, wiec aktualizacja nie moze podmienic pliku, ktory wlasnie dziala.
rem Faza 1 (kopia -1) aktualizuje projekt, faza 2 (kopia -2, juz z nowej wersji) uruchamia serwer i przegladarke.
rem Zmienne ze skrotu: ZSE_MODE (awatar/pokaz), ZSE_WSL (-d Ubuntu albo puste), ZSE_WIN, ZSE_RUN.
if "%~1"=="run" goto main
set "ZSE_STUB=%~1"
if /i "%~2"=="/bez-aktualizacji" set "ZSE_NO_UPDATE=1"
if not defined ZSE_RUN set "ZSE_RUN=%LOCALAPPDATA%\ZSE"
set "ZSE_UPD=SKIPPED"
if defined ZSE_NO_UPDATE if not "%ZSE_NO_UPDATE%"=="0" (
  echo Aktualizacja pominieta - ustawiono ZSE_NO_UPDATE.
  goto phase2
)
echo Sprawdzam aktualizacje...
wsl.exe %ZSE_WSL% --exec bash -lc "bash ~/zse-avatar/scripts/update.sh"
set "ZSE_RC=%errorlevel%"
set "ZSE_UPD=FAILED"
if "%ZSE_RC%"=="0" set "ZSE_UPD=NOCHANGE"
if "%ZSE_RC%"=="10" set "ZSE_UPD=UPDATED"
if "%ZSE_RC%"=="11" set "ZSE_UPD=OFFLINE"
if "%ZSE_RC%"=="13" set "ZSE_UPD=SKIPPED"
:phase2
if not defined ZSE_WIN goto main
fc /b "%ZSE_WIN%\zse-launcher.cmd" "%ZSE_RUN%\zse-launcher-2.cmd" >nul 2>&1 || copy /y "%ZSE_WIN%\zse-launcher.cmd" "%ZSE_RUN%\zse-launcher-2.cmd" >nul
if not exist "%ZSE_RUN%\zse-launcher-2.cmd" goto main
"%ZSE_RUN%\zse-launcher-2.cmd" run

:main
if not defined ZSE_MODE set "ZSE_MODE=awatar"
call :refresh_stub
set "CHECK=http://localhost:8010/zse/index.html"
rem Tryb pokazowy: osobny profil przegladarki (ZSE-kiosk) + automatyczna zgoda na mikrofon tylko w tym profilu.
rem zachecaj=90: gdy nikt nie rozmawia, Konrad co 90 s zaprasza przechodzacych (usun ten parametr, aby wylaczyc).
set "URL=http://localhost:8010/"
if /i "%ZSE_MODE%"=="pokaz" set "URL=http://localhost:8010/zse/index.html?kiosk=1&zachecaj=90"

set "ZSE_UP="
curl.exe -s -o nul --connect-timeout 2 --max-time 3 "%CHECK%" && set "ZSE_UP=1"
if "%ZSE_UPD%"=="UPDATED" goto restart_server
rem Dzialajacy serwer z innej wersji niz kod na dysku (np. po instalatorze albo git pull) tez trzeba zrestartowac.
rem Po nieudanej aktualizacji nie: stary serwer dziala, a nowy kod moze nie miec zaleznosci.
if not defined ZSE_UP goto check_running
if "%ZSE_UPD%"=="FAILED" goto check_running
wsl.exe %ZSE_WSL% --exec bash -lc "bash ~/zse-avatar/start.sh --is-stale" || goto check_running
goto stop_server
:restart_server
echo Zainstalowano nowa wersje, ponowne uruchomienie serwera.
:stop_server
rem Zatrzymac dzialajacy (albo wlasnie ladujacy sie) serwer, okno serwera sie zamknie, potem start od nowa.
wsl.exe %ZSE_WSL% --exec bash -lc "bash ~/zse-avatar/start.sh --stop"
set "ZSE_UP="
:check_running
if not defined ZSE_UP goto start_server
echo Awatar juz dziala.
if "%ZSE_UPD%"=="FAILED" echo Aktualizacja nie powiodla sie, awatar dziala dalej na poprzedniej wersji.
goto ready

:start_server
if "%ZSE_UPD%"=="FAILED" echo Uwaga: aktualizacja nie powiodla sie, szczegoly w ~/zse-avatar/update.log.
echo Uruchamianie awatara ZSE... (start trwa ok. 30-90 s)
start "Awatar ZSE: serwer (zamknij to okno, aby wylaczyc)" wsl.exe %ZSE_WSL% -- bash -lc "bash ~/zse-avatar/start.sh"
set /a n=0
:wait
curl.exe -s -o nul --connect-timeout 2 --max-time 3 "%CHECK%" && goto ready
set /a n+=1
if %n% GEQ 90 goto fail
ping -n 3 127.0.0.1 >nul
goto wait

:ready
if /i "%ZSE_MODE%"=="pokaz" goto ready_kiosk
echo Serwer gotowy, otwieram przegladarke.
start "" "%URL%"
goto done
:ready_kiosk
echo Serwer gotowy, otwieram tryb pokazowy (Alt+F4 zamyka).
start "" msedge --kiosk "%URL%" --edge-kiosk-type=fullscreen --user-data-dir="%LOCALAPPDATA%\ZSE-kiosk" ^
  --no-first-run --use-fake-ui-for-media-stream --autoplay-policy=no-user-gesture-required
:done
if "%ZSE_UPD%"=="FAILED" timeout /t 15
exit /b 0
:fail
echo Serwer nie odpowiada, sprawdz okno "Awatar ZSE: serwer".
pause
exit /b 1

rem Odswieza skrot na Pulpicie, ktory uruchomil launcher, gdy w repozytorium jest nowsza wersja.
rem Bezpieczne, bo skrot oddal sterowanie bez "call" i cmd juz go nie czyta. Stare pelne kopie (bez znacznika) zostaja.
:refresh_stub
if not defined ZSE_STUB exit /b 0
if not defined ZSE_WIN exit /b 0
set "ZSE_STUB_SRC=%ZSE_WIN%\Uruchom-awatara.cmd"
if /i "%ZSE_MODE%"=="pokaz" set "ZSE_STUB_SRC=%ZSE_WIN%\Uruchom-pokaz.cmd"
if not exist "%ZSE_STUB%" exit /b 0
if not exist "%ZSE_STUB_SRC%" exit /b 0
findstr /c:"ZSE-STUB" "%ZSE_STUB%" >nul 2>&1 || exit /b 0
fc /b "%ZSE_STUB_SRC%" "%ZSE_STUB%" >nul 2>&1 && exit /b 0
copy /y "%ZSE_STUB_SRC%" "%ZSE_STUB%" >nul && echo Odswiezono skrot na Pulpicie.
exit /b 0
