# Builds OddDownloader for Windows and makes what people download, and the files automatic updates use.
#
#   scripts/packages/pack.ps1 -Rid win-x64|win-arm64 [-Out <folder>] [-OldVersion 0.0.1]
#
# Needs the .NET SDK and "dotnet tool install -g vpk --version 0.0.1298". To sign, set SIGN_PARAMS to what signtool gets.
param(
    [Parameter(Mandatory)] [ValidateSet('win-x64', 'win-arm64')] [string] $Rid,
    [string] $Out = "artifacts/$Rid",
    # The same program under an older number, for the test of an update.
    [string] $OldVersion
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
Set-Location (Join-Path $PSScriptRoot '../..')
$version = ([xml](Get-Content Directory.Build.props -Raw)).Project.PropertyGroup.Version
$processor = $Rid.Split('-')[1]
$work = "artifacts/build-$Rid"
if (Test-Path $work) { Remove-Item -Recurse -Force $work }

# The app uses the .NET that setup installs when it is missing. It is not in the package, which keeps that small.
dotnet publish src/OddDownloader/OddDownloader.csproj -c Release -r $Rid --self-contained false -p:PublishSingleFile=true -o $work
# The command line, in a folder of its own: Windows takes odddownloader.exe and OddDownloader.exe for the same file.
# As native code it answers in 40 ms instead of 150, and needs no .NET. That takes the C++ tools of Visual Studio.
$env:PATH += ";${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer"
dotnet publish src/OddDownloader.Cli/OddDownloader.Cli.csproj -c Release -r $Rid -p:PublishAot=true -p:DebugType=none -o "$work/command"
Get-ChildItem "$work/command" -Exclude odddownloader.exe | Remove-Item -Recurse
Get-ChildItem $work -Recurse -File | Select-Object @{ n = 'KB'; e = { [int]($_.Length / 1KB) } }, Name | Out-String | Write-Host

$options = @(
    '--packId', 'JasperDevs.OddDownloader', '--packDir', $work, '--mainExe', 'OddDownloader.exe', '--packTitle', 'OddDownloader', '--packAuthors', 'jasperdevs',
    '--icon', 'src/OddDownloader/Assets/odddownloader.ico', '--channel', $Rid, '--runtime', $Rid, '--releaseNotes', 'docs-internal/CHANGELOG.md',
    '--framework', "net10.0-$processor-desktop")
if ($env:SIGN_PARAMS) { $options += @('--signParams', $env:SIGN_PARAMS) }
vpk pack @options --packVersion $version --outputDir $Out
if ($OldVersion) { vpk pack @options --packVersion $OldVersion --outputDir "$Out-old" }

# The names of the downloads stay the same in every release, so that links to the newest one work.
Move-Item "$Out/*-Setup.exe" "$Out/OddDownloader-Setup-$processor.exe"
Move-Item "$Out/*-Portable.zip" "$Out/OddDownloader-Portable-$processor.zip"
$before = Get-ChildItem "$Out/*-full.nupkg" | Where-Object Name -Like "*$version*" | Select-Object -First 1
$full = "OddDownloader-Update-$version-$Rid-full.nupkg"
if ($before.Name -ne $full) {
    $index = "$Out/releases.$Rid.json"
    Rename-Item $before $full
    (Get-Content $index -Raw).Replace($before.Name, $full) | Set-Content $index -NoNewline
}
Get-ChildItem $Out | Format-Table Length, Name | Out-String | Write-Host
