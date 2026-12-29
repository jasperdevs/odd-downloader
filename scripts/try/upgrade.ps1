# Installs the OddDownloader that people have now, gives it settings and a list, updates it to the new one, and looks
# whether everything is still there. For the Actions, on a machine without anybody's files, after try.ps1.
#
#   scripts/try/upgrade.ps1 -Releases <folder with the newer release> -Processor x64|arm64
param(
    [Parameter(Mandatory)] [string] $Releases,
    [Parameter(Mandatory)] [ValidateSet('x64', 'arm64')] [string] $Processor
)
$ErrorActionPreference = 'Stop'
# GitHub does not answer now and then.
$PSDefaultParameterValues["Invoke-WebRequest:MaximumRetryCount"] = 6
$PSDefaultParameterValues["Invoke-WebRequest:RetryIntervalSec"] = 10
if (-not $env:GITHUB_ACTIONS) { throw 'This writes over the settings of OddDownloader. Only for the Actions.' }
$app = Join-Path $env:LOCALAPPDATA 'JasperDevs.OddDownloader'
$data = Join-Path $env:LOCALAPPDATA 'OddDownloaderData'
$program = Join-Path $app 'current\OddDownloader.exe'
$command = Join-Path $app 'current\command\odddownloader.exe'
Get-ChildItem Env:DOTNET_ROOT* | Remove-Item
# What try.ps1 has left.
if (Test-Path $data) { Move-Item $data "$data-tried" }

$new = ([xml](Get-Content (Join-Path $PSScriptRoot '../../Directory.Build.props') -Raw)).Project.PropertyGroup.Version | Select-Object -First 1
$public = (Invoke-WebRequest 'https://github.com/jasperdevs/odd-downloader/releases/latest').BaseResponse.RequestMessage.RequestUri.Segments[-1].TrimStart('v')
if ($public -eq $new) { "Version $new is out already. There is nothing to update."; return }
$setup = Join-Path $env:TEMP 'OddDownloader-before.exe'
Invoke-WebRequest "https://github.com/jasperdevs/odd-downloader/releases/latest/download/OddDownloader-Setup-$Processor.exe" -OutFile $setup
Start-Process $setup -ArgumentList '--silent' -Wait
Start-Sleep 3
Get-Process OddDownloader -ErrorAction Ignore | Stop-Process -Force
$old = (& $command --version | Out-String).Trim()
"Before: $old"
if ($old -notmatch [regex]::Escape($public)) { throw "This is not $public, the version that people have." }

New-Item -ItemType Directory -Force $data | Out-Null
'{"isSetUp":true,"checkForUpdates":false}' | Set-Content (Join-Path $data 'settings.json')
& $command settings at-once 5
& $command settings quality 720
& $command add 'https://media.w3.org/2010/05/sintel/trailer.mp4' --audio mp3
$list = & $command queue --json | Out-String
if ($list -notmatch 'sintel') { throw "The list is empty before the update: $list" }

$env:ODDDOWNLOADER_UPDATES = (Resolve-Path $Releases).Path
& $command update | Out-Host
Start-Sleep 12
Get-Process OddDownloader -ErrorAction Ignore | Stop-Process -Force
$now = (& $command --version | Out-String).Trim()
"After: $now"
if ($now -notmatch [regex]::Escape($new)) { throw "It is still $now." }
$after = & $command queue --json | Out-String
if ($after -ne $list) { throw "The list changed.`n$list`n$after" }
if ((& $command settings at-once | Out-String) -notmatch '5' -or (& $command settings quality | Out-String) -notmatch '720') { throw "The settings changed: $(& $command settings | Out-String)" }
$run = Start-Process $program -ArgumentList '--check-start' -Wait -PassThru
if ($run.ExitCode -ne 0) { throw 'The window does not open after the update.' }
'The settings and the list are as before.'
Start-Process (Join-Path $app 'Update.exe') -ArgumentList '--silent', 'uninstall' -Wait
