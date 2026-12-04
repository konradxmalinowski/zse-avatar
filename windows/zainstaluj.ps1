# Wirtualny ambasador ZSE: instalacja i uruchomienie jednym poleceniem (Windows 10/11 + karta NVIDIA).
#
# Uzycie (PowerShell):
#   powershell -ExecutionPolicy Bypass -c "irm https://raw.githubusercontent.com/konradxmalinowski/zse-avatar/main/windows/zainstaluj.ps1 | iex"
# albo dwuklik na windows\Zainstaluj-i-uruchom.cmd w pobranym repozytorium.
#
# Skrypt mozna uruchamiac wielokrotnie: pomija to, co juz jest zrobione, i aktualizuje projekt.
# Kroki: sterownik NVIDIA -> WSL + Ubuntu -> .wslconfig -> pobranie projektu -> scripts/setup.sh w Ubuntu
#        -> skroty na Pulpicie -> uruchomienie awatara.
param([switch]$BezUruchomienia)

# "Continue": in PowerShell 5.1 "Stop" turns any stderr line of wsl.exe into a fatal error; failures are
# detected with $LASTEXITCODE instead (InWsl throws).
$ErrorActionPreference = "Continue"
$Repo = "https://github.com/konradxmalinowski/zse-avatar"
$Distro = "Ubuntu"
$env:WSL_UTF8 = "1"          # czytelny (UTF-8) wynik polecen wsl.exe

function Step($t) { Write-Host ""; Write-Host "==> $t" -ForegroundColor Cyan }
function Ok($t)   { Write-Host "    $t" -ForegroundColor Green }
function Warn($t) { Write-Host "    $t" -ForegroundColor Yellow }
function Fail($t) { Write-Host ""; Write-Host "BLAD: $t" -ForegroundColor Red; Read-Host "Nacisnij Enter, aby zamknac"; exit 1 }
function InWsl([string]$cmd, [switch]$Root) {
  # --exec: polecenie trafia prosto do bash, bez dodatkowej powloki, ktora rozwijalaby znaki $
  if ($Root) { & wsl.exe -d $Distro -u root --exec bash -lc $cmd } else { & wsl.exe -d $Distro --exec bash -lc $cmd }
  if ($LASTEXITCODE -ne 0) { throw "polecenie w Ubuntu zakonczylo sie bledem ($LASTEXITCODE): $cmd" }
}
function HasDistro { $l = & wsl.exe -l -q; return ($LASTEXITCODE -eq 0) -and (($l | ForEach-Object { $_.Trim([char]0, ' ') }) -contains $Distro) }

Write-Host "Wirtualny ambasador ZSE - instalacja" -ForegroundColor White

# 1. Karta i sterownik NVIDIA (instalowany w Windows, nigdy w WSL)
Step "Karta NVIDIA"
$smi = Join-Path $env:WINDIR "System32\nvidia-smi.exe"
if (-not (Test-Path $smi)) {
  Start-Process "https://www.nvidia.com/pl-pl/drivers/"
  Fail "Brak sterownika NVIDIA. Zainstaluj najnowszy sterownik ze strony NVIDIA (otworzylem ja), uruchom ponownie komputer i ten skrypt jeszcze raz."
}
$gpu = & $smi --query-gpu=name,memory.total --format=csv,noheader
Ok "$gpu"

