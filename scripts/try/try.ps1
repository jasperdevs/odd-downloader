# Installs OddDownloader, uses it as somebody new would, updates it, removes it, and takes pictures of what it shows.
# For the Actions, on a machine without anybody's files.
#
#   scripts/try/try.ps1 -Setup <old setup.exe> -Releases <folder with a newer release> -Pictures <folder>
param(
    [Parameter(Mandatory)] [string] $Setup,
    [Parameter(Mandatory)] [string] $Releases,
    [Parameter(Mandatory)] [string] $Pictures
)
$ErrorActionPreference = 'Stop'
$video = 'https://media.w3.org/2010/05/sintel/trailer.mp4'
$app = Join-Path $env:LOCALAPPDATA 'JasperDevs.OddDownloader'
$data = Join-Path $env:LOCALAPPDATA 'OddDownloaderData'
$program = Join-Path $app 'current\OddDownloader.exe'
$commands = Join-Path $app 'current\command'
if ((Test-Path $app) -or (Test-Path $data)) { throw "OddDownloader is already in use here: $app, $data" }
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
New-Item -ItemType Directory -Force $Pictures | Out-Null
$Pictures = (Resolve-Path $Pictures).Path
$Releases = (Resolve-Path $Releases).Path

function Save-Look([string] $name, [int] $seconds) {
    Start-Sleep $seconds
    $screen = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $picture = [System.Drawing.Bitmap]::new($screen.Width, $screen.Height)
    $graphics = [System.Drawing.Graphics]::FromImage($picture)
    $graphics.CopyFromScreen($screen.Location, [System.Drawing.Point]::Empty, $screen.Size)
    $picture.Save((Join-Path $Pictures "$name.png"))
    $graphics.Dispose(); $picture.Dispose()
}

# How much of the screen went from bright to dark between two pictures, from 0 to 1. All of the screen, because Windows
# may have its Start menu open over the middle of the window.
function Get-Darkened([string] $before, [string] $after) {
    $one = [System.Drawing.Bitmap]::new((Join-Path $Pictures "$before.png"))
    $two = [System.Drawing.Bitmap]::new((Join-Path $Pictures "$after.png"))
    $count = 0
    foreach ($x in 0..63) { foreach ($y in 0..63) {
        $px = [int][Math]::Floor($one.Width * ($x + 0.5) / 64); $py = [int][Math]::Floor($one.Height * ($y + 0.5) / 64)
        if ($one.GetPixel($px, $py).GetBrightness() - $two.GetPixel($px, $py).GetBrightness() -gt 0.4) { $count++ }
    } }
    $one.Dispose(); $two.Dispose()
    $count / 4096
}

# As the Windows settings do it: write it down, and tell every window.
function Set-DarkApps([bool] $dark) {
    Set-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize' AppsUseLightTheme ([int](-not $dark)) -Type DWord
    $send = Add-Type -PassThru -Name Settings -Namespace Try -MemberDefinition '[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr SendMessageTimeout(IntPtr window, uint message, IntPtr w, string l, uint flags, uint wait, out IntPtr result);'
    $result = [IntPtr]::Zero
    [void]$send::SendMessageTimeout([IntPtr]0xFFFF, 0x1A, [IntPtr]::Zero, 'ImmersiveColorSet', 2, 5000, [ref]$result)
}

function Stop-App {
    Get-Process OddDownloader -ErrorAction Ignore | Stop-Process -Force
    while (Get-Process OddDownloader -ErrorAction Ignore) { Start-Sleep -Milliseconds 100 }
}

function Test-OnPath { [Environment]::GetEnvironmentVariable('Path', 'User') -split ';' -contains $commands }

# A program with a window, and what it wrote.
function Invoke-App([string[]] $arguments, [string] $name) {
    $log = Join-Path $Pictures "$name.txt"
    $run = Start-Process $program -ArgumentList $arguments -Wait -PassThru -RedirectStandardOutput $log
    $text = (Get-Content $log -Raw) ?? ''
    Write-Host $text
    if ($run.ExitCode -ne 0) { throw "$name ended with $($run.ExitCode)." }
    $text
}

# A .NET that the machine has for building must not be the one that is found: nobody has these.
Get-ChildItem Env:DOTNET_ROOT* | Remove-Item

