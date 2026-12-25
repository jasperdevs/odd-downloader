# How long it takes from starting an app to its window being on the screen, for OddDownloader and the apps it is compared
# with. For a clean computer: .github/workflows/speed.yml runs it on one of GitHub's.
#
#   scripts/try/speed.ps1 -Ours <OddDownloader-Portable-x64.zip> -Out <folder for the results> [-Runs 7]
#
# Each app is the newest portable version from its makers. It is opened once before, so that nobody is measured on a first
# start. Then all of them take turns. A window counts when Windows shows it and it is at least 300 x 200.
param([Parameter(Mandatory)] [string] $Ours, [Parameter(Mandatory)] [string] $Out, [int] $Runs = 7)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$null = New-Item -ItemType Directory -Force $Out
# Not the temp folder: there it can have a short name, and Windows tells the long one of a program.
$work = Join-Path (Resolve-Path $Out) '../speed-apps' | ForEach-Object { [IO.Path]::GetFullPath($_) }
$null = New-Item -ItemType Directory -Force $work

Add-Type @'
using System; using System.Collections.Generic; using System.Diagnostics; using System.Runtime.InteropServices; using System.Text; using System.Threading;
public static class Windows {
    delegate bool Each(IntPtr window, IntPtr data);
    [DllImport("user32.dll")] static extern bool EnumWindows(Each each, IntPtr data);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr window, out Box box);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
    [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr window, int what, out int value, int size);
    [DllImport("kernel32.dll")] static extern IntPtr OpenProcess(uint access, bool inherit, uint id);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr handle);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode)] static extern bool QueryFullProcessImageNameW(IntPtr process, uint flags, StringBuilder name, ref uint size);
    struct Box { public int Left, Top, Right, Bottom; }
    static readonly Dictionary<uint, string> Paths = new Dictionary<uint, string>();
    static string PathOf(uint id) {
        string path;
        if (Paths.TryGetValue(id, out path)) return path;
        var process = OpenProcess(0x1000, false, id);
        if (process == IntPtr.Zero) return "";
        var name = new StringBuilder(1024); uint size = 1024;
        path = QueryFullProcessImageNameW(process, 0, name, ref size) ? name.ToString() : "";
        CloseHandle(process);
        return Paths[id] = path;
    }
    public static bool Shown(string folder) {
        var found = false;
        EnumWindows((window, data) => {
            Box box; int hidden; uint id;
            if (!IsWindowVisible(window) || !GetWindowRect(window, out box) || box.Right - box.Left < 300 || box.Bottom - box.Top < 200) return true;
            if (DwmGetWindowAttribute(window, 14, out hidden, 4) == 0 && hidden != 0) return true;
            GetWindowThreadProcessId(window, out id);
            if (PathOf(id).StartsWith(folder, StringComparison.OrdinalIgnoreCase)) found = true;
            return !found;
        }, IntPtr.Zero);
        return found;
    }
    public static double Start(string program, string folder) {
        Paths.Clear();
        var clock = Stopwatch.StartNew();
        Process.Start(new ProcessStartInfo(program) { UseShellExecute = false, WorkingDirectory = System.IO.Path.GetDirectoryName(program) });
        while (clock.Elapsed.TotalSeconds < 40) { if (Shown(folder)) return clock.Elapsed.TotalMilliseconds; Thread.Sleep(4); }
        return double.NaN;
    }
}
'@

function Get-Newest([string] $Repository, [string] $Pattern) {
    $headers = $env:GH_TOKEN ? @{ Authorization = "Bearer $env:GH_TOKEN" } : @{}
    $release = Invoke-RestMethod "https://api.github.com/repos/$Repository/releases/latest" -Headers $headers
    $asset = $release.assets | Where-Object name -Match $Pattern | Select-Object -First 1
    $zip = Join-Path $work $asset.name
    Invoke-WebRequest $asset.browser_download_url -OutFile $zip
    @{ Zip = $zip; Version = ($release.tag_name + ' ' + $release.name) -replace '^\D*?(\d+(\.\d+)+).*$', '$1' }
}

