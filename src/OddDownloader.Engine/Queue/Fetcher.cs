using System.Text.Json;
using OddDownloader.Engine.Files;
using OddDownloader.Engine.Links;
using OddDownloader.Engine.Media;
using OddDownloader.Engine.Tools;
using OddDownloader.Engine.YtDlp;

namespace OddDownloader.Engine.Queue;

/// <summary>A link that did not work, with the reason.</summary>
public sealed class FetchException(Failure failure) : Exception(failure.Kind + ": " + failure.Detail)
{
    public Failure Failure => failure;
}

/// <summary>
/// Looks links up and downloads them with yt-dlp. When a site has changed it gets a newer yt-dlp by itself, and when
/// a new yt-dlp is the one that fails it goes back to the one before.
/// </summary>
public sealed class Fetcher(ToolStore tools, IProgramRunner runner, string dataFolder, TimeProvider? clock = null)
{
    private static readonly TimeSpan BetweenRepairs = TimeSpan.FromHours(3);
    private static readonly TimeSpan LongestLookup = TimeSpan.FromMinutes(6), LongestSearch = TimeSpan.FromMinutes(1);
    private readonly TimeProvider _clock = clock ?? TimeProvider.System;
    private readonly Answers _answers = new(clock ?? TimeProvider.System);
    private readonly SemaphoreSlim _repair = new(1, 1);
    private DateTimeOffset _repairedAt = DateTimeOffset.MinValue;

    /// <summary>Raised on any thread while a helper is being fetched.</summary>
    public event Action<ToolProgress>? ToolLoading;

    public ToolStore Tools => tools;

    /// <summary>After a link was looked up it is mostly downloaded. With this, yt-dlp is started for that meanwhile.</summary>
    public bool StaysReady { get; init; }

    /// <summary>For when a link is likely to come soon: starts yt-dlp ahead, if it is there.</summary>
    public Task GetReadyAsync() => Task.Run(() =>
    {
        if (tools.Program(Tool.YtDlp) is { } program) runner.Prepare(program);
    });

    /// <summary>What the link leads to.</summary>
    public async Task<MediaInfo> LookUpAsync(string link, bool wholeList, EngineOptions options, CancellationToken stop)
    {
        if (!LinkReader.TryClean(link, out var clean)) throw new FetchException(new Failure(FailureKind.BadLink, Remedy.None, link));
        string? answer = null;
        var info = await WithCareAsync(clean, options, async (program, setup, ct) =>
        {
            using var limit = CancellationTokenSource.CreateLinkedTokenSource(ct);
            limit.CancelAfter(LongestLookup);
            RunResult result;
            try
            {
                var looking = runner.RunAsync(program, YtDlpArgs.Probe(clean, setup, wholeList), null, limit.Token);
                if (StaysReady) _ = Task.Run(() => runner.Prepare(program), CancellationToken.None);
                result = await looking.ConfigureAwait(false);
            }
            catch (OperationCanceledException) when (!ct.IsCancellationRequested) { return (null, new Failure(FailureKind.NoNetwork, Remedy.TryAgain, "No answer in time.")); }

            var json = result.Output.LastOrDefault(line => line.StartsWith('{'));
            if (json is not null)
            {
                answer = json;
                try { return (MediaInfo.Parse(json), null); }
                catch (Exception e) when (e is JsonException or InvalidOperationException) { return ((MediaInfo?)null, new Failure(FailureKind.SiteChanged, Remedy.UpdateHelpers, e.Message)); }
            }
            return (null, FailureReader.Read(result.Errors));
        }, stop).ConfigureAwait(false);

        if (info.Link.Length == 0) info = info with { Link = clean };
        if (info.OnlyProtected) throw new FetchException(new Failure(FailureKind.Protected, Remedy.None, "Every format has DRM."));
        if (info.IsList && info.Entries.Count > 0 && info.Entries.Count <= 12 && info.Entries.All(e => e.IsList))
            info = await OpenTabsAsync(info, options, stop).ConfigureAwait(false);
        if (info is { IsList: true, Entries.Count: 0 }) throw new FetchException(new Failure(FailureKind.NothingThere, Remedy.None, "An empty list."));
        if (info is { IsList: false, Formats.Count: 0, Live: LiveState.NotStarted }) throw new FetchException(new Failure(FailureKind.NotStarted, Remedy.TryLater, "Not started yet."));

        // A list of one is a video: a post with a single clip.
        if (info.IsList && info.Entries is [{ IsList: false, Link.Length: > 0 } only] && only.Link != clean)
            return await LookUpAsync(only.Link, false, options, stop).ConfigureAwait(false);
        if (!info.IsList && options.SignInBrowser is null) _answers.Keep(info.Link, answer!);
        return info;
    }

