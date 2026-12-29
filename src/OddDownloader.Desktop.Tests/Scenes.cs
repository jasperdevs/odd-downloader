using System.IO;
using System.Security.Cryptography;
using System.Text;
using System.Text.Json;
using System.Windows;
using OddDownloader.Engine.Media;
using OddDownloader.Engine.Queue;
using OddDownloader.Engine.YtDlp;
using OddDownloader.Services;
using OddDownloader.Tests;
using OddDownloader.UI;

namespace OddDownloader.Looks;

/// <summary>The windows with something in them, for the pictures. The web and yt-dlp are played, so it is the same every time.</summary>
internal sealed class Scenes : IDisposable
{
    public static readonly string[] Names =
        ["Start", "Helpers", "Found", "NotFound", "Empty", "Smallest", "More", "Search", "Video", "Audio", "Part", "List", "Many", "Failed", "Live", "Later", "Downloads", "General", "Downloading", "HelpersOpen", "Files", "Sites", "About", "Narrow", "NarrowMenu", "NarrowFound", "Toast", "ToastButtons", "ToastFailed", "ToastLive", "News"];

    /// <summary>For a quick look at some of them: "mac-dark-Empty,Video". Without it, all are drawn.</summary>
    public static bool IsWanted(string picture) => Environment.GetEnvironmentVariable("ODDDOWNLOADER_LOOKS") is not { Length: > 0 } wanted
        || wanted.Split(',').Any(w => picture.EndsWith("-" + w, StringComparison.Ordinal) || picture == w || w.EndsWith('-') && picture.StartsWith(w, StringComparison.Ordinal));

    internal const string Elephants = "https://videos.example/elephants-dream", Films = "https://videos.example/open-films", Gone = "https://videos.example/gone", Live = "https://videos.example/live";
    private readonly string _folder;
    private readonly Downloader _host;

    internal Downloader Host => _host;

    /// <summary>While this is there, every question about a link waits for it.</summary>
    internal TaskCompletionSource? Slow { get; set; }

    /// <param name="download">Plays yt-dlp while something downloads. Without it, everything stays at 42 %.</param>
    public Scenes(string folder, string pictures, Func<IReadOnlyList<string>, Action<string>?, CancellationToken, Task<RunResult>>? download = null)
    {
        _folder = Path.Combine(folder, Guid.NewGuid().ToString("N"));
        Directory.CreateDirectory(_folder);
        foreach (var (tool, version, file) in ((string, string, string)[])[("ytdlp", "2026.12.12", OperatingSystem.IsWindows() ? "yt-dlp.exe" : OperatingSystem.IsMacOS() ? "yt-dlp_macos" : "yt-dlp_linux"), ("ffmpeg", "8.0.1", OperatingSystem.IsWindows() ? "ffmpeg.exe" : "ffmpeg"), ("deno", "2.6.1", OperatingSystem.IsWindows() ? "deno.exe" : "deno")])
        {
            Directory.CreateDirectory(Path.Combine(_folder, "tools", tool, version));
            File.WriteAllText(Path.Combine(_folder, "tools", tool, version, file), "");
            File.WriteAllText(Path.Combine(_folder, "tools", tool, "state.json"), JsonSerializer.Serialize(new { current = version, proven = true }));
        }

        // The pictures of the videos, as if they had been fetched before.
        Directory.CreateDirectory(Path.Combine(_folder, "pictures"));
        foreach (var file in Directory.GetFiles(pictures, "*.jpg"))
            File.Copy(file, Path.Combine(_folder, "pictures", Convert.ToHexStringLower(SHA256.HashData(Encoding.UTF8.GetBytes(Picture(Path.GetFileNameWithoutExtension(file)))))[..32]));

        // As in an installed copy, which can be used in a terminal.
#if WINDOWS
        File.WriteAllText(Path.Combine(_folder, "odddownloader.exe"), "");
        (TerminalCommand.Folder, TerminalCommand.Key) = (_folder, @"Software\OddDownloaderTest");
#else
        (TerminalCommand.Program, TerminalCommand.Folder, TerminalCommand.Profile) = ("/app", Path.Combine(_folder, "bin"), Path.Combine(_folder, "profile"));
#endif
        var settings = Preferences.Load(_folder);
        settings.Change(s => (s.Folder, s.MaxHeight) = (Path.Combine(_folder, "Downloads"), 1080));
        _host = new Downloader(_folder, settings, new FakeWeb(), new FakeRunner((program, args, say, stop) => download is not null && args.Contains("--paths") ? download(args, say, stop) : SlowlyAsync(program, args, say, stop)));
        Directory.CreateDirectory(settings.Folder);
    }

