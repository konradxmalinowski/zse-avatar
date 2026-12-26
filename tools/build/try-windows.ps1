# Installs ZSE Avatar on a clean Windows, talks to it, kills it, upgrades and removes it.
$ErrorActionPreference = 'Stop'
New-Item -ItemType Directory -Force result | Out-Null
function Ok($t) { Write-Host "OK  $t" }
# Not Start-Process -Wait: that would also wait for the application started after an update.
function Run($exe, [string[]]$a, $s = 240) {
  $p = Start-Process $exe -ArgumentList $a -PassThru
  if (-not $p.WaitForExit($s * 1000)) { $p.Kill(); throw "$exe nie skonczyl w $s s" }
}
function Need($c, $t) { if (-not $c) { throw $t } }
$setup = (Get-ChildItem in\*-setup.exe)[0].FullName
$app = "$env:LOCALAPPDATA\ZSE Avatar"

Run $setup '/S'
foreach ($f in 'zse-avatar.exe', 'zse-worker.exe', 'onnxruntime.dll', 'DirectML.dll', 'catalog.json', 'characters\android\motion.zsepack', 'uninstall.exe') {
  Need (Test-Path "$app\$f") "brak $f"
}
Ok "zainstalowany bez uprawnien administratora: $app"
$desk = Join-Path ([Environment]::GetFolderPath('Desktop')) 'ZSE Avatar.lnk'
Need (Test-Path $desk) 'brak skrotu na pulpicie'
Ok 'skrot na pulpicie'

$env:ZSE_DATA_DIR = "$PWD\data"
$env:ZSE_WORKER = "$app\zse-worker.exe"; $env:ZSE_RESOURCES = $app; $env:ZSE_ORT_LIB = "$app\onnxruntime.dll"
$tool = (Resolve-Path tool\zse-tool.exe).Path
& $tool hw; Need ($LASTEXITCODE -eq 0) 'hw'
& $tool install asr-parakeet vad-silero voice-mc-speech runtime-llm; Need ($LASTEXITCODE -eq 0) 'install'
& $tool talk 'Jakie kierunki mogę wybrać?' 'Czy jest internat?' 'Kim był Stanisław Staszic?'; Need ($LASTEXITCODE -eq 0) 'talk'
Ok 'rozmowa glosowa'
Remove-Item Env:ZSE_WORKER, Env:ZSE_RESOURCES, Env:ZSE_ORT_LIB

function Shot($name) {
  Add-Type -AssemblyName System.Windows.Forms, System.Drawing
  $b = [Windows.Forms.Screen]::PrimaryScreen.Bounds
  $i = New-Object Drawing.Bitmap $b.Width, $b.Height
  [Drawing.Graphics]::FromImage($i).CopyFromScreen(0, 0, 0, 0, $i.Size)
  $i.Save("$PWD\result\$name.png")
}
$log = "$env:ZSE_DATA_DIR\logs\zse-avatar.log"
# The first start prepares WebView2 and can take long on a cold machine; the log is the first thing the application makes.
$from = Get-Date
Start-Process "$app\zse-avatar.exe"
for ($n = 0; $n -lt 90 -and -not (Test-Path $log); $n++) { Start-Sleep 1 }
if (-not (Test-Path $log)) { Shot 'first-run'; throw 'program nie wystartowal w 90 s' }
Write-Host "pierwszy start: $([int]((Get-Date) - $from).TotalSeconds) s"
Start-Sleep 8; Shot 'first-run'
Need (Get-Process zse-avatar -ErrorAction SilentlyContinue) 'okno sie zamknelo'
Ok 'okno dziala (pierwsze uruchomienie)'
Stop-Process -Name zse-avatar -Force; Start-Sleep 2

