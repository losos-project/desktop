# Whether an app that `windows-card-server start` starts looks for its
# libraries in losos-card first, as docs/windows-graphics.md has it. The apps
# are programs of the Start menu that write down where they look: one that
# Windows names by its path there, and one with arguments, which it gives a
# name of its own. Windows' own Direct3D, which draws on the processor, stands
# in for the one that draws with the card. Run as an administrator, as a
# GitHub runner is:
#
#     start.ps1 WINDOWS-CARD-SERVER.EXE
param([Parameter(Mandatory)][string]$Server)
$ErrorActionPreference = 'Stop'

$card = "$env:SystemRoot\System32\losos-card"
$work = Join-Path $env:LOCALAPPDATA 'losos-card-test'
$menu = [Environment]::GetFolderPath('Programs')
$program = "$work\seen.exe"
New-Item -ItemType Directory -Force $card, $work | Out-Null
Copy-Item "$env:SystemRoot\System32\d3d11.dll" $card

Add-Type -OutputType WindowsApplication -OutputAssembly $program -TypeDefinition @'
using System; using System.IO; using System.Runtime.InteropServices; using System.Text;
static class Seen {
  [DllImport("kernel32.dll", CharSet = CharSet.Unicode)]
  static extern uint GetDllDirectoryW(uint length, StringBuilder path);
  static void Main() {
    var path = new StringBuilder(260);
    GetDllDirectoryW(260, path);
    var seen = AppDomain.CurrentDomain.BaseDirectory + "seen";
    File.WriteAllText(seen + ".new", path + " " + Environment.GetEnvironmentVariable("DXVK_LOG_LEVEL"));
    File.Move(seen + ".new", seen + ".txt");
  }
}
'@

$apps = @{ 'LosOS card test' = ''; 'LosOS card test with arguments' = '--test' }
foreach ($name in $apps.Keys) {
  $shortcut = (New-Object -ComObject WScript.Shell).CreateShortcut("$menu\$name.lnk")
  $shortcut.TargetPath = $program
  $shortcut.Arguments = $apps[$name]
  $shortcut.Save()
}

try {
  foreach ($name in $apps.Keys) {
    # The Start menu takes a moment to have it.
    foreach ($try in 1..30) {
      $app = (Get-StartApps | Where-Object Name -eq $name).AppID
      if ($app) { break }
      Start-Sleep 2
    }
    if (-not $app) { throw "The Start menu does not have $name." }
    foreach ($how in 'start', 'open') {
      Remove-Item "$work\seen.txt" -ErrorAction SilentlyContinue
      Write-Host "$how $app"
      Start-Process $Server -ArgumentList $how, "`"$app`"" -Wait
      foreach ($try in 1..30) {
        if (Test-Path "$work\seen.txt") { break }
        Start-Sleep 1
      }
      $seen = (Get-Content "$work\seen.txt" -Raw).Trim()
      Write-Host "The app has: $seen"
      if ($seen -ne "$card none") { throw "The app looks in '$seen', not in '$card none'." }
    }
  }
} finally {
  Remove-Item "$menu\LosOS card test*.lnk", $work, $card -Recurse -Force -ErrorAction SilentlyContinue
}