    private static string Picture(string name) => $"https://videos.example/{name}.jpg";

    private static object Format(int height, long bytes, string video, string audio, double fps = 24) =>
        new { format_id = $"{height}-{video[..3]}", ext = "mp4", height, width = height * 16 / 9, vcodec = video, acodec = audio, filesize = bytes, fps, protocol = "https", tbr = bytes * 8 / 654000.0 };

    private static string Json(string link) => JsonSerializer.Serialize<object>(link == Films || link.StartsWith("ytsearch", StringComparison.Ordinal)
        ? new
        {
            _type = "playlist", id = "films", title = "Open films", extractor_key = "Example", webpage_url = Films,
            entries = new[]
            {
                ("elephants-dream", "Elephants Dream", 654, "machine"), ("gran-dillama", "Caminandes 2: Gran Dillama", 146, "dillama"), ("llamigos", "Caminandes 3: Llamigos", 150, "llamigos"),
                ("cosmos-laundromat", "Cosmos Laundromat: First Cycle", 730, "cosmos"), ("machine", "The making of Elephants Dream", 1712, "elephants"),
            }.Select(v => new { _type = "url", ie_key = "Example", id = v.Item1, url = "https://videos.example/" + v.Item1, title = v.Item2, duration = v.Item3, thumbnail = Picture(v.Item4) }).ToArray(),
        }
        : link == Live
        ? new
        {
            _type = "video", id = "live", title = "Big Buck Bunny, all night", uploader = "Blender Studio", live_status = "is_live", extractor_key = "Example", webpage_url = link, thumbnail = Picture("dillama"),
            formats = new[] { new { format_id = "720", ext = "mp4", height = 720, width = 1280, vcodec = "avc1.64001f", acodec = "mp4a.40.2", fps = 30, protocol = "m3u8_native" } },
        }
        : (object)new
        {
            _type = "video", id = link[(link.LastIndexOf('/') + 1)..], title = "Elephants Dream", uploader = "Blender Studio", duration = 654, extractor_key = "Example", webpage_url = link, thumbnail = Picture("machine"),
            chapters = new[] { new { title = "The machine", start_time = 0, end_time = 131 }, new { title = "The telephone room", start_time = 131, end_time = 325 }, new { title = "The dancing birds", start_time = 325, end_time = 512 }, new { title = "Credits", start_time = 512, end_time = 654 } },
            formats = new[]
            {
                Format(2160, 812_000_000, "av01.0.12M.08", "none"), Format(1440, 402_000_000, "av01.0.12M.08", "none"), Format(1080, 148_000_000, "avc1.640028", "none"), Format(720, 71_000_000, "avc1.64001f", "none"), Format(480, 34_000_000, "avc1.4d401e", "none"), Format(360, 19_000_000, "avc1.4d401e", "none"),
                (object)new { format_id = "140", ext = "m4a", vcodec = "none", acodec = "mp4a.40.2", abr = 129, tbr = 129, filesize = 10_600_000, protocol = "https" },
                new { format_id = "251", ext = "webm", vcodec = "none", acodec = "opus", abr = 141, tbr = 141, filesize = 11_300_000, protocol = "https" },
            },
        });

    private async Task<RunResult> SlowlyAsync(string program, IReadOnlyList<string> args, Action<string>? say, CancellationToken stop)
    {
        if (Slow is { } slow && !args.Contains("--paths")) await slow.Task.WaitAsync(stop);
        return await AnswerAsync(program, args, say, stop);
    }

