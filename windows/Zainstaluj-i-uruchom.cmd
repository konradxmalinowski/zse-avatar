@echo off
rem Wirtualny ambasador ZSE: instalacja i uruchomienie (dwuklik). Szczegoly w zainstaluj.ps1 obok.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0zainstaluj.ps1" %*