    /// <summary>What a site finds for these words, as a list.</summary>
    public async Task<MediaInfo> SearchAsync(string words, string site, int most, EngineOptions options, CancellationToken stop) =>
        await WithCareAsync("https://" + site + ".com/", options, async (program, setup, ct) =>
        {
            using var limit = CancellationTokenSource.CreateLinkedTokenSource(ct);
            limit.CancelAfter(LongestSearch);
            RunResult result;
            // A search shows the same to everyone, so no sign-in is sent along.
            try { result = await runner.RunAsync(program, YtDlpArgs.Search(words, site, most, setup with { CookiesFromBrowser = null }), null, limit.Token).ConfigureAwait(false); }
            catch (OperationCanceledException) when (!ct.IsCancellationRequested) { return (null, new Failure(FailureKind.NoNetwork, Remedy.TryAgain, "No answer in time.")); }
            if (result.Output.LastOrDefault(line => line.StartsWith('{')) is not { } json) return ((MediaInfo?)null, FailureReader.Read(result.Errors));
            try { var found = MediaInfo.Parse(json); return (found with { Entries = [.. found.Entries.Where(e => !e.IsList && e.Link.Length > 0)] }, null); }
            catch (Exception e) when (e is JsonException or InvalidOperationException) { return (null, new Failure(FailureKind.SiteChanged, Remedy.UpdateHelpers, e.Message)); }
        }, stop, needsDeno: false).ConfigureAwait(false);

    /// <summary>The front page of a channel holds its tabs (Videos, Shorts). What people want is what is on them.</summary>
    private async Task<MediaInfo> OpenTabsAsync(MediaInfo info, EngineOptions options, CancellationToken stop)
    {
        var all = new List<MediaEntry>();
        var seen = new HashSet<string>(StringComparer.Ordinal);
        foreach (var tab in info.Entries)
        {
            try
            {
                var inside = await LookUpAsync(tab.Link, true, options, stop).ConfigureAwait(false);
                foreach (var entry in inside.Entries)
                    if (!entry.IsList && entry.Link.Length > 0 && seen.Add(entry.Link)) all.Add(entry with { Number = all.Count + 1 });
            }
            catch (FetchException) { /* A tab with nothing on it. */ }
        }
        return info with { Entries = all };
    }

    /// <summary>Downloads one job into place, or gives a file that is here another form.</summary>
    public async Task<Outcome> DownloadAsync(Job job, EngineOptions options, Action<JobProgress>? report, CancellationToken stop)
    {
        try { Directory.CreateDirectory(job.Folder); }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException or ArgumentException or NotSupportedException)
        {
            throw new FetchException(new Failure(FailureKind.CannotWrite, Remedy.ChooseFolder, e.Message));
        }

        var work = WorkFolder(job);
        Directory.CreateDirectory(work);
        CheckSpace(job, work);

        if (!tools.IsReady(Tool.Ffmpeg)) report?.Invoke(new JobProgress(Step.Loading, null, 0, null, null, "helpers"));
        await NeedAsync(Tool.Ffmpeg, stop).ConfigureAwait(false);

        if (job.Source is not null) return await ConvertAsync(job, work, report, stop).ConfigureAwait(false);