    private static async Task<RunResult> AnswerAsync(string program, IReadOnlyList<string> args, Action<string>? say, CancellationToken stop)
    {
        if (!args.Contains("--paths"))
            return args[^1].StartsWith(Gone, StringComparison.Ordinal) ? FakeRunner.Bad("ERROR: [example] gone: Video unavailable. This video has been removed by the uploader") : FakeRunner.Good(Json(args[^1]));
        if (args.Contains("--downloader-args"))
        {
            using (var part = File.Create(Path.Combine(args[args.ToList().IndexOf("--paths") + 1], "00001-0-live.mp4.part"))) part.SetLength(45_300_000);
            await Task.Delay(Timeout.Infinite, stop);
        }
        if (args[^1].Contains("machine"))
            return FakeRunner.Bad("ERROR: [example] machine: Sign in to confirm your age. This video may be inappropriate for some users.");
        say?.Invoke("ODD-LOAD\tdownloading\t61800000\t148000000\tNA\t9400000\t9\tNA\tNA");
        await Task.Delay(Timeout.Infinite, stop);
        return FakeRunner.Good();
    }

    /// <summary>The list as it is in the middle of an evening: two that run, one waits, one is paused, two are over.</summary>
    internal void FillQueue()
    {
        var list = MediaInfo.Parse(Json(Films));
        var file = Path.Combine(_host.Settings.Folder, "Caminandes 1 Llama Drama.mp4");
        using (var stream = File.Create(file))
            stream.SetLength(38_400_000);
        var jobs = _host.Queue.MakeJobs(list, list.Entries, new DownloadChoice { MaxHeight = 1080 });
        _host.Queue.Add(jobs.Take(4));
        _host.Queue.Pause(jobs[3].Id);
        var now = DateTimeOffset.UtcNow;
        Job[] over =
        [
            jobs[4] with { State = JobState.Failed, Failure = FailureKind.NeedsSignIn, Remedy = Remedy.TurnOnSignIn, FailureDetail = "Sign in to confirm your age.", EndedAt = now },
            jobs[1] with { Id = "done", Title = "Caminandes 1: Llama Drama", State = JobState.Done, Files = [file], EndedAt = now.AddMinutes(-3), Picture = Picture("dillama") },
        ];
        _host.Queue.Put(over);
    }

