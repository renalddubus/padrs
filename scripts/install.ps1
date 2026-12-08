# Installe Padrs pour l'utilisateur courant (sans droits d'administrateur) :
# copie dans %LOCALAPPDATA%\Programs\Padrs, raccourci dans le menu Démarrer, puis lance Padrs.
# Usage : powershell -ExecutionPolicy Bypass -File install.ps1
$ErrorActionPreference = 'Stop'
$src = Join-Path $PSScriptRoot 'padrs.exe'
if (-not (Test-Path $src)) { throw "padrs.exe introuvable à côté du script" }

$dest = Join-Path $env:LOCALAPPDATA 'Programs\Padrs'
Get-Process padrs -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq (Join-Path $dest 'padrs.exe') } | Stop-Process -Force
New-Item -ItemType Directory -Force $dest | Out-Null
Copy-Item $src $dest -Force
Copy-Item (Join-Path $PSScriptRoot 'uninstall.ps1') $dest -Force -ErrorAction SilentlyContinue

$lnkPath = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\Padrs.lnk'
$ws = New-Object -ComObject WScript.Shell
$lnk = $ws.CreateShortcut($lnkPath)
$lnk.TargetPath = Join-Path $dest 'padrs.exe'
$lnk.WorkingDirectory = $dest
$lnk.Description = 'Padrs : macropad pour tablette'
$lnk.Save()

Start-Process (Join-Path $dest 'padrs.exe')
Write-Host "Padrs est installé dans $dest et démarré."
Write-Host "Cliquez sur l'icône de la zone de notification : le code d'appairage s'y affiche."
Write-Host "Option « Démarrer avec Windows » et règle de pare-feu : dans ce même menu."
