# Reports the state of the installation. Used before and after installing, upgrading and removing.
$dir = "$env:LOCALAPPDATA\Programs\NEXUS Command Center"
"installed exe : " + $(if (Test-Path "$dir\NEXUS.exe") { (Get-FileHash "$dir\NEXUS.exe").Hash.ToLower().Substring(0, 16) + "  " + (Get-Item "$dir\NEXUS.exe").VersionInfo.ProductVersion } else { "no" })
$k = Get-ChildItem HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall, HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall | Get-ItemProperty | Where-Object { $_.DisplayName -eq 'NEXUS' }
"listed apps   : " + (@($k | ForEach-Object { "$($_.DisplayName) $($_.DisplayVersion) by $($_.Publisher)" }) -join '; ')
"start menu    : " + (Test-Path "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\NEXUS Command Center\NEXUS.lnk")
"desktop       : " + (@(Get-ChildItem ([Environment]::GetFolderPath('Desktop')) -Filter 'NEXUS*.lnk' | ForEach-Object { "[$($_.BaseName)]" }) -join ' ')
"data folder   : " + (Test-Path "$env:LOCALAPPDATA\com.emmynshuti.nexus.commandcenter\nexus.db")
foreach ($o in "$env:LOCALAPPDATA\Programs\NEXUS", "$env:LOCALAPPDATA\NEXUS") { "other app     : $o " + $(if (Test-Path $o) { $f = Get-ChildItem $o -Recurse -File; "$($f.Count) files, newest " + ($f | Sort-Object LastWriteTime | Select-Object -Last 1).LastWriteTime } else { "absent" }) }
