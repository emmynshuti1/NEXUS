# Processor time and memory of a process and all its children. measure.ps1 <pid> <seconds>
param([int]$Id, [int]$Seconds = 20)
function Get-Tree($root) { $all = Get-CimInstance Win32_Process; $ids = @($root); do { $n = $ids.Count; $ids += $all | Where-Object { $ids -contains $_.ParentProcessId -and $ids -notcontains $_.ProcessId } | ForEach-Object ProcessId } while ($ids.Count -gt $n); $ids | Select-Object -Unique }
$ids = Get-Tree $Id; $a = @{}; Get-Process -Id $ids -ErrorAction SilentlyContinue | ForEach-Object { $a[$_.Id] = $_.CPU }
Start-Sleep $Seconds
$cpu = 0; $private = 0; $core = 0; $n = 0
Get-Process -Id $ids -ErrorAction SilentlyContinue | ForEach-Object { $d = $_.CPU - $a[$_.Id]; $cpu += $d; $private += $_.PrivateMemorySize64; $n++; if ($_.Id -eq $Id) { $core = $d; $coreMem = $_.PrivateMemorySize64 } }
$t = $Seconds * [Environment]::ProcessorCount
"{0} processes, CPU {1:N2}% of the computer (core {2:N2}%), private memory {3:N0} MB (core {4:N0} MB)" -f $n, ($cpu / $t * 100), ($core / $t * 100), ($private / 1MB), ($coreMem / 1MB)
