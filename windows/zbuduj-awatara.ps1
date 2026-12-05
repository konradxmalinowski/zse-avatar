# Wirtualny ambasador ZSE: budowa i wlaczenie awatara-androida "Konrad" jednym poleceniem.
# Wymaga laptopa z zainstalowanym awatarem (windows/zainstaluj.ps1).
#
# Uzycie (PowerShell):
#   powershell -ExecutionPolicy Bypass -c "irm https://raw.githubusercontent.com/konradxmalinowski/zse-avatar/main/windows/zbuduj-awatara.ps1 | iex"
# Powrot do poprzedniej twarzy (zse_kuba3):
#   powershell -ExecutionPolicy Bypass -c "& ([scriptblock]::Create((irm https://raw.githubusercontent.com/konradxmalinowski/zse-avatar/main/windows/zbuduj-awatara.ps1))) -Przywroc"
# albo dwuklik na windows\Zbuduj-awatara.cmd (powrot: Zbuduj-awatara.cmd -Przywroc).
#
# Wybor awatara trafia do ~/zse-avatar/local.env (poza gitem), wiec dotyczy tylko tego laptopa i przetrwa aktualizacje.
param([switch]$Przywroc)

# "Continue": in PowerShell 5.1 "Stop" turns any stderr line of wsl.exe into a fatal error.
$ErrorActionPreference = "Continue"
$Distro = "Ubuntu"
$NewAvatar = "zse_android1"
$OldAvatar = "zse_kuba3"
$Log = "~/zse-avatar/zbuduj-awatara.log"
$env:WSL_UTF8 = "1"
try { [Console]::OutputEncoding = [Text.Encoding]::UTF8 } catch { }

function Step($t) { Write-Host ""; Write-Host "==> $t" -ForegroundColor Cyan }
function Ok($t)   { Write-Host "    $t" -ForegroundColor Green }
function Warn($t) { Write-Host "    $t" -ForegroundColor Yellow }
function Fail($t) { Write-Host ""; Write-Host "BLAD: $t" -ForegroundColor Red; Read-Host "Nacisnij Enter, aby zamknac"; exit 1 }
function HasDistro { $l = & wsl.exe -l -q; return ($LASTEXITCODE -eq 0) -and (($l | ForEach-Object { $_.Trim([char]0, ' ') }) -contains $Distro) }

# Short commands: output captured for parsing.
function WslOut([string]$cmd) { return @(& wsl.exe -d $Distro --exec bash -lc $cmd) }

