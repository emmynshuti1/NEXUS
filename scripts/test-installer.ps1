# Full life cycle of the installer. For disposable machines only: it installs, upgrades, removes and reinstalls NEXUS.
param([Parameter(Mandatory)][string]$Msi, [string]$Older)
$ErrorActionPreference = 'Stop'
if (-not $env:CI) { throw 'This script removes NEXUS. It runs only on CI machines.' }
$Msi = (Resolve-Path $Msi).Path
$dir = "$env:LOCALAPPDATA\Programs\NEXUS Command Center"; $exe = "$dir\NEXUS.exe"; $data = "$env:LOCALAPPDATA\com.emmynshuti.nexus.commandcenter"
$menu = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\NEXUS Command Center\NEXUS.lnk"; $desk = [Environment]::GetFolderPath('Desktop')
$script:n = 0
function Check($what, $ok) { if (-not $ok) { throw "FAILED: $what" }; $script:n++; "ok  $what" }
function Msiexec($arguments) { $p = Start-Process msiexec -ArgumentList $arguments -Wait -PassThru; $p.ExitCode }
function Listed { @(Get-ChildItem HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall, HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall -ErrorAction SilentlyContinue | Get-ItemProperty | Where-Object { $_.DisplayName -eq 'NEXUS' -and $_.Publisher -eq 'emmynshuti1' }) }
function Listener { @(Get-CimInstance Win32_Process -Filter "Name='NEXUS.exe'" | Where-Object { $_.CommandLine -like '*--shortcuts*' }) }
function App { @(Get-CimInstance Win32_Process -Filter "Name='NEXUS.exe'" | Where-Object { $_.CommandLine -notlike '*--shortcuts*' }) }
function Wait($seconds, $test) { for ($i = 0; $i -lt $seconds * 2; $i++) { if (& $test) { return $true }; Start-Sleep -Milliseconds 500 }; $false }
Add-Type -Namespace T -Name Keys -MemberDefinition '[DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, System.UIntPtr e);'
function Press([byte[]]$keys) { foreach ($k in $keys) { [T.Keys]::keybd_event($k, 0, 0, [UIntPtr]::Zero) }; Start-Sleep -Milliseconds 80; [array]::Reverse($keys); foreach ($k in $keys) { [T.Keys]::keybd_event($k, 0, 2, [UIntPtr]::Zero) } }
function Launch { $p = Start-Process $exe -PassThru; for ($i = 0; $i -lt 60 -and -not (Test-Path "$data\nexus.db"); $i++) { Start-Sleep 1 }; Start-Sleep 6; $p.Refresh(); $alive = -not $p.HasExited; if ($alive) { Stop-Process -Id $p.Id -Force; Start-Sleep 3 }; $alive }

# another application called NEXUS, with the names it would really use
New-Item -ItemType Directory -Force "$env:LOCALAPPDATA\Programs\NEXUS", "$env:LOCALAPPDATA\NEXUS" | Out-Null
'other' | Set-Content "$env:LOCALAPPDATA\Programs\NEXUS\NEXUS.exe"; 'other' | Set-Content "$env:LOCALAPPDATA\NEXUS\nexus.db"; 'other' | Set-Content "$desk\NEXUS.lnk"
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
if (-not (Test-Path $run)) { New-Item $run -Force | Out-Null }
Set-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Run NEXUS 'other'

