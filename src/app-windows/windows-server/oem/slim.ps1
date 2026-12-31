# Slims this Windows down (docs/windows-apps.md#a-slim-windows): what works in
# the background for nobody is switched off, and what only takes up room goes.
# Updates and Defender stay, and so does what apps need to run.
#
# install-quiet.bat has this run at every sign-in until it is through, so one
# that was cut off starts over. It can be run again: it asks what there is.
$ErrorActionPreference = 'Continue'
$ProgressPreference = 'SilentlyContinue'

$dir = Join-Path $env:ProgramData 'LosOS App Server'
New-Item -ItemType Directory -Force -Path $dir | Out-Null
Start-Transcript -Path (Join-Path $dir 'slim.log') -Force | Out-Null
(Get-Process -Id $PID).PriorityClass = 'BelowNormal'

# What Windows takes, for the log.
function Show-Size($when) {
    $system = Get-CimInstance Win32_OperatingSystem
    $disk = Get-PSDrive ($env:SystemDrive[0])
    $memory = ($system.TotalVisibleMemorySize - $system.FreePhysicalMemory) / 1KB
    'SIZE {0}: {1:N0} MB of memory, {2:N1} GB on the disk, {3} processes' -f `
        $when, $memory, ($disk.Used / 1GB), (Get-Process).Count | Write-Host
}

function Set-Values($key, $values) {
    # On a key that is there, New-Item -Force would drop all it holds.
    if (-not (Test-Path $key)) { New-Item -Path $key -Force | Out-Null }
    foreach ($name in $values.Keys) {
        Set-ItemProperty -Path $key -Name $name -Value $values[$name] -Type DWord
    }
}

Show-Size 'before'

# Reading ahead and an index of the disk, which cost more here than they
# save, and reports to Microsoft.
$services = 'SysMain', 'WSearch', 'DiagTrack', 'dmwappushservice', 'WerSvc', 'MapsBroker',
    'PcaSvc', 'InventorySvc', 'RetailDemo', 'WpcMonSvc'
foreach ($name in $services) {
    if (-not (Get-Service $name -ErrorAction SilentlyContinue)) { continue }
    Stop-Service $name -Force -ErrorAction SilentlyContinue
    Set-Service $name -StartupType Disabled
}

# Windows lets an administrator see all of these, and only itself change some,
# so a task of Windows' own account switches them off.
$tasks = "'\Microsoft\Windows\Application Experience\', '\Microsoft\Windows\Maps\',
    '\Microsoft\Windows\Customer Experience Improvement Program\',
    '\Microsoft\Windows\Windows Error Reporting\', '\Microsoft\Windows\Feedback\Siuf\'"
$command = "Get-ScheduledTask -TaskPath $tasks -ErrorAction SilentlyContinue | Disable-ScheduledTask"
$encoded = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($command))
$helper = 'LosOS Slim Tasks'
Register-ScheduledTask -TaskName $helper -Force -User 'SYSTEM' -RunLevel Highest `
    -Action (New-ScheduledTaskAction -Execute 'powershell.exe' `
        -Argument "-NoProfile -NonInteractive -EncodedCommand $encoded") | Out-Null
Start-ScheduledTask -TaskName $helper
# Not run yet, running, or in the queue.
for ($i = 0; $i -lt 120; $i++) {
    if ((Get-ScheduledTaskInfo -TaskName $helper).LastTaskResult -notin 267011, 267009, 267045) { break }
    Start-Sleep -Seconds 1
}
Unregister-ScheduledTask -TaskName $helper -Confirm:$false

$policies = 'HKLM:\SOFTWARE\Policies\Microsoft'
Set-Values "$policies\Windows\DataCollection" @{ AllowTelemetry = 0 }
Set-Values "$policies\Windows\CloudContent" @{
    DisableWindowsConsumerFeatures = 1; DisableConsumerAccountStateContent = 1
    DisableCloudOptimizedContent = 1; DisableSoftLanding = 1
}
Set-Values "$policies\Dsh" @{ AllowNewsAndInterests = 0 }
Set-Values "$policies\Windows\WindowsCopilot" @{ TurnOffWindowsCopilot = 1 }
Set-Values "$policies\Windows\WindowsAI" @{ DisableAIDataAnalysis = 1; AllowRecallEnablement = 0 }
Set-Values "$policies\Windows\Windows Chat" @{ ChatIcon = 3 }
Set-Values "$policies\Windows\GameDVR" @{ AllowGameDVR = 0 }
Set-Values "$policies\Windows\DeliveryOptimization" @{ DODownloadMode = 0 }
Set-Values "$policies\Teams" @{ DisableInstallation = 1 }
# Edge stays, for the apps that sign in with it, and runs only while open.
Set-Values "$policies\Edge" @{
    StartupBoostEnabled = 0; BackgroundModeEnabled = 0; HubsSidebarEnabled = 0
    HideFirstRunExperience = 1
}
# Apps that Windows would fetch by itself.
$orchestrator = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Orchestrator\UScheduler'
foreach ($app in 'OutlookUpdate', 'DevHomeUpdate') { Set-Values "$orchestrator\$app" @{ workCompleted = 1 } }
$current = 'HKCU:\Software\Microsoft\Windows\CurrentVersion'
Set-Values "$current\ContentDeliveryManager" @{
    ContentDeliveryAllowed = 0; OemPreInstalledAppsEnabled = 0; PreInstalledAppsEnabled = 0
    SilentInstalledAppsEnabled = 0; SoftLandingEnabled = 0; SubscribedContentEnabled = 0
    SystemPaneSuggestionsEnabled = 0
}
Set-Values "$current\AdvertisingInfo" @{ Enabled = 0 }
Set-Values "$current\Themes\Personalize" @{ EnableTransparency = 0 }

# Search finds what is in this Windows. Its page of the web kept a browser
# running, and goes when search starts again.
Set-Values 'HKCU:\Software\Policies\Microsoft\Windows\Explorer' @{ DisableSearchBoxSuggestions = 1 }
Stop-Process -Name SearchHost -Force -ErrorAction SilentlyContinue

# Services share processes from the next start on, as they do on a PC with
# little memory. With more, Windows starts one for nearly every service.
$kilobytes = [int]((Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory / 1KB)
Set-Values 'HKLM:\SYSTEM\CurrentControlSet\Control' @{ SvcHostSplitThresholdInKB = $kilobytes + 1MB }

# LosOS puts this PC to sleep from outside, so a file for that is no use.
powercfg.exe /hibernate off

# The copy of Windows' installer for repairs: a new Windows is set up instead.
reagentc.exe /disable
Remove-Item -Force "$env:SystemRoot\System32\Recovery\Winre.wim" -ErrorAction SilentlyContinue

# Room kept free for updates, and old versions of what they replaced. This
# comes before the parts below: once one of those is gone, Windows cleans up
# no more until it has restarted.
dism.exe /Online /Set-ReservedStorageState /State:Disabled
dism.exe /Online /Cleanup-Image /StartComponentCleanup /ResetBase
$cleaned = $LASTEXITCODE

$unneeded = 'Browser.InternetExplorer*', 'App.StepsRecorder*', 'Media.WindowsMediaPlayer*',
    'Microsoft.Windows.WordPad*', 'MathRecognizer*', 'Hello.Face*', 'OneCoreUAP.OneSync*',
    'Language.Handwriting*', 'Language.OCR*', 'Language.Speech*', 'Language.TextToSpeech*',
    'Print.Fax.Scan*', 'Print.Management.Console*'
Get-WindowsCapability -Online | Where-Object State -eq 'Installed' | ForEach-Object {
    $name = $_.Name
    if (-not ($unneeded | Where-Object { $name -like $_ })) { return }
    Write-Host "Removing $name"
    Remove-WindowsCapability -Online -Name $name | Out-Null
}

Show-Size 'after'
# 3010 asks for a restart, which the next start is. When it could not clean
# up, as an update waits for a restart, it runs again then.
if ($cleaned -in 0, 3010) { schtasks.exe /delete /f /tn 'LosOS Slim' }
Stop-Transcript | Out-Null
