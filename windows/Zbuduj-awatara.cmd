@echo off
rem Wirtualny ambasador ZSE: budowa i wlaczenie awatara-androida Konrad (dwuklik). Powrot: Zbuduj-awatara.cmd -Przywroc
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0zbuduj-awatara.ps1" %*
