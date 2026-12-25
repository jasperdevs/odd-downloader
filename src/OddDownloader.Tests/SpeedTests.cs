using System.Diagnostics;
using System.Text.Json;
using OddDownloader.Engine.Media;
using OddDownloader.Engine.Queue;
using OddDownloader.Engine.Tools;
using OddDownloader.Engine.YtDlp;

namespace OddDownloader.Tests;

/// <summary>That the main job can't get slow unnoticed, and what is written in docs-internal/SPEED.md.</summary>
public sealed class SpeedTests(ITestOutputHelper output)
{
    private static CancellationToken Stop => TestContext.Current.CancellationToken;

    private static string Channel(int videos) => JsonSerializer.Serialize(new
    {
        _type = "playlist", id = "l", title = "All", extractor_key = "T", webpage_url = "https://a.example/l",
        entries = Enumerable.Range(0, videos).Select(i => new
        {
            _type = "url", ie_key = "T", id = "id" + i, url = "https://a.example/watch?v=" + i, title = "A film with a title of the usual length, number " + i, duration = i,
            thumbnails = new[] { new { url = $"https://i.example/{i}/1.jpg", height = 94, width = 168 }, new { url = $"https://i.example/{i}/2.jpg", height = 188, width = 336 } },
            view_count = 5, description = new string('d', 200),
        }),
    });

    /// <summary>With an answer that is there at once, only our own work is left. There is much room here for slow machines.</summary>
    [Fact]
    public void AChannelWith5000VideosIsReadAtOnce()
    {
        var channel = Channel(5000);
        var watch = Stopwatch.StartNew();
        Assert.Equal(5000, MediaInfo.Parse(channel).Entries.Count);
        Assert.InRange(watch.Elapsed.TotalSeconds, 0, 1);
    }

    /// <summary>
    /// The main job as the window does it, beside yt-dlp by itself, with a real yt-dlp. Set ODDDOWNLOADER_SPEED to a
    /// folder with helpers (the data folder of an OddDownloader), a bar, and a link. scripts/try/server.py makes links.
    /// </summary>
    [Fact]
    public async Task BesideYtDlpByItself()
    {
        if (Environment.GetEnvironmentVariable("ODDDOWNLOADER_SPEED")?.Split('|') is not [var data, var link]) { Assert.Skip("Only when it is asked for."); return; }
        var folder = Directory.CreateTempSubdirectory("odd-downloader-speed-").FullName;
        try
        {
            using var runner = new ProgramRunner();
            var web = new Web();
            var tools = new ToolStore(Path.Combine(data, "tools"), new ToolSources(web), web, runner);
            var fetcher = new Fetcher(tools, runner, folder) { StaysReady = true };
            var options = new EngineOptions { Folder = Path.Combine(folder, "ours") };
            var (ytDlp, ffmpeg) = (tools.Program(Tool.YtDlp)!, Path.GetDirectoryName(tools.Program(Tool.Ffmpeg)!)!);
            var times = new SortedDictionary<string, List<double>>();
            async Task Time(string what, Func<Task> work)
            {
                var watch = Stopwatch.StartNew();
                await work();
                if (!times.TryGetValue(what, out var all)) times[what] = all = [];
                all.Add(watch.Elapsed.TotalMilliseconds);
            }
            async Task Alone(params string[] arguments) => Assert.Equal(0, (await runner.RunAsync(ytDlp, ["--ignore-config", "--ffmpeg-location", ffmpeg, .. arguments, link], null, Stop)).ExitCode);

            for (var turn = 0; turn < 8; turn++)
            {
                // The first turn only wakes everything up.
                if (turn == 1) times.Clear();
                await Time("1 what there is, yt-dlp by itself", () => Alone("--dump-single-json"));
                await Time("3 the download, yt-dlp by itself", () => Alone("--paths", Path.Combine(folder, "alone" + turn)));
                await Time("4 the MP3, yt-dlp by itself", () => Alone("--paths", Path.Combine(folder, "alone-sound" + turn), "-x", "--audio-format", "mp3"));

                // Somebody comes to the window, pastes the link, looks at the choices, and takes one.
                await fetcher.GetReadyAsync();
                await Task.Delay(1500, Stop);
                MediaInfo? info = null;
                await Time("1 what there is, OddDownloader", async () => info = await fetcher.LookUpAsync(link, false, options, Stop));
                foreach (var sound in (bool[])[false, true])
                {
                    await fetcher.GetReadyAsync();
                    await Task.Delay(1500, Stop);
                    using var queue = new DownloadQueue(fetcher, Path.Combine(folder, "list" + turn + sound), options with { Details = false, Chapters = false, Cover = false });
                    var over = new TaskCompletionSource<Job>();
                    queue.Ended += over.SetResult;
                    await Time(sound ? "4 the MP3, OddDownloader" : "3 the download, OddDownloader", async () =>
                    {
                        queue.Add([queue.MakeJob(info!, new DownloadChoice { AudioOnly = sound }, null)]);
                        Assert.Equal(JobState.Done, (await over.Task.WaitAsync(TimeSpan.FromMinutes(1), Stop)).State);
                    });
                }
            }
            foreach (var (what, all) in times) output.WriteLine($"{what,-40} {all.Order().ElementAt(all.Count / 2),6:0} ms   {string.Join(", ", all.Select(t => t.ToString("0")))}");
        }
        finally { Directory.Delete(folder, recursive: true); }
    }
}
