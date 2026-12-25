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
$command = Join-Path $app 'current\odd-downloader.exe'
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

function Stop-App {
    Get-Process OddDownloader -ErrorAction Ignore | Stop-Process -Force
    while (Get-Process OddDownloader -ErrorAction Ignore) { Start-Sleep -Milliseconds 100 }
}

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

    '== First start'
    Start-Process $program
    Save-Look '1-first-start' 6
    if (-not (Get-Process OddDownloader -ErrorAction Ignore)) { throw 'OddDownloader closed at the first start.' }
    Stop-App

    '== Downloads'
    $files = Join-Path $env:TEMP 'odd-downloader-try'
    & $command $video --quiet --folder $files
    if ($LASTEXITCODE -ne 0) { throw 'The video did not come.' }
    & $command $video --audio --from 0:05 --to 0:12 --quiet --folder $files
    if ($LASTEXITCODE -ne 0) { throw 'The sound did not come.' }
    & $command info $video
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
    Stop-App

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
    if ((Invoke-App '--check-update' 'update') -notmatch 'Installed: 0\.0\.1') { throw 'The old version is not the one that is installed.' }
    Start-Sleep 12
    if ((Invoke-App '--check-update' 'updated') -notmatch 'This is the newest') { throw 'It is not the new version.' }
    Invoke-App '--check-start' 'start-updated' | Out-Null
    if (-not (Test-Path (Join-Path $data 'settings.json'))) { throw 'The settings are gone.' }

    '== Remove'
    Start-Process (Join-Path $app 'Update.exe') -ArgumentList '--silent', 'uninstall' -Wait
    Start-Sleep 5
    $left = @(Get-ChildItem $app -Recurse -File -ErrorAction Ignore)
    "Left in the app's folder: $($left.Count) $($left.Name -join ', ')"
    if (Test-Path $program) { throw 'The program is still there.' }
    if (Test-Path (Join-Path $data 'tools')) { throw 'The helpers are still there.' }
    if (Get-ChildItem ([Environment]::GetFolderPath('Programs')), ([Environment]::GetFolderPath('Desktop')) -Recurse -Filter *OddDownloader*.lnk -ErrorAction Ignore) { throw 'A shortcut is still there.' }
    if (-not (Get-ChildItem $files -Filter *.mp4)) { throw 'The downloads are gone.' }
    'All of it worked.'
}
finally {
    Copy-Item (Join-Path $data 'log.txt') $Pictures -ErrorAction Ignore
}
