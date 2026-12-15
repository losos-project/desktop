# Installs the classic Windows 7 games (Solitaire, Minesweeper, Chess and the
# rest) into Windows (docs/windows-apps.md#the-classic-games).
#
# install.bat makes this run at every sign-in until it has worked once, so a
# Windows that was offline the first time gets the games the next time. The
# download is pinned by its SHA-256 below: a file that is not exactly the
# one that was reviewed is deleted and never run. The games are Microsoft's;
# nothing of them is in LosOS or this repository.
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'

# win7games.com answers scripted downloads with 403, so the same file, which
# the pinned hash identifies, is also kept as an asset of a release of this
# project, and tried first.
$urls = @(
    'https://github.com/losos-project/desktop/releases/download/win7games-4.3/Windows7Games_for_Windows_11_10_8.zip',
    'https://win7games.com/download/Windows7Games_for_Windows_11_10_8.zip'
)
$sha256 = 'B0DB854664BA1B092E4F602DAE9101130CB9A50CBA103C9EF8B57362D7762B56'

$dir = Join-Path $env:ProgramData 'LosOS App Server'
$marker = Join-Path $dir 'win7games.installed'
if (Test-Path $marker) { return }
New-Item -ItemType Directory -Force -Path $dir | Out-Null
Start-Transcript -Path (Join-Path $dir 'win7games.log') -Force | Out-Null

# Exit code 3 is "could not download", which the app-windows workflow reads
# as the site refusing it rather than as a broken installer.
$tries = if ($env:LOSOS_GAMES_TRIES) { [int]$env:LOSOS_GAMES_TRIES } else { 10 }
$code = 1
$work = Join-Path $env:TEMP 'losos-win7games'
$zip = Join-Path $work 'games.zip'
try {
    Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
    New-Item -ItemType Directory -Force -Path $work | Out-Null
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

    # Windows may not have its network up at its very first sign-in.
    for ($try = 1; -not (Test-Path $zip); $try++) {
        foreach ($url in $urls) {
            try {
                Invoke-WebRequest -Uri $url -OutFile $zip -UseBasicParsing
                break
            } catch {
                Remove-Item -Force $zip -ErrorAction SilentlyContinue
                Write-Host "Download from $url failed: $($_.Exception.Message)"
            }
        }
        if (-not (Test-Path $zip)) {
            if ($try -ge $tries) { $code = 3; throw 'No source had the download.' }
            Start-Sleep -Seconds 30
        }
    }

    $found = (Get-FileHash -Algorithm SHA256 -Path $zip).Hash
    if ($found -ne $sha256) {
        throw "The download has SHA-256 $found, not the pinned $sha256."
    }

    Expand-Archive -Path $zip -DestinationPath $work
    $setup = Get-ChildItem -Path $work -Recurse -Filter '*-setup.exe' | Select-Object -First 1
    if (-not $setup) { throw 'The download has no installer.' }

    # Inno Setup's switches: no windows, no questions, no restart.
    $run = Start-Process -FilePath $setup.FullName -Wait -PassThru `
        -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/SP-'
    if ($run.ExitCode -ne 0) { throw "The installer exited with $($run.ExitCode)." }

    New-Item -ItemType File -Force -Path $marker | Out-Null
    Write-Host 'The Windows 7 games are installed.'
} catch {
    Write-Host "The Windows 7 games were not installed: $($_.Exception.Message)"
    exit $code
} finally {
    Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
    Stop-Transcript | Out-Null
}
