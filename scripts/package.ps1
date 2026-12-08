# Construit padrs.exe en mode release et prépare dist\padrs-win64.zip (exécutable + scripts d'installation).
# Usage : powershell -ExecutionPolicy Bypass -File scripts\package.ps1
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

cargo build --release -p padrs-app
if ($LASTEXITCODE -ne 0) { throw "la compilation a échoué" }

$dist = Join-Path $root 'dist\padrs-win64'
Remove-Item -Recurse -Force (Join-Path $root 'dist') -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $dist | Out-Null
Copy-Item (Join-Path $root 'target\release\padrs.exe') $dist
Copy-Item (Join-Path $root 'scripts\install.ps1') $dist
Copy-Item (Join-Path $root 'scripts\uninstall.ps1') $dist
Copy-Item (Join-Path $root 'README.md') $dist
Copy-Item (Join-Path $root 'LICENSE') $dist
Copy-Item (Join-Path $root 'client\icons\LICENSE-tabler.txt') (Join-Path $dist 'LICENSE-tabler-icons.txt')

$zip = Join-Path $root 'dist\padrs-win64.zip'
Compress-Archive -Path "$dist\*" -DestinationPath $zip -Force
$size = [math]::Round((Get-Item (Join-Path $dist 'padrs.exe')).Length / 1MB, 1)
Write-Host "OK : $zip (padrs.exe = $size Mo)"
