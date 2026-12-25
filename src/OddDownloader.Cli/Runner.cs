using System.IO;
using System.Net.Http;
using System.Text;
using System.Text.Encodings.Web;
using System.Text.Json;
using OddDownloader.Engine;
using OddDownloader.Engine.Media;
using OddDownloader.Engine.Queue;
using OddDownloader.Engine.Tools;
using OddDownloader.Engine.YtDlp;

namespace OddDownloader.Cli;

/// <summary>The command line. On Windows a program of its own; on Linux and macOS also "OddDownloader cli".</summary>
internal static class Runner
{
    public static async Task<int> RunAsync(string[] args)
    {
        Console.OutputEncoding = new UTF8Encoding(false);
        CommandLine line;
        try { line = CommandLine.Read(args); }
        catch (FormatException e) { Console.Error.WriteLine(e.Message); return 2; }

        using var stop = new CancellationTokenSource();
        Console.CancelKeyPress += (_, e) => { e.Cancel = true; stop.Cancel(); };

        switch (line.Command)
        {
            case Command.Help: Console.WriteLine(CommandLine.Help); return 0;
            case Command.Version: Console.WriteLine(typeof(CommandLine).Assembly.GetName().Version?.ToString(3)); return 0;
        }

        var web = new Web();
        var runner = new ProgramRunner();
        var tools = new ToolStore(AppFolders.Tools, new ToolSources(web), web, runner);
        var screen = new Screen(line.Quiet);

        try
        {
            if (line.Command == Command.GoBack)
            {
                var done = tools.GoBack(Tool.YtDlp);
                Console.WriteLine(done ? "yt-dlp is back at " + tools.State(Tool.YtDlp).Current : "There is no earlier yt-dlp to go back to.");
                return done ? 0 : 1;
            }

            if (line.Command == Command.Update)
            {
                foreach (var tool in Enum.GetValues<Tool>())
                {
                    var isNew = await tools.UpdateAsync(tool, daily: false, screen.Tool, stop.Token);
                    screen.Clear();
                    Console.WriteLine($"{Screen.Name(tool)} {tools.State(tool).Current}{(isNew ? "" : " is the newest")}");
                }
                return 0;
            }

            var options = new EngineOptions
            {
                Folder = Path.GetFullPath(line.Folder ?? AppFolders.Downloads),
                AtOnce = line.AtOnce ?? 2,
                SpeedLimit = line.SpeedLimit,
                SignInBrowser = line.Browser,
                Subtitles = line.Subtitles.Count > 0,
                SubtitleLanguages = line.Subtitles,
            };
            var fetcher = new Fetcher(tools, runner, AppFolders.Data);
            fetcher.ToolLoading += screen.Tool;

            // A queue of its own: the window may be open at the same time and has its own list.
            var queue = new DownloadQueue(fetcher, Path.Combine(AppFolders.Data, "command-line"), options);
            foreach (var old in queue.Jobs) queue.Remove(old.Id);

            var failed = 0;
            var jobs = new List<Job>();
            foreach (var link in line.Links)
            {
                try
                {
                    screen.Line("Looking at " + link);
                    var info = await fetcher.LookUpAsync(link, line.WholeList, options, stop.Token);
                    screen.Clear();
                    if (line.Command == Command.Info) { Say(info, line.Json); continue; }
                    if (info.Live == LiveState.LiveNow) throw new FetchException(new Failure(FailureKind.LiveNow, Remedy.WaitUntilOver, link));

                    if (info.IsList)
                    {
                        var wanted = line.Items is null ? null : ItemNumbers.Read(line.Items);
                        jobs.AddRange(queue.MakeJobs(info, [.. info.Entries.Where(e => wanted is null || wanted.Contains(e.Number))], line.Choice));
                    }
                    else
                    {
                        var missing = line.Choice.Part?.Chapters.FirstOrDefault(c => info.Chapters.All(k => k.Title != c));
                        if (missing is not null)
                        {
                            Console.Error.WriteLine(info.Chapters.Count == 0 ? "This video has no chapters." : $"There is no chapter \"{missing}\". There are: {string.Join(", ", info.Chapters.Select(c => c.Title))}");
                            failed++;
                            continue;
                        }
                        var offer = line.Choice.AudioOnly
                            ? ChoiceMaker.AudioOffers(info).FirstOrDefault(o => o.Choice.Audio == line.Choice.Audio)
                            : ChoiceMaker.VideoOffers(info).FirstOrDefault(o => o.Height is null || o.Height <= (line.Choice.MaxHeight ?? int.MaxValue));
                        jobs.Add(queue.MakeJob(info, line.Choice, offer?.Bytes is { } bytes ? (long)(bytes * ChoiceMaker.PartShare(info, line.Choice.Part)) : null));
                    }
                }
                catch (FetchException e) { screen.Clear(); Say(e.Failure, link); failed++; }
            }

            if (line.Command == Command.Info) return failed > 0 ? 1 : 0;

            if (!line.Again)
            {
                foreach (var job in jobs.ToList())
                    if (queue.AlreadyThere(job.Key) is { } there)
                    {
                        screen.Line("Already there: " + there, keep: true);
                        jobs.Remove(job);
                    }
            }

            if (jobs.Count > 0)
            {
                var left = jobs.Count;
                var finished = new TaskCompletionSource();
                queue.Progressed += (id, p) => screen.Job(jobs.FirstOrDefault(j => j.Id == id)?.Title ?? "", p, jobs.Count - left + 1, jobs.Count);
                queue.Ended += job =>
                {
                    screen.Clear();
                    if (job.State == JobState.Done) foreach (var file in job.Files) Console.WriteLine(file);
                    else { Say(new Failure(job.Failure ?? FailureKind.Unknown, job.Remedy, job.FailureDetail), job.Title); Interlocked.Increment(ref failed); }
                    if (Interlocked.Decrement(ref left) == 0) finished.TrySetResult();
                };
                queue.Add(jobs);
                try { await finished.Task.WaitAsync(stop.Token); }
                catch (OperationCanceledException)
                {
                    await queue.CloseAsync();
                    foreach (var job in queue.Jobs) queue.Remove(job.Id);
                    throw;
                }
                await queue.CloseAsync();
            }
            return failed > 0 ? 1 : 0;
        }
        catch (OperationCanceledException) { screen.Clear(); Console.Error.WriteLine("Stopped."); return 130; }
        catch (FetchException e) { screen.Clear(); Say(e.Failure, ""); return 1; }
        catch (Exception e) when (e is ToolException or HttpRequestException or IOException or UnauthorizedAccessException)
        {
            screen.Clear();
            Console.Error.WriteLine("This did not work: " + e.Message);
            return 1;
        }
    }