# Long steps: separate process on the same console, so progress bars show live; the log keeps the output for errors.
function WslRun([string]$cmd) {
  $p = Start-Process wsl.exe -ArgumentList "-d $Distro --exec bash -lc `"$cmd`"" -NoNewWindow -Wait -PassThru
  return $p.ExitCode
}

# $envs: e.g. "FORCE=1 " for a rebuild.
function BuildAvatarCmd([string]$a, [string]$envs = "") {
  return 'cd ~/zse-avatar && ' + $envs + 'bash scripts/build-avatar.sh ' + $a + ' 2>&1 | tee ' + $Log + '; exit ${PIPESTATUS[0]}'
}

function ParseStatus([string[]]$lines) {
  $h = @{ ZSE_LP_READY = "0"; ZSE_PORTRAITS = "0"; ZSE_AVATAR_BUILT = "" }
  foreach ($l in $lines) { if ("$l" -match '^(ZSE_[A-Z_]+)=(.*)$') { $h[$Matches[1]] = $Matches[2].Trim() } }
  return $h
}

function ParseSeeds([string[]]$names) {
  $s = @()
  foreach ($n in $names) { if ("$n".Trim() -match '^portrait_(\d+)\.png$') { $s += [int]$Matches[1] } }
  return ,@($s | Sort-Object -Unique)
}

# Accepts "1003", "portrait_1003" or "portrait_1003.png"; returns the seed or $null.
function ParseSeedChoice([string]$a) {
  if ("$a".Trim() -match '^(portrait_)?(\d+)(\.png)?$') { return [int]$Matches[2] }
  return $null
}

function NextSeed($seeds) {
  if (@($seeds).Count -eq 0) { return 1000 }
  return ([int](@($seeds) | Measure-Object -Maximum).Maximum) + 1
}

# Replaces KEY in local.env and keeps the other lines (bash runs it; the value is checked, so no quoting is needed).
function LocalEnvCmd([string]$key, [string]$value) {
  if ($key -notmatch '^[A-Z_]+$' -or $value -notmatch '^[A-Za-z0-9_.-]+$') { throw "niepoprawne ustawienie $key=$value" }
  return "cd ~/zse-avatar && touch local.env && { grep -v ^$key= local.env || true; } > local.env.tmp && echo $key=$value >> local.env.tmp && mv local.env.tmp local.env"
}

function LastLines { WslOut "tail -n 15 $Log 2>/dev/null" | ForEach-Object { Write-Host "    $_" } }

function Activate([string]$id) {
  Step "Wlaczam awatara $id"
  WslOut (LocalEnvCmd "AVATAR_ID" $id) | Out-Null
  if ($LASTEXITCODE -ne 0) { Fail "nie udalo sie zapisac ~/zse-avatar/local.env" }
  Ok "zapisano AVATAR_ID=$id w ~/zse-avatar/local.env (tylko ten laptop)"
  WslRun "if grep -qs -- --stop ~/zse-avatar/start.sh; then bash ~/zse-avatar/start.sh --stop; fi" | Out-Null
  $stub = Join-Path ([Environment]::GetFolderPath("Desktop")) "Uruchom-awatara.cmd"
  if (-not (Test-Path $stub)) {
    $win = (WslOut "wslpath -w ~/zse-avatar/windows" | Select-Object -Last 1)
    $stub = Join-Path "$win".Trim() "Uruchom-awatara.cmd"
  }
  if (Test-Path $stub) {
    Ok "uruchamiam awatara ($stub), otworzy sie przegladarka"
    Start-Process $stub
  } else {
    Warn "nie znalazlem Uruchom-awatara.cmd, uruchom awatara skrotem z Pulpitu"
  }
}

function Done {
  Read-Host "Nacisnij Enter, aby zamknac"
  exit 0
}

Write-Host "Wirtualny ambasador ZSE - awatar android Konrad" -ForegroundColor White

# 1. Laptop przygotowany instalatorem?
Step "Sprawdzam laptopa"
if (-not (Test-Path (Join-Path $env:WINDIR "System32\nvidia-smi.exe"))) {
  Fail "brak sterownika NVIDIA. Zainstaluj go i uruchom najpierw instalator zainstaluj.ps1 (README, Szybki start)."
}
if (-not (HasDistro)) { Fail "brak Ubuntu w WSL. Uruchom najpierw instalator zainstaluj.ps1 (README, Szybki start)." }
WslOut "test -d ~/zse-avatar/.git" | Out-Null
if ($LASTEXITCODE -ne 0) { Fail "brak projektu ~/zse-avatar w Ubuntu. Uruchom najpierw instalator zainstaluj.ps1 (README, Szybki start)." }
Ok "NVIDIA, Ubuntu i projekt sa na miejscu"

if ($Przywroc) {
  Activate $OldAvatar
  Write-Host ""
  Write-Host "Wrocila poprzednia twarz ($OldAvatar). Androida wlaczysz ponownie tym samym poleceniem bez -Przywroc." -ForegroundColor Green
  Done
}

Warn "Pierwsza budowa trwa dlugo: instalacja LivePortrait pobiera duze pliki, potem generowanie portretow i animacji."
Warn "Okno moze dlugo nie zmieniac zawartosci, nie zamykaj go. Serwer awatara zostanie na ten czas zatrzymany."

# 2. Najnowsza wersja projektu (w tym scripts/build-avatar.sh)
Step "Aktualizacja projektu"
$rc = WslRun "bash ~/zse-avatar/scripts/update.sh --sync-only"
if ($rc -eq 11) { Warn "brak internetu, uzywam wersji, ktora jest na laptopie" }
elseif ($rc -ne 0) { Warn "aktualizacja nie powiodla sie (kod $rc), uzywam wersji, ktora jest na laptopie" }
WslOut "test -f ~/zse-avatar/scripts/build-avatar.sh" | Out-Null
if ($LASTEXITCODE -ne 0) { Fail "w projekcie brak scripts/build-avatar.sh. Polacz laptopa z internetem i uruchom polecenie ponownie." }

# 3. LivePortrait
Step "Sprawdzam narzedzia do budowy awatara"
$st = ParseStatus (WslOut "cd ~/zse-avatar && bash scripts/build-avatar.sh status 2>/dev/null")
if ($st.ZSE_LP_READY -ne "1") {
  Step "Instalacja LivePortrait (jednorazowo)"
  $rc = WslRun (BuildAvatarCmd "setup")
  if ($rc -ne 0) {
    Write-Host ""
    LastLines
    if ($rc -eq 4) { Fail "instalacja LivePortrait nie dziala (kod 4). Ostatnie linie sa wyzej, pelny log: $Log" }
    Fail "instalacja LivePortrait nie powiodla sie (kod $rc). Ostatnie linie sa wyzej, pelny log: $Log"
  }
  $st = ParseStatus (WslOut "cd ~/zse-avatar && bash scripts/build-avatar.sh status 2>/dev/null")
}
Ok "LivePortrait gotowy"

# 4. Juz zbudowany?
if ($st.ZSE_AVATAR_BUILT) {
  $a = Read-Host "Awatar $($st.ZSE_AVATAR_BUILT) jest juz zbudowany. Enter = wlacz go, n = zbuduj od nowa"
  if ("$a".Trim() -eq "") {
    Activate $st.ZSE_AVATAR_BUILT
    Write-Host ""
    Write-Host "Powrot do poprzedniej twarzy: to samo polecenie z -Przywroc (README, Android jednym poleceniem)." -ForegroundColor Green
    Done
  }
}

# 5. Portrety i wybor
$dirShown = $false
$built = $false
while (-not $built) {
  # only this avatar's portraits (avatar_src/ also holds the old human ones, see build-avatar.sh)
  $seeds = ParseSeeds (WslOut "ls ~/zse-avatar/avatar_src/portraits_$NewAvatar 2>/dev/null")
  if ($seeds.Count -eq 0) {
    Step "Generuje 8 portretow"
    $rc = WslRun (BuildAvatarCmd "portraits 8 1000")
    if ($rc -ne 0) { LastLines; Fail "generowanie portretow nie powiodlo sie (kod $rc), log: $Log" }
    $dirShown = $false
    continue
  }
  if (-not $dirShown) {
    $dir = WslOut "grep -a ^ZSE_PORTRAITS_DIR= $Log 2>/dev/null | tail -n 1 | cut -d= -f2-" | Select-Object -Last 1
    if (-not "$dir".Trim()) { $dir = WslOut "wslpath -w ~/zse-avatar/avatar_src/portraits_$NewAvatar" | Select-Object -Last 1 }
    Start-Process explorer.exe "$dir".Trim()
    $dirShown = $true
  }
  Write-Host ""
  Write-Host "Portrety (otworzylem folder): $($seeds -join ', ')"
  $a = Read-Host "Numer portretu (np. $($seeds[0])), Enter = wybor automatyczny, wiecej = 8 nowych"
  $a = "$a".Trim()
  if ($a -eq "wiecej") {
    $next = NextSeed $seeds
    Step "Generuje 8 kolejnych portretow ($next-$($next + 7))"
    $rc = WslRun (BuildAvatarCmd "portraits 8 $next")
    if ($rc -ne 0) { LastLines; Warn "generowanie portretow nie powiodlo sie (kod $rc), log: $Log" }
    $dirShown = $false
    continue
  }
  if ($a -eq "") {
    $target = "auto"
  } else {
    $seed = ParseSeedChoice $a
    if ($null -eq $seed -or -not ($seeds -contains $seed)) { Warn "nie ma portretu '$a'"; continue }
    $target = "avatar_src/portraits_$NewAvatar/portrait_$seed.png"
  }

  Step "Buduje awatara z: $target"
  # FORCE=1: a complete avatar is only rebuilt on request (above); anything else in its folder is a crashed attempt.
  $rc = WslRun (BuildAvatarCmd "build $target" "FORCE=1 ")
  if ($rc -eq 0) { $built = $true; break }
  Write-Host ""
  LastLines
  if ($rc -eq 3) {
    if ($target -eq "auto") { Warn "w zadnym portrecie nie wykryto twarzy. Wybierz numer albo wpisz wiecej." }
    else { Warn "w tym portrecie nie wykryto twarzy. Wybierz inny." }
    continue
  }
  if ($rc -eq 4) { Fail "narzedzia do budowy awatara nie dzialaja (kod 4). Ostatnie linie sa wyzej, pelny log: $Log" }
  Fail "budowa awatara nie powiodla sie (kod $rc). Ostatnie linie sa wyzej, pelny log: $Log"
}

# 6. Wlaczenie
$st = ParseStatus (WslOut "cd ~/zse-avatar && bash scripts/build-avatar.sh status 2>/dev/null")
$id = if ($st.ZSE_AVATAR_BUILT) { $st.ZSE_AVATAR_BUILT } else { $NewAvatar }
Activate $id
Write-Host ""
Write-Host "Gotowe: awatar $id jest wlaczony na tym laptopie (wpis w ~/zse-avatar/local.env, poza gitem)." -ForegroundColor Green
Write-Host "Powrot do poprzedniej twarzy: to samo polecenie z -Przywroc albo w local.env AVATAR_ID=$OldAvatar."
Done