        var note = "";
        List<FinishedFile> files;
        // The rest of a recording: it was ended, or the computer went off. The stream itself has gone on, so that is all there is of it.
        if (job.Live && Recorded(work) is { } before) files = [await KeepAsync(job, before, work, report, stop).ConfigureAwait(false)];
        else if (job.Stopped) throw new FetchException(new Failure(FailureKind.NothingRecorded, Remedy.TryAgain, ""));
        else files = await WithCareAsync(job.Link, options, async (program, setup, ct) =>
        {
            using var watch = job.Live ? WatchRecording(work, report) : null;
            var finished = new List<FinishedFile>();
            var meter = new ProgressMeter(job.ExpectedBytes);
            var request = new DownloadRequest
            {
                Link = job.Link,
                ListItem = job.ListItem,
                WorkFolder = work,
                Choice = job.Pick is { } pick ? job.Choice with { MaxHeight = pick } : job.Choice,
                Live = job.Live,
                EmbedDetails = options.Details,
                EmbedChapters = options.Chapters,
                EmbedCover = options.Cover,
                EmbedSubtitles = options.Subtitles,
                SubtitleFiles = options.SubtitleFiles,
                AutoSubtitles = options.AutoSubtitles,
                SubtitleLanguages = options.SubtitleLanguages,
                SpeedLimit = options.SpeedLimit,
            };
            // Nobody has written any of these for something that is happening now.
            if (job.Live) request = request with { EmbedSubtitles = false, SubtitleFiles = false, Choice = request.Choice with { Sponsors = SponsorParts.Keep } };
            note = "";
            // They are for the whole video, and would come at the wrong moments.
            if ((request.EmbedSubtitles || request.SubtitleFiles) && request.Choice is { AudioOnly: false, OnlySubtitles: false, Part.IsEmpty: false })
                (request, note) = (request with { EmbedSubtitles = false, SubtitleFiles = false }, "Subtitles were left out, because this is only a part.");

            void Read(string line)
            {
                if (OutputReader.TryLoad(line, out var load))
                {
                    if (job.Live) return;
                    meter.Add(load);
                    report?.Invoke(new JobProgress(Step.Loading, meter.Share, meter.Bytes, meter.BytesPerSecond, meter.SecondsLeft));
                }
                else if (OutputReader.TryStep(line, out var step, out var started))
                {
                    if (started) report?.Invoke(new JobProgress(step, meter.Share, meter.Bytes, null, null));
                }
                else if (OutputReader.TryFile(line, out var file) && file is not null)
                {
                    lock (finished) finished.Add(file);
                }
            }

            void OnlyThoseThere()
            {
                lock (finished)
                {
                    if (request.Choice.OnlySubtitles && finished is [var about, ..])
                    {
                        finished.Clear();
                        finished.AddRange(Directory.GetFiles(work, "*.srt").Order(StringComparer.Ordinal).Select(f => about with { Path = f }));
                    }
                    finished.RemoveAll(f => !File.Exists(f.Path));
                }
            }

            var has = "";
            if (request.Choice.OnlySubtitles && job.ListItem is null && _answers.Find(job.Link) is { } said)
            {
                var there = MediaInfo.Parse(said).SubtitleLanguages;
                has = there.Count > 0 ? " This video has: " + string.Join(", ", there.Take(40)) + "." : " This video has none that somebody wrote.";
            }

            // The site was asked a moment ago. When that is not good enough, it is asked again below.
            if (job.ListItem is null && options.SignInBrowser is null && _answers.Find(job.Link) is { } answer && await WriteAsync(answer, work, ct).ConfigureAwait(false) is { } file)
            {
                try
                {
                    var quick = await runner.RunAsync(program, YtDlpArgs.Download(request with { AnswerFile = file }, setup), Read, ct, keepOutput: false).ConfigureAwait(false);
                    OnlyThoseThere();
                    if (finished.Count > 0 && quick.ExitCode == 0) return (finished, null);
                }
                finally { try { File.Delete(file); } catch (Exception e) when (e is IOException or UnauthorizedAccessException) { } }
                _answers.Forget(job.Link);
                lock (finished) finished.Clear();
            }

            RunResult result;
            while (true)
            {
                result = await runner.RunAsync(program, YtDlpArgs.Download(request, setup), Read, ct, keepOutput: false).ConfigureAwait(false);
                OnlyThoseThere();
                if (finished.Count > 0 && result.ExitCode == 0) return (finished, null);
                // The video is worth more than what comes with it.
                bool About(string what) => result.Errors.Any(line => line.StartsWith("ERROR:", StringComparison.Ordinal) && line.Contains(what, StringComparison.OrdinalIgnoreCase));
                if (request.Choice.Sponsors != SponsorParts.Keep && About("SponsorBlock"))
                    (request, note) = (request with { Choice = request.Choice with { Sponsors = SponsorParts.Keep } }, "SponsorBlock did not answer, so the sponsor parts are still in it.");
                else if ((request.EmbedSubtitles || request.SubtitleFiles) && About("subtitle"))
                    (request, note) = (request with { EmbedSubtitles = false, SubtitleFiles = false }, "The site did not give the subtitles.");
                else break;
                lock (finished) finished.Clear();
            }
            // The stream broke off. What came before is worth keeping, and trying again would only get what comes later.
            watch?.Dispose();
            if (job.Live && Recorded(work) is { } part) return ([await KeepAsync(job, part, work, report, ct).ConfigureAwait(false)], null);
            if (result.ExitCode == 0 && request.Choice.OnlySubtitles) return (null, new Failure(FailureKind.NoSubtitles, Remedy.None, "Looked for: " + string.Join(", ", request.SubtitleLanguages) + "." + has));
            // The one thing that makes yt-dlp end well without a file is our filter for streams that are still running.
            if (result.ExitCode == 0) return (null, new Failure(FailureKind.LiveNow, Remedy.WaitUntilOver, "Still live."));
            return ((List<FinishedFile>?)null, FailureReader.Read(result.Errors));
        }, stop).ConfigureAwait(false);