    private static void Say(object what, object about)
    {
        if (what is Failure failure)
        {
            var (title, help) = FailureWords.Say(failure.Kind);
            Console.Error.WriteLine($"{title}{(about is string { Length: > 0 } link ? ": " + link : "")}");
            if (help.Length > 0) Console.Error.WriteLine("  " + help);
            if (failure.Detail.Length > 0) Console.Error.WriteLine("  " + failure.Detail);
            return;
        }

        var info = (MediaInfo)what;
        if (about is true)
        {
            using var buffer = new MemoryStream();
            using (var json = new Utf8JsonWriter(buffer, new JsonWriterOptions { Indented = true, Encoder = JavaScriptEncoder.UnsafeRelaxedJsonEscaping }))
            {
                json.WriteStartObject();
                json.WriteString("title", info.Title);
                json.WriteString("link", info.Link);
                json.WriteString("site", info.Site);
                json.WriteString("by", info.Uploader);
                if (info.Seconds is { } seconds) json.WriteNumber("seconds", seconds);
                json.WriteString("live", info.Live.ToString());
                if (info.IsList)
                {
                    json.WriteStartArray("videos");
                    foreach (var entry in info.Entries)
                    {
                        json.WriteStartObject();
                        json.WriteNumber("number", entry.Number);
                        json.WriteString("title", entry.Title);
                        json.WriteString("link", entry.Link.Length > 0 ? entry.Link : info.Link);
                        if (entry.Seconds is { } length) json.WriteNumber("seconds", length);
                        json.WriteEndObject();
                    }
                    json.WriteEndArray();
                }
                else
                {
                    json.WriteStartArray("qualities");
                    foreach (var offer in ChoiceMaker.VideoOffers(info))
                    {
                        json.WriteStartObject();
                        if (offer.Height is { } height) json.WriteNumber("height", height);
                        if (offer.FramesPerSecond is { } frames) json.WriteNumber("framesPerSecond", frames);
                        json.WriteString("codec", offer.Codec);
                        if (offer.Bytes is { } bytes) json.WriteNumber("bytes", bytes);
                        json.WriteBoolean("playsEverywhere", offer.PlaysEverywhere);
                        json.WriteEndObject();
                    }
                    json.WriteEndArray();
                    json.WriteStartArray("chapters");
                    foreach (var chapter in info.Chapters)
                    {
                        json.WriteStartObject();
                        json.WriteString("title", chapter.Title);
                        json.WriteNumber("start", chapter.Start);
                        json.WriteNumber("end", chapter.End);
                        json.WriteEndObject();
                    }
                    json.WriteEndArray();
                    json.WriteStartArray("subtitles");
                    foreach (var language in info.SubtitleLanguages) json.WriteStringValue(language);
                    json.WriteEndArray();
                }
                json.WriteEndObject();
            }
            Console.WriteLine(Encoding.UTF8.GetString(buffer.ToArray()));
            return;
        }

        Console.WriteLine(info.Title);
        var parts = new[] { info.Uploader, info.Site, info.Seconds is { } s ? Times.Say(s) : "", info.IsList ? info.Entries.Count + " videos" : "" }.Where(p => p.Length > 0);
        Console.WriteLine("  " + string.Join(" · ", parts));
        foreach (var entry in info.Entries) Console.WriteLine($"  {entry.Number,4}  {entry.Title}{(entry.Seconds is { } l ? "  " + Times.Say(l) : "")}");
        foreach (var offer in ChoiceMaker.VideoOffers(info))
            Console.WriteLine($"  {(offer.Height is { } h ? h + "p" : "Video"),-7}{(offer.FramesPerSecond is > 30 ? offer.FramesPerSecond + " fps" : ""),-8}{offer.Codec,-7}{(offer.Bytes is { } b ? (offer.SizeIsGuess ? "about " : "") + Engine.Media.Sizes.Say(b) : "")}{(offer.PlaysEverywhere ? "" : "  may not play on older devices")}");
        foreach (var chapter in info.Chapters) Console.WriteLine($"  {Times.Say(chapter.Start),7}  {chapter.Title}");
    }
}