[IO.File]::WriteAllText("$env:ZSE_DATA_DIR\data\settings.json", '{"version":1,"setup_done":true,"llm":"none","check_updates":false,"volume":0.35}')
Clear-Content $log
Start-Process "$app\zse-avatar.exe"
for ($n = 0; $n -lt 90; $n++) { $t = Get-Content $log -Raw -ErrorAction SilentlyContinue; if ($t -match 'asr: gotowy' -and $t -match 'face: gotowy') { break }; Start-Sleep 1 }
Start-Sleep 5; Shot 'talk'
Copy-Item $log result\app.log
Need (@(Get-Process zse-worker -ErrorAction SilentlyContinue).Count -eq 4) 'nie dzialaja cztery procesy'
Ok 'rozmowa uruchomiona, cztery procesy'
Stop-Process -Name zse-avatar -Force; Start-Sleep 3
Need (-not (Get-Process zse-worker -ErrorAction SilentlyContinue)) 'procesy zostaly po awarii'
Ok 'po zabiciu programu nic nie zostaje'

# The same way an update runs: silent, over the running version, then start again.
Start-Process "$app\zse-avatar.exe"; Start-Sleep 6
Run $setup '/S', '/R'; Start-Sleep 8
Need (Get-Process zse-avatar -ErrorAction SilentlyContinue) 'po aktualizacji program nie wstal'
Need ((Get-Content "$env:ZSE_DATA_DIR\data\settings.json" -Raw) -match '0\.35') 'ustawienia zginely'
Need (Test-Path "$env:ZSE_DATA_DIR\models\asr-parakeet\installed.json") 'modele zginely'
Ok 'aktualizacja na dzialajacym programie zachowuje dane i uruchamia go ponownie'
Stop-Process -Name zse-avatar -Force; Start-Sleep 2

# These machines have no graphics card. A user who asks for live rendering here must still get a moving face.
[IO.File]::WriteAllText("$env:ZSE_DATA_DIR\data\settings.json", '{"version":1,"setup_done":true,"llm":"none","check_updates":false,"face_mode":"live"}')
Clear-Content $log
Start-Process "$app\zse-avatar.exe"
for ($n = 0; $n -lt 60 -and "$(Get-Content $log -Raw -ErrorAction SilentlyContinue)" -notmatch 'face: gotowy: motion-pack'; $n++) { Start-Sleep 1 }
Copy-Item $log result\live.log
Need ("$(Get-Content $log -Raw)" -match 'face: gotowy: motion-pack') 'brak twarzy bez karty graficznej'
Ok 'bez karty graficznej twarz pochodzi z paczki ruchu'
Stop-Process -Name zse-avatar -Force; Start-Sleep 2

# The live renderer itself: is DirectML available, and what does it say? Only reported, a software adapter may be refused.
$env:ZSE_RESOURCES = $app
& $tool install face-live; Need ($LASTEXITCODE -eq 0) 'face-live'
$i = New-Object Diagnostics.ProcessStartInfo "$app\zse-worker.exe"
$i.Arguments = "face --mode live --device directml --model `"$env:ZSE_DATA_DIR\models\face-live`" --character `"$app\characters\android`" --motion `"$app\motion.json`""
$i.UseShellExecute = $false; $i.RedirectStandardInput = $true; $i.RedirectStandardOutput = $true; $i.RedirectStandardError = $true
$i.EnvironmentVariables['ZSE_ORT_LIB'] = "$app\onnxruntime.dll"
$p = [Diagnostics.Process]::Start($i)
$err = $p.StandardError.ReadToEndAsync()
$buf = New-Object byte[] 600
$read = $p.StandardOutput.BaseStream.ReadAsync($buf, 0, 600)
$null = $read.Wait(120000)
Start-Sleep 5; if (-not $p.HasExited) { $p.Kill() }
Write-Host 'Render na zywo przez DirectML:' (([Text.Encoding]::UTF8.GetString($buf)) -replace '[^\x20-\x7e]', '')
Write-Host ($err.Result -split "`n" | Select-Object -Last 5)

Run "$app\uninstall.exe" '/S'; Start-Sleep 6
Need (-not (Test-Path "$app\zse-avatar.exe")) 'program nie zostal usuniety'
Need (-not (Test-Path $desk)) 'skrot nie zostal usuniety'
Need (Test-Path "$env:ZSE_DATA_DIR\data\settings.json") 'ciche odinstalowanie nie moze usuwac danych'
Ok 'odinstalowany'