    /// <summary>The window of this name, shown and filled. What takes a moment is done after <paramref name="settle"/>.</summary>
    public Window Open(string name, Action settle)
    {
        switch (name)
        {
            case "Start" or "Helpers":
                foreach (var folder in Directory.GetDirectories(Path.Combine(_folder, "tools"))) Directory.Delete(folder, recursive: true);
                if (name is "Helpers") break;
                var start = new StartWindow(_host) { ShowActivated = false };
                start.Show();
                return start;
            case "Toast":
                FillQueue();
                return DoneToast.Tell(_host, _host.Queue.Jobs.First(j => j.Id == "done"), () => { });
            case "ToastButtons":
                FillQueue();
                var toast = DoneToast.Tell(_host, _host.Queue.Jobs.First(j => j.Id == "done"), () => { });
                settle();
                toast.ShowButtons(true);
                return toast;
            case "ToastFailed":
                FillQueue();
                return DoneToast.Tell(_host, _host.Queue.Jobs.First(j => j.State == JobState.Failed), () => { });
            case "ToastLive":
                FillQueue();
                return DoneToast.TellRecording(_host, _host.Queue.Jobs.First(j => j.State == JobState.Running) with { Live = true, Title = "Big Buck Bunny, all night" }, () => { });
            case "News":
                var news = new NewsWindow(News.Read("## What's new\n\n### New\n\n- **Chapters:** take only the ones you want.\n- Links from a file: drop it on the window.\n\n### Fixed\n\n- Very long titles no longer stop a download.\n\n## Downloads\n\n- not this"), _host.Settings);
                news.Show();
                return news;
        }

        if (name is "Video" or "Audio" or "Part" or "Failed" or "Live")
            _host.Settings.Change(s => s.Auto = false);
        if (name is "Many")
            _host.Settings.Change(s => (s.Auto, s.ManyLinks) = (false, true));
        if (name is "Downloads" or "Found" or "NotFound" or "Narrow" or "NarrowMenu" or "NarrowFound")
            FillQueue();
        if (name is "Live")
        {
            var stream = _host.Fetcher.LookUpAsync(Live, false, _host.Queue.Options, CancellationToken.None).GetAwaiter().GetResult();
            _host.Add([_host.Queue.MakeJob(stream, new DownloadChoice { MaxHeight = 1080 }, null)]);
            for (var i = 0; i < 100 && !(_host.Queue.Jobs[0].Id is var id && _host.Queue.Progress(id)?.Bytes > 0); i++) Thread.Sleep(50);
        }
        if (name is "Later")
            _host.Settings.Change(s => (s.OnlySubtitles, s.StartAt) = (true, DateTimeOffset.Now.Date.AddDays(1).AddHours(7)));
        // Not in front: nobody should lose the keyboard to a test.
        var window = new MainWindow(_host) { ShowActivated = false };
        if (name is "Narrow" or "NarrowMenu" or "NarrowFound")
            window.Width = 560;
        if (name is "Smallest")
            (window.Width, window.Height) = (window.MinWidth, window.MinHeight);
        window.Show();
        settle();
        switch (name)
        {
            case "Video": window.AddText(Elephants, typed: false); break;
            case "Audio":
                _host.Settings.Change(s => s.AudioOnly = true);
                window.AddText(Elephants, typed: false);
                break;
            case "Part":
                window.AddText(Elephants, typed: false);
                settle();
                Press(Find<Wpf.Ui.Controls.Button>(window).First(b => b.Content as string == "Only a part"));
                break;
            case "List": window.AddText(Films, typed: false); break;
            case "More":
                _host.Settings.SavePreset("Evening");
                window.SettingsChanged();
                Find<ChoicesCard>(window).First().ShowMore(open: true);
                break;
            case "Helpers": window.AddText(Elephants, typed: false); break;
            case "Found" or "NotFound" or "NarrowFound": ((System.Windows.Controls.TextBox)window.FindName("SearchBox")).Text = name is not "NotFound" ? "caminandes" : "sintel"; break;
            case "Search": window.Search("open film"); break;
            case "Many": window.AddText(string.Join('\n', Enumerable.Range(1, 12).Select(n => "https://videos.example/" + n)), typed: false); break;
            case "Failed": window.AddText(Gone, typed: false); window.AddText(Gone + "-too", typed: false); break;
            case "Live": window.AddText(Live, typed: false); break;
            case "NarrowMenu": Press((System.Windows.Controls.Primitives.ButtonBase)window.FindName("MenuButton")); break;
            case "HelpersOpen":
                window.Open("Sites");
                settle();
                Press(Find<Wpf.Ui.Controls.Button>(window).Single(b => b.IsVisible && System.Windows.Automation.AutomationProperties.GetName(b) == "yt-dlp, FFmpeg, and Deno"));
                break;
            case "General" or "Downloading" or "Files" or "Sites" or "About": window.Open(name); break;
        }

        settle();
        return window;
    }

    /// <summary>The pictures of the other systems are mostly drawn on Windows, whose paths would look odd there.</summary>
    internal static void ShowTheirFolder(DependencyObject window)
    {
        foreach (var text in Find<System.Windows.Controls.TextBlock>(window).Where(t => t.Text.EndsWith(@"…\Downloads", StringComparison.Ordinal)).ToList())
            text.Text = "~/Downloads";
        if (window is not StartWindow) return;
        foreach (var text in Find<System.Windows.Controls.TextBlock>(window).Where(t => t.Text.Contains("odddownloader-look", StringComparison.Ordinal)).ToList())
            text.Text = "/Users/alex/Downloads";
    }

    internal static void Press(System.Windows.Controls.Primitives.ButtonBase button) => button.RaiseEvent(new RoutedEventArgs(System.Windows.Controls.Primitives.ButtonBase.ClickEvent));

    internal static IEnumerable<T> Find<T>(DependencyObject from) where T : DependencyObject
    {
        for (int i = 0; i < System.Windows.Media.VisualTreeHelper.GetChildrenCount(from); i++)
        {
            var child = System.Windows.Media.VisualTreeHelper.GetChild(from, i);
            if (child is T found)
                yield return found;
            foreach (var deeper in Find<T>(child))
                yield return deeper;
        }
    }

    public void Dispose()
    {
        _host.Queue.CloseAsync().Wait(TimeSpan.FromSeconds(5));
        _host.Dispose();
        try { Directory.Delete(_folder, recursive: true); }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException) { }
    }
}
