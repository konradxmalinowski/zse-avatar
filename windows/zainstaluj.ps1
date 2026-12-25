# Installs the newest ZSE Avatar without administrator rights:
#   powershell -ExecutionPolicy Bypass -c "irm https://raw.githubusercontent.com/konradxmalinowski/zse-avatar/main/windows/zainstaluj.ps1 | iex"
# Downloads the installer from GitHub Releases, checks its SHA-256 and starts it.
& {
  $ErrorActionPreference = 'Stop'
  $ProgressPreference = 'SilentlyContinue'
  [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
  $repo = 'konradxmalinowski/zse-avatar'
  try {
    $all = Invoke-RestMethod "https://api.github.com/repos/$repo/releases?per_page=30" -UseBasicParsing
    $rel = $all | Where-Object { -not $_.draft -and -not $_.prerelease -and $_.tag_name -match '^v\d' -and
                                 ($_.assets.name -match '-setup\.exe$') } | Select-Object -First 1
    if (-not $rel) { throw 'Nie ma jeszcze wydania z instalatorem.' }
    $exe = $rel.assets | Where-Object { $_.name -match '-setup\.exe$' } | Select-Object -First 1
    $sums = $rel.assets | Where-Object { $_.name -eq 'SHA256SUMS' }
    if (-not $sums) { throw 'Wydanie nie ma sum kontrolnych.' }
    $dir = Join-Path $env:TEMP 'zse-avatar'
    New-Item -ItemType Directory -Force $dir | Out-Null
    $file = Join-Path $dir $exe.name
    Write-Host "Pobieram $($exe.name) ($([math]::Round($exe.size / 1MB)) MB)"
    Invoke-WebRequest $exe.browser_download_url -OutFile $file -UseBasicParsing
    Invoke-WebRequest $sums.browser_download_url -OutFile "$dir\SHA256SUMS" -UseBasicParsing
    $line = Get-Content "$dir\SHA256SUMS" | Where-Object { $_ -match ([regex]::Escape($exe.name) + '$') } | Select-Object -First 1
    if (-not $line) { throw 'Brak sumy kontrolnej instalatora.' }
    if ((Get-FileHash $file -Algorithm SHA256).Hash -ne ($line -split '\s+')[0]) { Remove-Item $file; throw 'Zla suma kontrolna, sprobuj jeszcze raz.' }
    Start-Process $file
  } catch {
    Write-Host "Nie udalo sie zainstalowac: $($_.Exception.Message)" -ForegroundColor Red
    Write-Host "Instalator mozna pobrac recznie: https://github.com/$repo/releases"
  }
}
