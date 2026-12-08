# Désinstalle Padrs. Vos réglages (%APPDATA%\Padrs) sont conservés, sauf avec -SupprimerReglages.
# Usage : powershell -ExecutionPolicy Bypass -File uninstall.ps1 [-SupprimerReglages]
param([switch]$SupprimerReglages)
$dest = Join-Path $env:LOCALAPPDATA 'Programs\Padrs'

Get-Process padrs -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Milliseconds 500
Remove-Item (Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\Padrs.lnk') -ErrorAction SilentlyContinue
Remove-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name 'Padrs' -ErrorAction SilentlyContinue

# La règle de pare-feu demande les droits d'administrateur ; on n'enlève que celle de l'exécutable installé.
$exe = Join-Path $dest 'padrs.exe'
$rules = netsh advfirewall firewall show rule name=Padrs verbose | Out-String
if ($rules -match [regex]::Escape($exe)) {
  Start-Process netsh -Verb RunAs -WindowStyle Hidden -Wait -ArgumentList "advfirewall firewall delete rule name=Padrs program=`"$exe`""
}

if ($SupprimerReglages) { Remove-Item -Recurse -Force (Join-Path $env:APPDATA 'Padrs') -ErrorAction SilentlyContinue }
# Le dossier contient ce script : on le supprime en différé.
Start-Process powershell -WindowStyle Hidden -ArgumentList "-NoProfile -Command Start-Sleep 2; Remove-Item -Recurse -Force '$dest'"
Write-Host 'Padrs est désinstallé.'
