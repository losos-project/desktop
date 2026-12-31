# One line for each thing that tools/windows-slim-test/run looks for.
$ProgressPreference = 'SilentlyContinue'
"time $([DateTimeOffset]::UtcNow.ToUnixTimeSeconds())"
if (Get-ScheduledTask 'LosOS Slim' -ErrorAction SilentlyContinue) { 'slimming goes on' } else { 'slimming is over' }
$system = Get-CimInstance Win32_OperatingSystem
"used memory MB $([int](($system.TotalVisibleMemorySize - $system.FreePhysicalMemory) / 1KB))"
"used disk MB $([int]((Get-PSDrive C).Used / 1MB))"
"processes $((Get-Process).Count)"
Get-Process | Group-Object Name | ForEach-Object {
    [pscustomobject]@{ Name = $_.Name; MB = [int](($_.Group | Measure-Object WorkingSet64 -Sum).Sum / 1MB) }
} | Sort-Object MB -Descending | Select-Object -First 12 | ForEach-Object { "takes $($_.MB) MB $($_.Name)" }
Get-Process 'OneDrive*' -ErrorAction SilentlyContinue | ForEach-Object { "runs $($_.Name) $($_.Path)" }
# Whose the browsers without a window are.
$all = Get-CimInstance Win32_Process
$all | Where-Object Name -eq 'msedgewebview2.exe' | ForEach-Object {
    $parent = $_.ParentProcessId
    ($all | Where-Object ProcessId -eq $parent).Name
} | Where-Object { $_ -ne 'msedgewebview2.exe' } | ForEach-Object { "browser of $_" }
# What has to stay: updates, Defender, the Store and winget.
foreach ($name in 'wuauserv', 'UsoSvc', 'WinDefend', 'mpssvc', 'SysMain', 'WSearch', 'DiagTrack') {
    "service $name $((Get-Service $name).StartType)"
}
"defender $((Get-MpComputerStatus).RealTimeProtectionEnabled)"
$update = New-Object -ComObject Microsoft.Update.Session
try { "updates found $($update.CreateUpdateSearcher().Search('IsInstalled=0').Updates.Count)" } catch { "updates failed $_" }
Get-AppxPackage | Where-Object { -not $_.IsFramework } | ForEach-Object { "app $($_.Name)" }
