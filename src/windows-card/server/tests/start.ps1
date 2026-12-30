# Whether an app that `windows-card-server start` starts looks for its
# libraries in losos-card first, as docs/windows-graphics.md has it. The app
# is a program of the Start menu that writes down where it looks. Windows' own
# Direct3D, which draws on the processor, stands in for the one that draws
# with the card. Run as an administrator, as a GitHub runner is:
#
#     start.ps1 WINDOWS-CARD-SERVER.EXE
param([Parameter(Mandatory)][string]$Server)
$ErrorActionPreference = 'Stop'

$card = "$env:SystemRoot\System32\losos-card"
$work = Join-Path $env:TEMP 'losos-card-test'
$link = Join-Path ([Environment]::GetFolderPath('Programs')) 'LosOS card test.lnk'
New-Item -ItemType Directory -Force $card, $work | Out-Null
Copy-Item "$env:SystemRoot\System32\d3d11.dll" $card
Remove-Item "$work\seen.txt" -ErrorAction SilentlyContinue

@'
$kernel = Add-Type -PassThru -Name Kernel -Namespace Test -MemberDefinition '
  [DllImport("kernel32.dll", CharSet = CharSet.Unicode)]
  public static extern uint GetDllDirectoryW(uint length, System.Text.StringBuilder path);'
$path = New-Object Text.StringBuilder 260
[void]$kernel::GetDllDirectoryW(260, $path)
"$path $env:DXVK_LOG_LEVEL" | Set-Content "$PSScriptRoot\seen.new"
Move-Item "$PSScriptRoot\seen.new" "$PSScriptRoot\seen.txt"
'@ | Set-Content "$work\app.ps1"

$shortcut = (New-Object -ComObject WScript.Shell).CreateShortcut($link)
$shortcut.TargetPath = "$env:SystemRoot\System32\WindowsPowerShell\v1.0\powershell.exe"
$shortcut.Arguments = "-NoProfile -ExecutionPolicy Bypass -File `"$work\app.ps1`""
$shortcut.Save()

try {
  # The Start menu takes a moment to have it.
  foreach ($try in 1..30) {
    $app = (Get-StartApps | Where-Object Name -eq 'LosOS card test').AppID
    if ($app) { break }
    Start-Sleep 2
  }
  if (-not $app) { throw 'The Start menu does not have the app.' }
  Write-Host "Starting $app"
  Start-Process $Server -ArgumentList 'start', "`"$app`"" -Wait
  foreach ($try in 1..30) {
    if (Test-Path "$work\seen.txt") { break }
    Start-Sleep 1
  }
  $seen = (Get-Content "$work\seen.txt" -Raw).Trim()
  Write-Host "The app has: $seen"
  if ($seen -ne "$card none") { throw "The app looks in '$seen', not in '$card none'." }
} finally {
  Remove-Item $link, $work, $card -Recurse -Force -ErrorAction SilentlyContinue
}
