# Full life cycle of the installer. For disposable machines only: it installs, upgrades, removes and reinstalls NEXUS.
param([Parameter(Mandatory)][string]$Msi)
$ErrorActionPreference = 'Stop'
if (-not $env:CI) { throw 'This script removes NEXUS. It runs only on CI machines.' }
$Msi = (Resolve-Path $Msi).Path
$dir = "$env:LOCALAPPDATA\Programs\NEXUS Command Center"; $exe = "$dir\NEXUS.exe"; $data = "$env:LOCALAPPDATA\com.emmynshuti.nexus.commandcenter"
$menu = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\NEXUS Command Center\NEXUS.lnk"; $desk = [Environment]::GetFolderPath('Desktop')
$script:n = 0
function Check($what, $ok) { if (-not $ok) { throw "FAILED: $what" }; $script:n++; "ok  $what" }
function Msiexec($arguments) { $p = Start-Process msiexec -ArgumentList $arguments -Wait -PassThru; $p.ExitCode }
function Listed { @(Get-ChildItem HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall, HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall -ErrorAction SilentlyContinue | Get-ItemProperty | Where-Object { $_.DisplayName -eq 'NEXUS' -and $_.Publisher -eq 'emmynshuti1' }) }
function Launch { $p = Start-Process $exe -PassThru; for ($i = 0; $i -lt 60 -and -not (Test-Path "$data\nexus.db"); $i++) { Start-Sleep 1 }; Start-Sleep 6; $p.Refresh(); $alive = -not $p.HasExited; if ($alive) { Stop-Process -Id $p.Id -Force; Start-Sleep 3 }; $alive }

# another application called NEXUS, with the names it would really use
New-Item -ItemType Directory -Force "$env:LOCALAPPDATA\Programs\NEXUS", "$env:LOCALAPPDATA\NEXUS" | Out-Null
'other' | Set-Content "$env:LOCALAPPDATA\Programs\NEXUS\NEXUS.exe"; 'other' | Set-Content "$env:LOCALAPPDATA\NEXUS\nexus.db"; 'other' | Set-Content "$desk\NEXUS.lnk"
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
if (-not (Test-Path $run)) { New-Item $run -Force | Out-Null }
Set-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Run NEXUS 'other'

Check 'installs silently' ((Msiexec "/i `"$Msi`" /qn") -eq 0)
Check 'program is present' (Test-Path $exe)
Check 'Start menu entry' (Test-Path $menu)
Check 'desktop shortcut beside the other one' (@(Get-ChildItem $desk -Filter 'NEXUS*.lnk').Count -eq 2)
Check 'listed once in Installed apps' (@(Listed).Count -eq 1)
Check 'starts and creates its data' (Launch)
Set-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Run 'NEXUS Command Center' 'x'
$before = (Get-Item "$data\nexus.db").CreationTimeUtc
Get-ChildItem $desk -Filter "NEXUS$([char]0xA0).lnk" | Remove-Item
Check 'upgrades in place' ((Msiexec "/i `"$Msi`" /qn") -eq 0)
Check 'still listed once' (@(Listed).Count -eq 1)
Check 'a removed desktop shortcut stays removed' (@(Get-ChildItem $desk -Filter 'NEXUS*.lnk').Count -eq 1)
Check 'data survives the upgrade' ((Get-Item "$data\nexus.db").CreationTimeUtc -eq $before)
Check 'the start entry survives the upgrade' ((Get-ItemProperty $run).'NEXUS Command Center' -eq 'x')
Check 'starts after the upgrade' (Launch)
Check 'uninstalls' ((Msiexec "/x $(@(Listed)[0].PSChildName) /qn") -eq 0)
Check 'program and shortcuts are gone' (-not (Test-Path $dir) -and -not (Test-Path (Split-Path $menu)) -and @(Listed).Count -eq 0)
Check 'start entry of NEXUS is gone' (-not (Get-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Run).'NEXUS Command Center')
Check 'data is kept' (Test-Path "$data\nexus.db")
Check 'reinstalls and starts' ((Msiexec "/i `"$Msi`" /qn") -eq 0 -and (Launch))
Check 'uninstalls again' ((Msiexec "/x $(@(Listed)[0].PSChildName) /qn") -eq 0)
Check 'the other application is untouched' ((Get-Content "$env:LOCALAPPDATA\Programs\NEXUS\NEXUS.exe") -eq 'other' -and (Get-Content "$env:LOCALAPPDATA\NEXUS\nexus.db") -eq 'other' -and (Get-Content "$desk\NEXUS.lnk") -eq 'other' -and (Get-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Run).NEXUS -eq 'other')
"$script:n installer checks passed"
