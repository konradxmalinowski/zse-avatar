@echo off
rem Skrot na Pulpit: tryb pokazowy, awatar ZSE w Microsoft Edge na pelnym ekranie (kiosk). Wyjscie z kiosku: Alt+F4.
rem Ten plik tylko odnajduje projekt w WSL i oddaje sterowanie launcherowi z repozytorium (windows\zse-launcher.cmd),
rem dzieki temu nie zmienia sie przy aktualizacjach. Znacznik dla launchera, ktory go odswieza: ZSE-STUB
set "ZSE_MODE=pokaz"
set "ZSE_DISTRO=Ubuntu"
set "ZSE_WSL=-d %ZSE_DISTRO%"
wsl.exe %ZSE_WSL% --exec true >nul 2>&1
if not "%errorlevel%"=="0" (
  echo Nie znaleziono dystrybucji WSL "%ZSE_DISTRO%", uzywam domyslnej dystrybucji WSL.
  set "ZSE_WSL="
)
set "ZSE_WIN="
for /f "usebackq delims=" %%p in (`wsl.exe %ZSE_WSL% --exec bash -c "wslpath -w ~/zse-avatar/windows"`) do set "ZSE_WIN=%%p"
if not exist "%ZSE_WIN%\zse-launcher.cmd" (
  echo Nie znaleziono projektu ~/zse-avatar w WSL. Uruchom instalator Zainstaluj-i-uruchom.cmd.
  pause
  exit /b 1
)
set "ZSE_RUN=%LOCALAPPDATA%\ZSE"
if not exist "%ZSE_RUN%" mkdir "%ZSE_RUN%"
fc /b "%ZSE_WIN%\zse-launcher.cmd" "%ZSE_RUN%\zse-launcher-1.cmd" >nul 2>&1 || copy /y "%ZSE_WIN%\zse-launcher.cmd" "%ZSE_RUN%\zse-launcher-1.cmd" >nul
rem Bez "call": sterowanie nie wraca do tego pliku, wiec launcher moze go bezpiecznie podmienic.
"%ZSE_RUN%\zse-launcher-1.cmd" "%~f0" %*
