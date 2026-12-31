# Removes the apps that come with Windows 11 from a Windows that was just
# installed (docs/windows-apps.md#a-slim-windows), before LosOS's app server
# lists what there is. An older Windows keeps them: its person may use them.
#
# It is Windows' own tools on Microsoft's own Windows. Nothing is downloaded.
$ErrorActionPreference = 'Continue'
$ProgressPreference = 'SilentlyContinue'

# What stays: the Store with winget, which installs and updates apps, the page
# of Defender, small tools that people look for, and the formats that they
# open. The runtimes that other apps need are not among the apps listed here.
$keep = @(
    'Microsoft.WindowsStore', 'Microsoft.StorePurchaseApp', 'Microsoft.DesktopAppInstaller',
    'Microsoft.SecHealthUI', 'Microsoft.WindowsNotepad', 'Microsoft.WindowsCalculator',
    'Microsoft.Paint', 'Microsoft.WindowsTerminal', 'Microsoft.Windows.Photos',
    'Microsoft.XboxIdentityProvider', 'Microsoft.*Extension', 'Microsoft.*Extensions', 'Microsoft.ApplicationCompatibilityEnhancements'
)

foreach ($app in Get-AppxProvisionedPackage -Online) {
    $name = $app.DisplayName
    if ($keep | Where-Object { $name -like $_ }) { continue }
    Write-Host "Removing $name"
    # For accounts to come, then for this one.
    Remove-AppxProvisionedPackage -Online -PackageName $app.PackageName | Out-Null
    Get-AppxPackage -AllUsers -Name $name | Remove-AppxPackage -AllUsers
}

# Windows installs OneDrive at the first sign-in, which may be going on now.
Write-Host 'Removing OneDrive'
$policy = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\OneDrive'
if (-not (Test-Path $policy)) { New-Item -Path $policy -Force | Out-Null }
Set-ItemProperty -Path $policy -Name DisableFileSyncNGSC -Value 1 -Type DWord
foreach ($name in 'OneDriveSetup', 'OneDrive') {
    Remove-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' $name -ErrorAction SilentlyContinue
}
Stop-Process -Name 'OneDrive*' -Force -ErrorAction SilentlyContinue

# How the one that is installed wants to be removed, for this account or for
# all, else Windows' own copy of its installer.
$commands = @('HKCU:\Software', 'HKLM:\SOFTWARE', 'HKLM:\SOFTWARE\WOW6432Node' | ForEach-Object {
    $key = "$_\Microsoft\Windows\CurrentVersion\Uninstall\OneDriveSetup.exe"
    (Get-ItemProperty $key -ErrorAction SilentlyContinue).UninstallString
} | Where-Object { $_ })
if (-not $commands) {
    $commands = @('System32', 'SysWOW64' | ForEach-Object { "$env:SystemRoot\$_\OneDriveSetup.exe" } |
        Where-Object { Test-Path $_ } | Select-Object -First 1 | ForEach-Object { "$_ /uninstall" })
}
foreach ($command in $commands) {
    if ($command -notmatch '^"?(.+?\.exe)"?\s+(.+)$') { continue }
    Write-Host $command
    $setup = Start-Process $Matches[1] -ArgumentList $Matches[2] -PassThru
    if ($setup -and -not $setup.WaitForExit(180000)) { Write-Host 'It takes long, so the rest goes on.' }
}
Get-Process 'OneDrive*' -ErrorAction SilentlyContinue | Where-Object Name -ne 'OneDriveSetup' |
    Stop-Process -Force -ErrorAction SilentlyContinue
exit 0