        // Of the kind that was asked for, also where a site has only another one. Whoever passes on options for that knows best.
        if (!job.Choice.AudioOnly && !job.Choice.OnlySubtitles && !job.Choice.More.Any(Shapes.Contains))
        {
            var wanted = ChoiceMaker.Extension(job.Choice);
            for (var i = 0; i < files.Count; i++)
            {
                if (Path.GetExtension(files[i].Path).Equals(wanted, StringComparison.OrdinalIgnoreCase)) continue;
                try
                {
                    var made = Path.Combine(work, Path.GetFileNameWithoutExtension(files[i].Path) + "-made" + wanted);
                    var parts = await Converter.RunAsync(runner, tools.Program(Tool.Ffmpeg)!, files[i].Path, made, job.Choice, everywhere: false,
                        share => report?.Invoke(new JobProgress(Step.Converting, share, 0, null, null)), stop).ConfigureAwait(false);
                    files[i] = files[i] with { Path = made, Size = files[i].Size ?? parts.Size };
                }
                // The file is good, only not of this kind.
                catch (IOException e) when (!IsDiskFull(e)) { note = "It could not be converted, so it stays as the site has it."; }
            }
        }

        report?.Invoke(new JobProgress(Step.Finishing, 0.99, 0, null, null));
        // Many small sites do not say how large the picture is, so the file is asked.
        if (job.Choice is { AudioOnly: false, OnlySubtitles: false } && files[0].Size is null)
        {
            try { files[0] = files[0] with { Size = (await Converter.LookAsync(runner, tools.Program(Tool.Ffmpeg)!, files[0].Path, stop).ConfigureAwait(false)).Size }; }
            catch (Exception e) when (e is IOException or System.ComponentModel.Win32Exception) { }
        }
        if (note.Length == 0 && files[0].Date.Length == 0 && NamePattern.Uses(options.Names, "date")) note = "The site gives no date for this one, so the name has none.";
        var placed = await Task.Run(() => Place(job, files, options, stop), stop).ConfigureAwait(false);
        Forget(job);
        tools.Prove(Tool.Ffmpeg);
        return new Outcome(placed, files[0].Size, note);
    }

    // ── Streams that are live ────────────────────────────────────

    /// <summary>What there is of a recording that did not come to its end, or null.</summary>
    private static string? Recorded(string work) => new DirectoryInfo(work).EnumerateFiles()
        .Where(f => f.Extension is ".part" or ".mp4" or ".mkv" or ".webm" or ".ts" or ".m4a" && !f.Name.StartsWith("kept.", StringComparison.Ordinal) && !f.Name.Contains(".temp.", StringComparison.Ordinal))
        .Select(f => (f.FullName, Length: RealLength(f.FullName))).Where(f => f.Length > 0).OrderByDescending(f => f.Length).Select(f => f.FullName).FirstOrDefault();

    /// <summary>The folder does not know how large a file is that is still being written.</summary>
    private static long RealLength(string file)
    {
        try { using var open = new FileStream(file, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete); return open.Length; }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException) { return 0; }
    }

    /// <summary>FFmpeg does the recording and says little, so its file shows how far it is.</summary>
    private static Timer WatchRecording(string work, Action<JobProgress>? report)
    {
        long begun = 0;
        return new Timer(_ =>
        {
            try
            {
                var bytes = Recorded(work) is { } file ? RealLength(file) : 0;
                if (bytes > 0 && begun == 0) begun = System.Diagnostics.Stopwatch.GetTimestamp();
                report?.Invoke(new JobProgress(Step.Recording, null, bytes, null, null) { Recorded = begun == 0 ? null : System.Diagnostics.Stopwatch.GetElapsedTime(begun).TotalSeconds });
            }
            catch (Exception e) when (e is IOException or UnauthorizedAccessException) { /* The folder is gone, because it is over. */ }
        }, null, TimeSpan.FromSeconds(1), TimeSpan.FromSeconds(1));
    }

    /// <summary>Makes the file that was asked for of what was recorded.</summary>
    private async Task<FinishedFile> KeepAsync(Job job, string recorded, string work, Action<JobProgress>? report, CancellationToken stop)
    {
        report?.Invoke(new JobProgress(Step.Converting, null, 0, null, null));
        var program = tools.Program(Tool.Ffmpeg)!;
        FileParts parts;
        try { parts = await Converter.LookAsync(runner, program, recorded, stop).ConfigureAwait(false); }
        catch (IOException e) { throw new FetchException(new Failure(FailureKind.NothingRecorded, Remedy.TryAgain, e.Message)); }
        var choice = job.Choice.AudioOnly || parts.Video.Length > 0 ? job.Choice : job.Choice with { AudioOnly = true, Audio = AudioKind.Original };
        var kind = ChoiceMaker.Extension(choice) is { Length: > 0 } known ? known : parts.Audio switch { "aac" => ".m4a", "mp3" => ".mp3", "opus" => ".opus", _ => ".mka" };
        var made = Path.Combine(work, "kept" + kind);
        try { parts = await Converter.RunAsync(runner, program, recorded, made, choice, everywhere: false, share => report?.Invoke(new JobProgress(Step.Converting, share, 0, null, null)), stop).ConfigureAwait(false); }
        catch (IOException e) when (IsDiskFull(e) || e.Message.Contains("No space left", StringComparison.OrdinalIgnoreCase)) { throw new FetchException(new Failure(FailureKind.DiskFull, Remedy.FreeSpace, e.Message)); }
        catch (IOException e) { throw new FetchException(new Failure(FailureKind.CannotConvert, Remedy.TryAgain, e.Message)); }
        return new FinishedFile(made, job.Title, "", null, null, job.MediaId, null) { Site = job.Site, Size = parts.Size, Date = DateTime.Now.ToString("yyyyMMdd", System.Globalization.CultureInfo.InvariantCulture) };
    }

    /// <summary>Options that say what kind of file it becomes.</summary>
    private static readonly HashSet<string> Shapes = ["--remux-video", "--recode-video", "--merge-output-format"];

    private async Task<Outcome> ConvertAsync(Job job, string work, Action<JobProgress>? report, CancellationToken stop)
    {
        if (!File.Exists(job.Source)) throw new FetchException(new Failure(FailureKind.FileGone, Remedy.None, "It is not there any more: " + job.Source));
        var extension = ChoiceMaker.Extension(job.Choice);
        var made = Path.Combine(work, "made" + extension);
        FileParts parts;
        try
        {
            report?.Invoke(new JobProgress(Step.Converting, null, 0, null, null));
            parts = await Converter.RunAsync(runner, tools.Program(Tool.Ffmpeg)!, job.Source, made, job.Choice, everywhere: true, share => report?.Invoke(new JobProgress(Step.Converting, share, 0, null, null)), stop).ConfigureAwait(false);
        }
        catch (IOException e) when (IsDiskFull(e) || e.Message.Contains("No space left", StringComparison.OrdinalIgnoreCase)) { throw new FetchException(new Failure(FailureKind.DiskFull, Remedy.FreeSpace, e.Message)); }
        catch (Exception e) when (e is IOException or System.ComponentModel.Win32Exception) { throw new FetchException(new Failure(FailureKind.CannotConvert, Remedy.None, e.Message)); }
        report?.Invoke(new JobProgress(Step.Finishing, 0.99, 0, null, null));
        var placed = await Task.Run(() => Move(made, job.Folder, Path.GetFileNameWithoutExtension(job.Source), stop), stop).ConfigureAwait(false);
        Forget(job);
        return new Outcome([placed], job.Choice.AudioOnly ? null : parts.Size, "");
    }

    private static async Task<string?> WriteAsync(string answer, string work, CancellationToken stop)
    {
        var file = Path.Combine(work, "answer.json");
        try { await File.WriteAllTextAsync(file, answer, stop).ConfigureAwait(false); return file; }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException) { return null; }
    }

    /// <summary>Removes what a download left behind. Only for one that is not going on.</summary>
    public void Forget(Job job)
    {
        foreach (var place in new[] { Path.Combine(dataFolder, "work", job.Id), Path.Combine(job.Folder, ".odddownloader", job.Id) })
        {
            try
            {
                if (Directory.Exists(place)) Directory.Delete(place, recursive: true);
                var above = Path.GetDirectoryName(place)!;
                if (Path.GetFileName(above) == ".odddownloader" && Directory.Exists(above) && !Directory.EnumerateFileSystemEntries(above).Any()) Directory.Delete(above);
            }
            catch (Exception e) when (e is IOException or UnauthorizedAccessException) { }
        }
    }

    private static List<string> Place(Job job, List<FinishedFile> files, EngineOptions options, CancellationToken stop)
    {
        var placed = new List<string>();
        foreach (var file in files)
        {
            var title = job.Title.Length > 0 ? job.Title : file.Title;
            var place = job is { ListNumber: { } number, ListCount: { } count }
                ? number.ToString(System.Globalization.CultureInfo.InvariantCulture).PadLeft(count.ToString(System.Globalization.CultureInfo.InvariantCulture).Length, '0') : "";
            var (folders, name) = NamePattern.Make(options.Names, new NameParts
            {
                Title = title, Author = file.Author, Date = file.Date, Site = file.Site.Length > 0 && file.Site != "Generic" ? file.Site : job.Site, Id = file.Id, Playlist = job.ListTitle, Number = place,
                Quality = job.Choice.AudioOnly ? Path.GetExtension(file.Path).TrimStart('.').ToUpperInvariant() : file.Size is { } size ? size.ToString(System.Globalization.CultureInfo.InvariantCulture) + "p" : "",
            });
            if (place.Length > 0 && !NamePattern.Uses(options.Names, "number")) name = place + " " + name;
            if (job.Choice.Part is { IsEmpty: false } part)
            {
                var end = file.SectionEnd ?? part.End;
                var about = part.Chapters.Count > 0 ? file.SectionTitle : NameClock(file.SectionStart ?? part.Start ?? 0) + " to " + (end is { } last ? NameClock(last) : "end");
                if (about.Length > 0) name = FileNames.From(FileNames.From(name, file.Id, 110) + " (" + FileNames.From(about, "", 60) + ")");
            }

            var folder = Path.Combine([job.Folder, .. folders]);
            // "Film.en.srt": players look for the language there.
            if (job.Choice.OnlySubtitles && Path.GetExtension(Path.GetFileNameWithoutExtension(file.Path)) is { Length: > 0 } language) name += language;
            var path = Move(file.Path, folder, name, stop);
            placed.Add(path);

            // Subtitles beside it have its name, so that players find them.
            var stem = Path.GetFileNameWithoutExtension(file.Path);
            if (stem.EndsWith("-made", StringComparison.Ordinal)) stem = stem[..^5];
            if (options.SubtitleFiles && !job.Choice.OnlySubtitles)
                foreach (var subtitle in Directory.GetFiles(Path.GetDirectoryName(file.Path)!, stem + ".*.srt"))
                    Move(subtitle, folder, Path.GetFileNameWithoutExtension(path) + Path.GetFileNameWithoutExtension(subtitle)[stem.Length..], stop);
        }
        return placed;
    }

    private static string Move(string from, string folder, string name, CancellationToken stop)
    {
        try
        {
            var path = SafeFile.MoveIntoPlace(from, folder, name, Path.GetExtension(from), stop);
            // The day it was downloaded, so that it is at the top of the folder.
            try { File.SetLastWriteTimeUtc(path, DateTime.UtcNow); } catch (Exception e) when (e is IOException or UnauthorizedAccessException) { }
            return path;
        }
        catch (IOException e) when (IsDiskFull(e)) { throw new FetchException(new Failure(FailureKind.DiskFull, Remedy.FreeSpace, e.Message)); }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException) { throw new FetchException(new Failure(FailureKind.CannotWrite, Remedy.ChooseFolder, e.Message)); }
    }

    /// <summary>1-02-03 or 2-03: a colon cannot be in a file name.</summary>
    private static string NameClock(double seconds)
    {
        var whole = (long)Math.Floor(Math.Max(0, seconds));
        return whole >= 3600
            ? string.Create(System.Globalization.CultureInfo.InvariantCulture, $"{whole / 3600}.{whole / 60 % 60:00}.{whole % 60:00}")
            : string.Create(System.Globalization.CultureInfo.InvariantCulture, $"{whole / 60}.{whole % 60:00}");
    }

    private static bool IsDiskFull(IOException e) => (e.HResult & 0xFFFF) is 0x70 or 0x27 or 28 || e.Message.Contains("No space left", StringComparison.OrdinalIgnoreCase);

    /// <summary>
    /// On the disk the file is going to, so that it does not have to be copied and a small system disk does not fill up.
    /// </summary>
    private string WorkFolder(Job job)
    {
        var usual = Path.Combine(dataFolder, "work", job.Id);
        if (OperatingSystem.IsWindows() && !string.Equals(Path.GetPathRoot(Path.GetFullPath(job.Folder)), Path.GetPathRoot(Path.GetFullPath(dataFolder)), StringComparison.OrdinalIgnoreCase))
        {
            try
            {
                var there = Directory.CreateDirectory(Path.Combine(job.Folder, ".odddownloader"));
                there.Attributes |= FileAttributes.Hidden;
                return Path.Combine(there.FullName, job.Id);
            }
            catch (Exception e) when (e is IOException or UnauthorizedAccessException) { }
        }
        return usual;
    }

    private static void CheckSpace(Job job, string work)
    {
        if (job.ExpectedBytes is not > 0) return;
        try
        {
            var free = new DriveInfo(OperatingSystem.IsWindows() ? Path.GetPathRoot(Path.GetFullPath(work))! : work).AvailableFreeSpace;
            // Picture and sound are put together into a second file before the first two go.
            if (free < job.ExpectedBytes.Value * 2.05)
                throw new FetchException(new Failure(FailureKind.DiskFull, Remedy.FreeSpace, $"{free} bytes free."));
        }
        catch (Exception e) when (e is IOException or ArgumentException or UnauthorizedAccessException) { /* Not a disk that says how full it is. */ }
    }

    private Task<string> NeedAsync(Tool tool, CancellationToken stop) => FetchToolAsync(() => tools.NeedAsync(tool, p => ToolLoading?.Invoke(p), stop));

    private static async Task<T> FetchToolAsync<T>(Func<Task<T>> get)
    {
        try { return await get().ConfigureAwait(false); }
        catch (Exception e) when (e is HttpRequestException or TimeoutException or OperationCanceledException { InnerException: TimeoutException })
        {
            throw new FetchException(new Failure(FailureKind.NoNetwork, Remedy.TryAgain, e.Message));
        }
        catch (IOException e) when (IsDiskFull(e)) { throw new FetchException(new Failure(FailureKind.DiskFull, Remedy.FreeSpace, e.Message)); }
        catch (Exception e) when (e is ToolException or IOException or UnauthorizedAccessException or InvalidDataException)
        {
            throw new FetchException(new Failure(FailureKind.HelperMissing, Remedy.UpdateHelpers, e.Message + " " + e.InnerException?.Message));
        }
    }

    private delegate Task<(T? Value, Failure? Failure)> Attempt<T>(string program, YtDlpSetup setup, CancellationToken stop) where T : class;

    private async Task<T> WithCareAsync<T>(string link, EngineOptions options, Attempt<T> attempt, CancellationToken stop, bool needsDeno = true) where T : class
    {
        var program = await NeedAsync(Tool.YtDlp, stop).ConfigureAwait(false);
        if (needsDeno && LinkReader.NeedsJavaScript(link)) await NeedAsync(Tool.Deno, stop).ConfigureAwait(false);

        var setup = Setup(options);
        var (value, failure) = await TryAsync(attempt, program, setup, stop).ConfigureAwait(false);
        if (value is not null) { tools.Prove(Tool.YtDlp); return value; }

        if (failure!.UpdateMayHelp || failure.Kind is FailureKind.Unknown or FailureKind.HelperBroken)
        {
            // First the version before, when this one is new and has not worked for anything yet.
            if (!tools.State(Tool.YtDlp).Proven && tools.PreviousProgram(Tool.YtDlp) is { } before)
            {
                (value, _) = await TryAsync(attempt, before, setup, stop).ConfigureAwait(false);
                if (value is not null) { tools.GoBack(Tool.YtDlp); return value; }
            }

            if (failure.UpdateMayHelp && await RepairAsync(options, program, stop).ConfigureAwait(false) && tools.Program(Tool.YtDlp) is { } newer)
            {
                Failure? second;
                (value, second) = await TryAsync(attempt, newer, setup, stop).ConfigureAwait(false);
                if (value is not null) { tools.Prove(Tool.YtDlp); return value; }
                failure = second!;
            }
        }

        throw new FetchException(failure);
    }

    private static async Task<(T? Value, Failure? Failure)> TryAsync<T>(Attempt<T> attempt, string program, YtDlpSetup setup, CancellationToken stop) where T : class
    {
        try { return await attempt(program, setup, stop).ConfigureAwait(false); }
        catch (System.ComponentModel.Win32Exception e)
        {
            // The program is gone or may not start: a virus scanner took it away.
            return (null, new Failure(FailureKind.HelperBroken, Remedy.UpdateHelpers, e.Message));
        }
    }

    /// <summary>Looks for a newer yt-dlp because this one cannot cope. Returns true when there is another one now.</summary>
    private async Task<bool> RepairAsync(EngineOptions options, string used, CancellationToken stop)
    {
        await _repair.WaitAsync(stop).ConfigureAwait(false);
        try
        {
            // Another download has just done it.
            if (tools.Program(Tool.YtDlp) is { } now && now != used) return true;
            if (_clock.GetUtcNow() - _repairedAt < BetweenRepairs) return false;
            _repairedAt = _clock.GetUtcNow();
            foreach (var daily in options.DailyWhenNeeded ? new[] { false, true } : [false])
            {
                try { if (await tools.UpdateAsync(Tool.YtDlp, daily, p => ToolLoading?.Invoke(p), stop).ConfigureAwait(false)) return true; }
                catch (Exception e) when (e is HttpRequestException or ToolException or IOException or UnauthorizedAccessException or InvalidDataException) { }
            }
            return false;
        }
        finally { _repair.Release(); }
    }

    private YtDlpSetup Setup(EngineOptions options) => new()
    {
        FfmpegFolder = tools.Program(Tool.Ffmpeg) is { } ffmpeg ? Path.GetDirectoryName(ffmpeg) : null,
        DenoPath = tools.Program(Tool.Deno),
        CacheFolder = Path.Combine(dataFolder, "cache"),
        CookiesFromBrowser = options.SignInBrowser,
    };
}