# 2. WSL + Ubuntu
Step "WSL i Ubuntu"
if (-not (HasDistro)) {
  $admin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
  if (-not $admin) {
    Warn "Instalacja WSL wymaga uprawnien administratora - uruchamiam skrypt ponownie jako administrator."
    $self = $PSCommandPath
    if (-not $self) {   # uruchomiony przez "irm | iex": zapisz kopie do pliku
      $self = Join-Path $env:TEMP "zse-zainstaluj.ps1"
      Invoke-RestMethod "$($Repo.Replace('github.com', 'raw.githubusercontent.com'))/main/windows/zainstaluj.ps1" -OutFile $self
    }
    Start-Process powershell -Verb RunAs -ArgumentList "-NoExit -ExecutionPolicy Bypass -File `"$self`""
    exit 0
  }
  Warn "Instaluje WSL i Ubuntu. Ubuntu poprosi o nazwe uzytkownika i haslo (dowolne, np. zse) - zapamietaj haslo."
  & wsl.exe --install -d $Distro
  if (-not (HasDistro)) {
    Warn "WSL zostal wlaczony. Uruchom ponownie komputer, dokoncz konfiguracje Ubuntu (otworzy sie samo)"
    Warn "i uruchom ten skrypt jeszcze raz."
    Read-Host "Nacisnij Enter, aby zamknac"; exit 0
  }
}
Ok "Ubuntu jest zainstalowane"

# systemd jest potrzebny (Ollama, poprawka zegara)
$wslconf = & wsl.exe -d $Distro -u root --exec bash -c "cat /etc/wsl.conf 2>/dev/null || true"
if (-not ($wslconf -match "systemd\s*=\s*true")) {
  InWsl "printf '\n[boot]\nsystemd=true\n' >> /etc/wsl.conf" -Root
  & wsl.exe --terminate $Distro | Out-Null
  Ok "wlaczono systemd w Ubuntu"
}

# 3. Pamiec dla WSL
Step "Pamiec RAM dla WSL"
$cfg = Join-Path $env:USERPROFILE ".wslconfig"
$ramGB = [math]::Round((Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory / 1GB)
if (Test-Path $cfg) {
  Ok "plik .wslconfig juz istnieje - zostawiam bez zmian ($cfg)"
} else {
  $mem = if ($ramGB -le 17) { "11GB" } else { "16GB" }
  @("# Ustawienia WSL dla awatara ZSE (usun plik, aby wrocic do domyslnych, potem: wsl --shutdown)",
    "[wsl2]", "memory=$mem", "swap=8GB", "", "[experimental]", "autoMemoryReclaim=dropcache") |
    Set-Content -Path $cfg -Encoding ASCII
  & wsl.exe --shutdown
  Ok "RAM komputera: $ramGB GB -> WSL dostaje $mem (zapisano $cfg)"
}

# 4. Projekt i instalacja w Ubuntu
Step "Pobieranie projektu"
InWsl "command -v git >/dev/null || (apt-get update -qq && apt-get install -y -qq git ca-certificates >/dev/null)" -Root
# update.sh --sync-only: like the launchers, local changes go to git stash / a backup/ branch instead of blocking the pull
try {
  InWsl "if [ ! -d ~/zse-avatar/.git ]; then git clone $Repo ~/zse-avatar; elif [ -f ~/zse-avatar/scripts/update.sh ]; then bash ~/zse-avatar/scripts/update.sh --sync-only; else git -C ~/zse-avatar pull --ff-only; fi"
} catch {
  Fail "nie udalo sie pobrac projektu (brak internetu?): $($_.Exception.Message)"
}
Ok "projekt w ~/zse-avatar"
# setup.sh reinstalls packages under a running server; the launcher started at the end then runs the new code.
# grep: a start.sh without --stop would treat the argument as a normal start.
InWsl "if grep -qs -- --stop ~/zse-avatar/start.sh; then bash ~/zse-avatar/start.sh --stop; fi"

Step "Instalacja (pakiety, Ollama, PyTorch, modele, awatar) - pierwszy raz ok. 20-40 min"
$user = (& wsl.exe -d $Distro --exec whoami).Trim()
# na czas instalacji sudo bez hasla, zeby nic nie przerwalo instalacji; usuwane zaraz po niej
InWsl "echo '$user ALL=(ALL) NOPASSWD:ALL' > /etc/sudoers.d/zse-setup && chmod 440 /etc/sudoers.d/zse-setup" -Root
try {
  InWsl "bash ~/zse-avatar/scripts/setup.sh"
  # the launchers' update.sh then installs only what changes after this commit
  InWsl "bash ~/zse-avatar/scripts/update.sh --mark-installed >/dev/null"
} catch {
  Fail "instalacja w Ubuntu nie powiodla sie: $($_.Exception.Message). Komunikat bledu jest wyzej."
} finally {
  & wsl.exe -d $Distro -u root --exec rm -f /etc/sudoers.d/zse-setup
}
Ok "instalacja zakonczona"

# 5. Skroty na Pulpicie
Step "Skroty na Pulpicie"
$src = (& wsl.exe -d $Distro --exec bash -lc "wslpath -w ~/zse-avatar/windows").Trim()
$desk = [Environment]::GetFolderPath("Desktop")
# small stubs that never change: they run windows\zse-launcher.cmd from the repo (update + start), replacing old full copies
foreach ($f in "Uruchom-awatara.cmd", "Uruchom-pokaz.cmd") {
  $t = (Get-Content (Join-Path $src $f) -Raw) -replace "`r?`n", "`r`n"
  [IO.File]::WriteAllText((Join-Path $desk $f), $t, [Text.Encoding]::ASCII)
  Ok "$desk\$f"
}

# 6. Uruchomienie
Write-Host ""
Write-Host "Gotowe." -ForegroundColor Green
Write-Host "  Uruchom-awatara.cmd - awatar w zwyklym oknie przegladarki"
Write-Host "  Uruchom-pokaz.cmd   - tryb pokazowy na pelnym ekranie (Alt+F4 zamyka)"
Write-Host "  Kazde uruchomienie najpierw pobiera aktualizacje z GitHuba (bez internetu startuje bez niej)."
if (-not $BezUruchomienia) {
  Step "Uruchamiam awatara (pierwszy start ok. 1-2 min, otworzy sie przegladarka)"
  Start-Process (Join-Path $desk "Uruchom-awatara.cmd")
}
