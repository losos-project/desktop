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

Write-Host 'Removing OneDrive'
Stop-Process -Name OneDrive -Force -ErrorAction SilentlyContinue
foreach ($folder in 'System32', 'SysWOW64') {
    $setup = Join-Path $env:SystemRoot "$folder\OneDriveSetup.exe"
    if (Test-Path $setup) { Start-Process $setup -ArgumentList '/uninstall' -Wait; break }
}
exit 0
