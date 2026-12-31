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
# What kept its processors busy since it started.
"started $([int]((Get-Date) - $system.LastBootUpTime).TotalSeconds) s ago"
$services = Get-CimInstance Win32_Service -Filter "State = 'Running'"
$all | Where-Object ProcessId -ne 0 | ForEach-Object {
    $id = $_.ProcessId
    $names = ($services | Where-Object ProcessId -eq $id).Name -join ' '
    [pscustomobject]@{ Seconds = [int](($_.KernelModeTime + $_.UserModeTime) / 1e7); Name = "$($_.Name) $names" }
} | Sort-Object Seconds -Descending | Select-Object -First 12 | ForEach-Object { "worked $($_.Seconds) s $($_.Name)" }
# What slim.ps1 switched off for good, and how Windows is made.
Get-ScheduledTask -TaskPath '\Microsoft\Windows\Application Experience\', '\Microsoft\Windows\Maps\',
    '\Microsoft\Windows\Customer Experience Improvement Program\',
    '\Microsoft\Windows\Windows Error Reporting\', '\Microsoft\Windows\Feedback\Siuf\' -ErrorAction SilentlyContinue |
    ForEach-Object { "task $($_.State) $($_.TaskPath)$($_.TaskName)" }
"services in $(@(Get-Process svchost).Count) processes"
$services | Group-Object ProcessId | ForEach-Object {
    $process = Get-Process -Id $_.Name -ErrorAction SilentlyContinue
    [pscustomobject]@{ MB = [int]($process.PrivateMemorySize64 / 1MB); Names = $_.Group.Name -join ' ' }
} | Sort-Object MB -Descending | Select-Object -First 12 | ForEach-Object { "services of $($_.MB) MB $($_.Names)" }
(compact.exe /CompactOS:query) -join ' '
(fsutil.exe behavior query DisableDeleteNotify) -join ' '
"page file MB $((Get-CimInstance Win32_PageFileUsage | Measure-Object CurrentUsage -Sum).Sum)"
"core isolation $((Get-CimInstance -Namespace root\Microsoft\Windows\DeviceGuard Win32_DeviceGuard).VirtualizationBasedSecurityStatus)"
"service BalloonService $((Get-Service BalloonService -ErrorAction SilentlyContinue).Status)"
# What has to stay: updates, Defender, the Store and winget.
foreach ($name in 'wuauserv', 'UsoSvc', 'WinDefend', 'mpssvc', 'SysMain', 'WSearch', 'DiagTrack') {
    "service $name $((Get-Service $name).StartType)"
}
"defender $((Get-MpComputerStatus).RealTimeProtectionEnabled)"
$update = New-Object -ComObject Microsoft.Update.Session
try { "updates found $($update.CreateUpdateSearcher().Search('IsInstalled=0').Updates.Count)" } catch { "updates failed $_" }
Get-AppxPackage | Where-Object { -not $_.IsFramework } | ForEach-Object { "app $($_.Name)" }