try {
    '== Setup'
    $run = Start-Process $Setup -ArgumentList '--silent' -Wait -PassThru
    if ($run.ExitCode -ne 0 -or -not (Test-Path $program)) { throw "Setup ended with $($run.ExitCode)." }
    Stop-App
    '{0:0.0} MB installed' -f ((Get-ChildItem $app -Recurse -File | Measure-Object Length -Sum).Sum / 1MB)

    '== Starts'
    foreach ($n in 1..3) { Invoke-App '--check-start' "start-$n" | Out-Null }

    # A new Windows 11 asks about privacy first, over all windows, or has its Start menu open. Only on a machine of the Actions, which is thrown away.
    if ($env:GITHUB_ACTIONS) { Get-Process WWAHost, UserOOBEBroker, StartMenuExperienceHost -ErrorAction Ignore | Stop-Process -Force -ErrorAction Ignore }
    Save-Look '0-nothing-open' 3
    '== First start'
    Start-Process $program
    Save-Look '1-first-start' 6
    if (-not (Get-Process OddDownloader -ErrorAction Ignore)) { throw 'OddDownloader closed at the first start.' }
    Stop-App

    '== In a new terminal'
    # As the next one gets it: from the registry, not from this one.
    if (-not (Test-OnPath)) { throw 'Setup did not put the command on the path.' }
    $env:PATH = [Environment]::GetEnvironmentVariable('Path', 'Machine') + ';' + [Environment]::GetEnvironmentVariable('Path', 'User')
    odddownloader --version
    & $env:ComSpec /c 'odddownloader --version'
    if ($LASTEXITCODE -ne 0) { throw 'The command was not found.' }
    & "$env:ProgramFiles\Git\bin\bash.exe" (Join-Path $PSScriptRoot 'commands.sh').Replace('\', '/') (Join-Path $commands 'odddownloader.exe').Replace('\', '/') (Join-Path $env:TEMP 'odddownloader-commands').Replace('\', '/')
    if ($LASTEXITCODE -ne 0) { throw 'Not every command works.' }

    '== Downloads'
    $files = Join-Path $env:TEMP 'odd-downloader-try'
    odddownloader $video --quiet -o $files
    if ($LASTEXITCODE -ne 0) { throw 'The video did not come.' }
    odddownloader $video --audio mp3 --from 0:05 --to 0:12 --quiet -o $files
    if ($LASTEXITCODE -ne 0) { throw 'The sound did not come.' }
    Get-ChildItem $files | Format-Table Length, Name | Out-String
    if (-not (Get-ChildItem $files -Filter *.mp4 | Where-Object Length -GT 1MB)) { throw 'There is no video.' }
    $probe = Get-ChildItem (Join-Path $data 'tools\ffmpeg') -Recurse -Filter ffprobe.exe | Select-Object -First 1
    $length = [double](& $probe.FullName -v error -show_entries format=duration -of csv=p=0 (Get-ChildItem $files -Filter *.mp3).FullName)
    "The part is $length s long"
    if ($length -lt 6.5 -or $length -gt 7.6) { throw 'The part has the wrong length.' }

    '== The window'
    '{"isSetUp":true,"checkForUpdates":false}' | Set-Content (Join-Path $data 'settings.json')
    Start-Process $program -ArgumentList $video
    Save-Look '2-link' 12
    if (-not (Get-Process OddDownloader -ErrorAction Ignore)) { throw 'OddDownloader closed with a link.' }
    # A second start hands its link over and ends.
    $second = Start-Process $program -ArgumentList 'https://media.w3.org/2010/05/bunny/trailer.mp4' -PassThru
    if (-not $second.WaitForExit(15000)) { throw 'A second OddDownloader stayed.' }
    Save-Look '3-second-link' 8
    # The command line asks the window that is open.
    odddownloader add $video --audio mp3 --again
    odddownloader settings at-once 4
    odddownloader queue --json
    if ((odddownloader queue --json | ConvertFrom-Json).title -notcontains 'trailer') { throw 'The window did not get it.' }
    Save-Look '3-from-the-terminal' 3
    # Windows switches to dark, and the open window goes along.
    Set-DarkApps $true
    Save-Look '3-dark' 3
    # Where the picture is the same without and with a window, something of Windows lies over it, and nothing can be seen.
    if ((Get-FileHash "$Pictures/0-nothing-open.png").Hash -eq (Get-FileHash "$Pictures/3-from-the-terminal.png").Hash) { 'Not checked whether the window turns dark: something lies over it.' }
    elseif ((Get-Darkened '3-from-the-terminal' '3-dark') -lt 0.05) { throw 'The window did not turn dark.' }
    Set-DarkApps $false
    odddownloader pause | Out-Host
    odddownloader remove ((odddownloader queue --json | ConvertFrom-Json).id | Select-Object -First 1) --yes
    if (-not (Get-Process OddDownloader -ErrorAction Ignore)) { throw 'OddDownloader closed when it was asked.' }
    Stop-App
    if ((Get-Content (Join-Path $data 'settings.json') -Raw | ConvertFrom-Json).atOnce -ne 4) { throw 'The window did not keep the setting.' }

    '== A download in the window, that goes on from the list of last time'
    '{"isSetUp":true,"checkForUpdates":false,"speedLimit":900000}' | Set-Content (Join-Path $data 'settings.json')
    '{"jobs":[{"id":"try","link":"https://media.w3.org/2010/05/sintel/trailer_hd.mp4","mediaId":"trailer_hd","site":"Generic","title":"Sintel trailer","choice":{"maxHeight":1080},"folder":"FOLDER","state":"waiting"}],"done":[]}'.Replace('FOLDER', $files.Replace('\', '\\')) | Set-Content (Join-Path $data 'queue.json')
    Start-Process $program
    Save-Look '4-downloading' 9
    $finished = Join-Path $files 'Sintel trailer.mp4'
    for ($n = 0; $n -lt 60 -and -not (Test-Path $finished); $n++) { Start-Sleep 1 }
    Save-Look '5-done' 1
    Stop-App
    if (-not (Test-Path $finished)) { throw 'The download in the window did not finish.' }

    '== Update'
    $env:ODDDOWNLOADER_UPDATES = $Releases
    $before = odddownloader update --check --json | ConvertFrom-Json | Where-Object name -EQ OddDownloader
    if ($before.version -ne '0.0.1' -or -not $before.newest) { throw "The update was not found: $before" }
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $said = odddownloader update | Out-String
    "It took $([int]$clock.Elapsed.TotalSeconds) s"
    $said
    if ($LASTEXITCODE -ne 0) { throw "The update did not work, it ended with $LASTEXITCODE." }
    if ($clock.Elapsed.TotalSeconds -gt 50) { throw 'The update waited for itself.' }
    if ($said -notmatch 'OddDownloader .*, new, 0\.0\.1 before') { throw 'The update did not say what it did.' }
    Start-Sleep 12
    if ((Invoke-App '--check-update' 'updated') -notmatch 'This is the newest') { throw 'It is not the new version.' }
    Invoke-App '--check-start' 'start-updated' | Out-Null
    if (-not (Test-Path (Join-Path $data 'settings.json'))) { throw 'The settings are gone.' }
    if (-not (Test-OnPath)) { throw 'The command is gone after the update.' }
    odddownloader --version
    # Who turns it off keeps it off, and can turn it on again.
    odddownloader settings terminal off
    if (Test-OnPath) { throw 'The command is still on the path.' }
    & (Join-Path $commands 'odddownloader.exe') settings terminal on
    if (-not (Test-OnPath)) { throw 'The command did not come back.' }

    '== Remove'
    Start-Process (Join-Path $app 'Update.exe') -ArgumentList '--silent', 'uninstall' -Wait
    Start-Sleep 5
    $left = @(Get-ChildItem $app -Recurse -File -ErrorAction Ignore)
    "Left in the app's folder: $($left.Count) $($left.Name -join ', ')"
    if (Test-Path $program) { throw 'The program is still there.' }
    if (Test-OnPath) { throw 'The command is still on the path.' }
    if (Test-Path (Join-Path $data 'tools')) { throw 'The helpers are still there.' }
    if (Get-ChildItem ([Environment]::GetFolderPath('Programs')), ([Environment]::GetFolderPath('Desktop')) -Recurse -Filter *OddDownloader*.lnk -ErrorAction Ignore) { throw 'A shortcut is still there.' }
    if (-not (Get-ChildItem $files -Filter *.mp4)) { throw 'The downloads are gone.' }
    'All of it worked.'
}
finally {
    Copy-Item (Join-Path $data 'log.txt') $Pictures -ErrorAction Ignore
}