function Stop-App($App) {
    Get-Process | Where-Object { $_.Path -and $_.Path.StartsWith($App.Folder, 'OrdinalIgnoreCase') } | Stop-Process -Force -ErrorAction SilentlyContinue
    Start-Sleep 2
}

$version = ([xml](Get-Content (Join-Path $PSScriptRoot '../../Directory.Build.props') -Raw)).Project.PropertyGroup.Version | Select-Object -First 1
$apps = @(
    @{ Name = 'OddDownloader'; Program = 'OddDownloader.exe'; Zip = $Ours; Version = $version }
    @{ Name = 'Parabolic'; Program = '*Parabolic*.exe' } + (Get-Newest 'NickvisionApps/Parabolic' '^NickvisionParabolicPortable\.zip$')
    @{ Name = 'Open Video Downloader'; Program = '*.exe' } + (Get-Newest 'jely2002/youtube-dl-gui' 'x64-portable\.zip$')
    @{ Name = 'ytDownloader'; Program = 'YTDownloader*.exe' } + (Get-Newest 'aandrew-me/ytDownloader' '^YTDownloader_Win\.zip$')
    @{ Name = 'Media Downloader'; Program = 'media-downloader*.exe' } + (Get-Newest 'mhogomchungu/media-downloader' '^MediaDownloaderQt6.*\.zip$')
)

# A person who has used it before, not the first start.
$data = Join-Path $work 'data'
$null = New-Item -ItemType Directory -Force $data
'{"isSetUp":true,"checkForUpdates":false}' | Set-Content (Join-Path $data 'settings.json')
$env:ODDDOWNLOADER_DATA = $data

foreach ($app in $apps) {
    $app.Folder = Join-Path $work ($app.Name -replace ' ', '')
    Expand-Archive $app.Zip $app.Folder -Force
    $app.File = Get-ChildItem $app.Folder -Recurse -Filter $app.Program | Sort-Object { $_.FullName.Split('\').Count }, { -$_.Length } | Select-Object -First 1 -ExpandProperty FullName
    $app.Times = @()
    $first = [Windows]::Start($app.File, $app.Folder)
    $app.Shows = -not [double]::IsNaN($first)
    '{0} {1}: {2}, the first time {3:0} ms' -f $app.Name, $app.Version, $app.File.Substring($work.Length), $first
    Start-Sleep 20
    # To see that what was counted is the app, and not a message.
    Add-Type -AssemblyName System.Windows.Forms, System.Drawing
    $screen = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $picture = [System.Drawing.Bitmap]::new($screen.Width, $screen.Height)
    [System.Drawing.Graphics]::FromImage($picture).CopyFromScreen(0, 0, 0, 0, $picture.Size)
    $picture.Save((Join-Path (Resolve-Path $Out) (($app.Name -replace ' ', '') + '.png')))
    Stop-App $app
}

$apps = $apps | Where-Object Shows
foreach ($run in 1..$Runs) {
    foreach ($app in $apps) {
        $app.Times += [Windows]::Start($app.File, $app.Folder)
        Start-Sleep 3
        Stop-App $app
    }
}

$processor = (Get-CimInstance Win32_Processor | Select-Object -First 1).Name.Trim()
$lines = @("$processor, $([Environment]::ProcessorCount) threads, $((Get-CimInstance Win32_OperatingSystem).Caption)", '')
foreach ($app in $apps) {
    $sorted = $app.Times | Sort-Object
    $lines += '| {0} {1} | {2:0} ms |  {3}' -f $app.Name, $app.Version, $sorted[[math]::Floor($sorted.Count / 2)], (($app.Times | ForEach-Object { '{0:0}' -f $_ }) -join ', ')
}
$lines | Tee-Object (Join-Path $Out 'speed.txt')
