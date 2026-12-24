# Installs an older build and lets it update itself to the published release. For disposable machines only.
param([Parameter(Mandatory)][string]$Msi, [string]$From = '1.0.9', [string]$To)
$ErrorActionPreference = 'Stop'
if (-not $env:CI) { throw 'This script installs NEXUS. It runs only on CI machines.' }
$exe = "$env:LOCALAPPDATA\Programs\NEXUS Command Center\NEXUS.exe"; $data = "$env:LOCALAPPDATA\com.emmynshuti.nexus.commandcenter"
$key = 'HKCU:\Software\emmynshuti1\NEXUS Command Center'
function Wait($what, $seconds, $test) { for ($i = 0; $i -lt $seconds; $i++) { if (& $test) { "ok  $what (${i}s)"; return }; Start-Sleep 1 }; if (Test-Path "$data\nexus.log") { Get-Content "$data\nexus.log" }; throw "FAILED: $what" }
function Version { (Get-ItemProperty $key).Version }
$p = Start-Process msiexec -ArgumentList "/i `"$Msi`" /qn" -Wait -PassThru
if ($p.ExitCode -ne 0 -or (Version) -ne $From) { throw 'the older build did not install' }
Start-Process $exe
Wait 'the update is downloaded and verified without asking' 240 { @(Get-ChildItem "$data\downloads" -Filter 'NEXUS-*.msi' -ErrorAction SilentlyContinue).Count -eq 1 }
Start-Sleep 5
if ((Version) -ne $From) { throw 'the update was installed while NEXUS was still in use' }
& $exe --stop | Out-Null
Wait 'it installs itself after NEXUS closes' 180 { (Version) -ne $From }
Wait 'the installer has finished' 120 { -not (Get-Process msiexec -ErrorAction SilentlyContinue | Where-Object { $_.SessionId -ne 0 }) }
"version now: $(Version)"
if ($To -and (Version) -ne $To) { throw "expected version $To" }
$q = Start-Process $exe -PassThru; Start-Sleep 12; $q.Refresh()
if ($q.HasExited) { throw 'the updated NEXUS does not start' }
"ok  the updated NEXUS starts"
if (@(Get-ChildItem "$data\downloads" -Filter 'NEXUS-*.msi' -ErrorAction SilentlyContinue).Count -ne 0) { throw 'the used installer was not removed' }
"ok  the used installer was removed"