if ($Older) {
  $Older = (Resolve-Path $Older).Path
  Check 'the earlier version installs' ((Msiexec "/i `"$Older`" /qn") -eq 0)
  Check 'the earlier version starts' (Launch)
}
Check 'installs silently' ((Msiexec "/i `"$Msi`" /qn") -eq 0)
Check 'program is present' (Test-Path $exe)
Check 'Start menu entry' (Test-Path $menu)
Check 'desktop shortcut beside the other one' (@(Get-ChildItem $desk -Filter 'NEXUS*.lnk').Count -eq 2)
Check 'listed once in Installed apps' (@(Listed).Count -eq 1)
Check 'starts and creates its data' (Launch)
# the global shortcuts work while NEXUS is closed
Check 'the shortcut helper starts with Windows' ((Get-ItemProperty $run).'NEXUS Command Center Shortcuts' -like '*NEXUS.exe" --shortcuts')
Check 'the shortcut helper outlives the application' (@(Listener).Count -eq 1 -and @(App).Count -eq 0)
"     helper memory: {0:N1} MB" -f ((Get-Process -Id @(Listener)[0].ProcessId).PrivateMemorySize64 / 1MB)
$shots = Join-Path ([Environment]::GetFolderPath('MyPictures')) 'NEXUS'
function Shots { @(Get-ChildItem $shots -Filter 'Screenshot*.png' -ErrorAction SilentlyContinue).Count }
$had = Shots
Press 0x11, 0x12, 0x53
Check 'Ctrl+Alt+S saves a screenshot while NEXUS is closed' ((Wait 15 { (Shots) -eq $had + 1 }) -and @(App).Count -eq 0)
Press 0x11, 0x12, 0x58
Start-Sleep 3
Check 'silencing the voice does not start NEXUS' (@(App).Count -eq 0)
Press 0x11, 0x12, 0x4B
Check 'Ctrl+Alt+K starts NEXUS for a note' (Wait 30 { @((App) | Where-Object { $_.CommandLine -like '*--do=quickNote*' }).Count -ge 1 })
Start-Sleep 6; & $exe --stop | Out-Null; Start-Sleep 2
Check 'starts after that' (Launch)
Press 0x12, 0x4E
Check 'Alt+N starts NEXUS' (Wait 30 { @(App).Count -ge 1 })
Start-Sleep 6; & $exe --stop | Out-Null; Start-Sleep 2
Check 'a request to stop ends both' (@(App).Count -eq 0 -and @(Listener).Count -eq 0)
Check 'starts again' (Launch)
Press 0x11, 0x12, 0x20
Check 'Ctrl+Alt+Space starts the quick assistant' (Wait 30 { @((App) | Where-Object { $_.CommandLine -like '*--quick*' }).Count -ge 1 })
Start-Sleep 6; & $exe --stop | Out-Null; Start-Sleep 2; Check 'and starts once more' (Launch)
# the small window for speaking opens over another program and leaves the keyboard there
Add-Type -Namespace T -Name Win -MemberDefinition '[DllImport("user32.dll")] public static extern System.IntPtr GetForegroundWindow(); [DllImport("user32.dll")] public static extern bool SetForegroundWindow(System.IntPtr h); [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern System.IntPtr FindWindowW(string c, string t); [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(System.IntPtr h, out uint p); [DllImport("user32.dll")] public static extern bool GetWindowRect(System.IntPtr h, out R r); public struct R { public int L, T, Rt, B; }'
$paint = Start-Process mspaint -PassThru; Start-Sleep 6
foreach ($round in 1..4) { # starting takes a different time each time
$had = 0; [void][T.Win]::GetWindowThreadProcessId([T.Win]::GetForegroundWindow(), [ref]$had)
Press 0x11, 0x10, 0x4D
Check "Ctrl+Shift+M starts the small window for speaking ($round)" (Wait 30 { @((App) | Where-Object { $_.CommandLine -like '*--quick*' -and $_.CommandLine -like '*--do=conversationMode*' }).Count -ge 1 })
Start-Sleep 9
$owner = 0; [void][T.Win]::GetWindowThreadProcessId([T.Win]::GetForegroundWindow(), [ref]$owner)
Check "and leaves the keyboard in the other program ($round)" ($owner -eq $had -and $had -ne 0)
& $exe --stop | Out-Null; Start-Sleep 2; Check "and starts after that ($round)" (Launch)
[void][T.Win]::SetForegroundWindow($paint.MainWindowHandle); Start-Sleep 1
}
Stop-Process -Id $paint.Id -Force -ErrorAction SilentlyContinue
Set-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Run 'NEXUS Command Center' 'x'
$before = (Get-Item "$data\nexus.db").CreationTimeUtc
Get-ChildItem $desk -Filter "NEXUS$([char]0xA0).lnk" | Remove-Item
Check 'upgrades in place' ((Msiexec "/i `"$Msi`" /qn") -eq 0)
Check 'the helper runs again after the upgrade' (Wait 20 { @(Listener).Count -eq 1 })
Check 'still listed once' (@(Listed).Count -eq 1)
Check 'a removed desktop shortcut stays removed' (@(Get-ChildItem $desk -Filter 'NEXUS*.lnk').Count -eq 1)
Check 'data survives the upgrade' ((Get-Item "$data\nexus.db").CreationTimeUtc -eq $before)
Check 'the start entry survives the upgrade' ((Get-ItemProperty $run).'NEXUS Command Center' -eq 'x')
Check 'starts after the upgrade' (Launch)
Check 'an update restarts NEXUS by itself' ((Msiexec "/i `"$Msi`" /passive REBOOT=ReallySuppress AUTOLAUNCH=1") -eq 0 -and (Wait 30 { @(App).Count -ge 1 }))
Start-Sleep 5
Check 'uninstalls' ((Msiexec "/x $(@(Listed)[0].PSChildName) /qn") -eq 0)
Check 'program and shortcuts are gone' (-not (Test-Path $dir) -and -not (Test-Path (Split-Path $menu)) -and @(Listed).Count -eq 0)
$left = Get-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Run
Check 'start entries of NEXUS are gone' (-not $left.'NEXUS Command Center' -and -not $left.'NEXUS Command Center Shortcuts')
Check 'nothing keeps running' (@(App).Count -eq 0 -and @(Listener).Count -eq 0)
Check 'data is kept' (Test-Path "$data\nexus.db")
Check 'reinstalls and starts' ((Msiexec "/i `"$Msi`" /qn") -eq 0 -and (Launch))
Check 'uninstalls again' ((Msiexec "/x $(@(Listed)[0].PSChildName) /qn") -eq 0)
Check 'the other application is untouched' ((Get-Content "$env:LOCALAPPDATA\Programs\NEXUS\NEXUS.exe") -eq 'other' -and (Get-Content "$env:LOCALAPPDATA\NEXUS\nexus.db") -eq 'other' -and (Get-Content "$desk\NEXUS.lnk") -eq 'other' -and (Get-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Run).NEXUS -eq 'other')
"$script:n installer checks passed"
