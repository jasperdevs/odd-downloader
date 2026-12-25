using System.IO;
using Odd.Commands;
using OddDownloader.Engine;
using OddDownloader.Engine.Files;
using OddDownloader.Engine.Links;
using OddDownloader.Engine.Media;
using OddDownloader.Engine.Queue;
using OddDownloader.Engine.Tools;
using OddDownloader.Engine.YtDlp;
using OddDownloader.Services;

namespace OddDownloader.Cli;

/// <summary>Everything that starts with a link: get, add, and info.</summary>
internal sealed class Getting : IDisposable
{
    private readonly Run _run;
    private readonly EngineOptions _options;
    private readonly DownloadChoice _choice;
    private readonly HashSet<int>? _items;
    private readonly Target _target;
    private readonly string? _name;
    private readonly Preset? _preset;
    private readonly DateTimeOffset? _startAt;
    private readonly ToolStore _tools;
    private readonly Fetcher _fetcher;

    /// <summary>For tests: a web and a yt-dlp that are played.</summary>
    internal static (IWeb Web, IProgramRunner Runner)? Played { get; set; }

    /// <summary>Reads all options, so that a mistake is said before anything is done.</summary>
    public Getting(Run run, IReadOnlyList<string> passedOn, bool gets = false)
    {
        _run = run;
        var settings = Preferences.Load(AppFolders.Data);
        if (Value("--preset") is { } wanted)
        {
            _preset = settings.FindPreset(wanted) ?? throw new Mistake(settings.Presets.Count == 0 ? "There are no presets yet. \"odddownloader presets NAME --save\" makes one."
                : $"There is no preset \"{wanted}\". There are: {string.Join(", ", settings.Presets.Select(p => p.Name))}.");
            // Only here. The window keeps what it has.
            _preset.PutInto(settings);
        }
        _target = Target.Read(Value(Option.Output.Name));
        _choice = ReadChoice();
        _startAt = Value("--at") is { } at ? Clock.Next(at) ?? throw new Mistake($"--at needs a time of the day such as 23:30, not \"{at}\".") : null;
        try { _items = Value("--items") is { } items ? ItemNumbers.Read(items) : null; }
        catch (FormatException e) { throw new Mistake(e.Message); }
        _name = Value("--name");
        if (_name is not null && string.IsNullOrWhiteSpace(_name)) throw new Mistake("--name needs a name.");
        if (_target.Pipe && Has(Option.Json.Name)) throw new Mistake("Use either -o - or --json. Both write to the same place.");
        if (_target.File is not null && _name is not null) throw new Mistake("Use either --name or a file behind -o, not both.");

        var plain = Has("--plain");
        var browser = Value("--sign-in")?.ToLowerInvariant() ?? settings.SignInBrowser;
        if (browser is not null && !YtDlpSetup.Browsers.Contains(browser)) throw new Mistake($"--sign-in can be {string.Join(", ", YtDlpSetup.Browsers[..^1])}, or {YtDlpSetup.Browsers[^1]}, not \"{browser}\".");
        var languages = Value("--subtitles")?.Split([',', ' '], StringSplitOptions.RemoveEmptyEntries);
        List<string> more;
        try { more = PassedOn.Read(passedOn); }
        catch (FormatException e) { throw new Mistake(e.Message); }
        var names = Value("--names");
        if (names is not null && NamePattern.Check(names) is { } wrong) throw new Mistake("--names: " + wrong);
        if (names is not null && IsSingle) throw new Mistake("Use either a name or a pattern for names, not both.");

        var usual = settings.ToOptions();
        _options = usual with
        {
            // A name that somebody has given is the name.
            Names = IsSingle ? NamePattern.Usual : names ?? usual.Names,
            Sponsors = Value("--sponsors") is { } sponsors ? Enum.Parse<SponsorParts>(sponsors, ignoreCase: true) : usual.Sponsors,
            SoundLanguage = Value("--audio-language") is { } spoken ? spoken == "original" ? "" : Preferences.Languages(spoken) is [{ } one] && one == spoken ? one : throw new Mistake($"--audio-language needs a short code such as es, not \"{spoken}\".") : usual.SoundLanguage,
            Folder = _target.Folder ?? settings.RealFolder,
            AtOnce = Has("--at-once") ? run.Number("--at-once", 1, 10)!.Value : settings.AtOnce,
            SpeedLimit = Has("--speed") ? run.Size("--speed") : settings.SpeedLimit,
            Details = settings.Details && !plain,
            Chapters = settings.Chapters && !plain,
            Cover = settings.Cover && !plain,
            Subtitles = languages is { Length: > 0 } || (settings.Subtitles && !plain),
            SubtitleLanguages = languages is { Length: > 0 } ? languages : Preferences.Languages(settings.SubtitleLanguages),
            SignInBrowser = browser,
            // What is typed here comes last, so it wins.
            More = [.. usual.More, .. more],
        };

        var web = Played?.Web ?? new Web();
        var runner = Played?.Runner ?? new ProgramRunner();
        _tools = new ToolStore(AppFolders.Tools, new ToolSources(web), web, runner);
        _fetcher = new Fetcher(_tools, runner, AppFolders.Data) { StaysReady = gets && !run.Has(Option.DryRun) };
        _runner = runner as IDisposable;
        _fetcher.ToolLoading += progress => TheApp.Loading(run, progress);
    }

    private readonly IDisposable? _runner;

    public void Dispose() => _runner?.Dispose();

    private bool IsSingle => _name is not null || _target.File is not null || _target.Pipe;

    // Not every command has every option.
    private bool Has(string option) => _run.Has(new Option(option, ""));
    private string? Value(string option) => Has(option) ? _run.Value(option) : null;

    private DownloadChoice ReadChoice()
    {
        var audio = Value("--audio") is { } kind ? Enum.Parse<AudioKind>(kind, ignoreCase: true) : (AudioKind?)null;
        if (_target.File is { } file)
        {
            if (audio is not null && audio != _target.Audio) throw new Mistake($"--audio {audio.ToString()!.ToLowerInvariant()} does not make a {Path.GetExtension(file)} file.");
            audio = _target.Audio;
        }
        if (Has("--only-subtitles") && (_target.File is not null || _target.Pipe || new[] { "--audio", "--audio-quality", "--quality", "--format", "--from", "--to", "--chapter" }.Any(Has)))
            throw new Mistake("--only-subtitles is for the whole video, and leaves the video out. It goes with a folder behind -o.");
        var video = Value("--format") is { } form ? Enum.Parse<VideoKind>(form, ignoreCase: true) : (VideoKind?)null;
        if (video is not null && audio is not null) throw new Mistake("--format is for a video, and this is only the sound. Use --audio.");
        if (video is not null && _target.Video is { } end && end != video) throw new Mistake($"--format {video.ToString()!.ToLowerInvariant()} does not make a {Path.GetExtension(_target.File)} file.");
        video ??= _target.Video;
        // What the command does not say comes from the preset, and without one it is a video that plays everywhere.
        if (audio is null && video is null && Value("--quality") is null && _preset is { AudioOnly: true }) audio = _preset.Audio;
        var rate = Has("--audio-quality") ? _run.Number("--audio-quality", 32, 512) : _preset?.AudioRate;
        if (Has("--audio-quality") && (audio is null || !ChoiceMaker.HasRate(audio.Value))) throw new Mistake("--audio-quality is for --audio mp3, m4a, or opus.");
        int? height = null;
        var quality = Value("--quality");
        if (quality is not null)
        {
            if (audio is not null) throw new Mistake("--quality is for a video, and this is only the sound.");
            if (quality != "best")
                height = int.TryParse(quality.TrimEnd('p', 'P'), System.Globalization.NumberStyles.None, System.Globalization.CultureInfo.InvariantCulture, out var lines) && lines is >= 100 and <= 9999
                    ? lines : throw new Mistake($"--quality can be a height such as 720, or best, not \"{quality}\".");
        }

        else if (_preset is not null) (height, quality) = (_preset.MaxHeight, _preset.AnyCodec ? "best" : null);

        double? Time(string option) => Value(option) is not { } text ? null : Times.Read(text) ?? throw new Mistake($"{option} needs a time such as 1:20, not \"{text}\".");
        var (from, to) = (Time("--from"), Time("--to"));
        var chapters = Has("--chapter") ? _run.Values("--chapter") : [];
        if (chapters.Count > 0 && (from ?? to) is not null) throw new Mistake("Use either times or chapters, not both.");
        if (to is not null && to <= (from ?? 0)) throw new Mistake("--to has to be later than --from.");
        var part = new PartChoice { Start = from, End = to, Chapters = chapters };
        if (Has("--only-subtitles") || _preset is { OnlySubtitles: true, AudioOnly: false } && audio is null && Value("--quality") is null && Value("--format") is null) return new DownloadChoice { OnlySubtitles = true };
        return new DownloadChoice { AudioOnly = audio is not null, Audio = audio ?? AudioKind.Mp3, AudioRate = audio is null ? null : rate, Video = video ?? _preset?.Video ?? VideoKind.Mp4, MaxHeight = height, AnyCodec = quality == "best", Part = part.IsEmpty ? null : part };
    }

    private async Task<List<string>> LinksAsync()
    {
        var links = new List<string>();
        async Task FromAsync(string file)
        {
            using var reader = new StreamReader(_run.OpenRead(file));
            var before = links.Count;
            // Line by line: one text is only searched for the first 500.
            while (await reader.ReadLineAsync(_run.Stop) is { } line) links.AddRange(LinkReader.Find(line));
            if (links.Count == before) throw new Mistake(file == "-" ? "There is no link in what came through the pipe." : $"There is no link in {file}.");
        }

        foreach (var word in _run.Words)
            if (word == "-") await FromAsync("-");
            else links.AddRange(TheApp.LinksOf([word]));
        if (Value(Option.FilesFrom.Name) is { } list) await FromAsync(list);
        links = [.. links.Distinct(StringComparer.Ordinal)];
        return IsSingle && links.Count > 1 ? throw new Mistake($"One name is for one video, and these are {links.Count} links. Use a folder.") : links;
    }

    // ── What a link leads to ─────────────────────────────────────

    /// <summary>The downloads behind a link. What is not there is said, and the rest goes on.</summary>
    private async Task<IReadOnlyList<Job>> LookUpAsync(string link, DownloadQueue queue)
    {
        try
        {
            _run.Progress(0, 0, "Looking at " + link);
            var info = await _fetcher.LookUpAsync(link, Has("--playlist"), _options, _run.Stop);
            if (info is { IsList: false, Live: LiveState.LiveNow } && !Has(Option.DryRun.Name)) _run.Note("This is live. It is recorded until the stream is over, or until you press Ctrl+C.");
            if (info.IsList)
            {
                List<MediaEntry> chosen = [.. info.Entries.Where(e => _items is null || _items.Contains(e.Number))];
                if (chosen.Count == 0) Missing(link, info.ListTitle, "no-such-item", $"There is no video {Value("--items")} in this list. It has {info.Entries.Count}.");
                return Named(queue.MakeJobs(info, chosen, _choice));
            }
            if (_choice.Part?.Chapters.FirstOrDefault(c => info.Chapters.All(k => k.Title != c)) is { } missing)
            {
                Missing(link, info.Title, "no-such-chapter", info.Chapters.Count == 0 ? "This video has no chapters." : $"There is no chapter \"{missing}\". There are: {string.Join(", ", info.Chapters.Select(c => c.Title))}.");
                return [];
            }
            var offer = _choice.AudioOnly ? null : ChoiceMaker.Expected(ChoiceMaker.VideoOffers(info), _choice);
            if (_choice is { AudioOnly: false, MaxHeight: { } asked } && offer?.Height is { } there && there != asked && Value("--quality") is not null)
                _run.Note($"{info.Title}: There is no {asked}p. {(there < asked ? $"The best it has is {there}p." : $"The smallest it has is {there}p.")}");
            return Named([queue.MakeJob(info, _choice, (_choice.AudioOnly ? ChoiceMaker.AudioBytes(info, _choice) : offer?.Bytes) is { } bytes ? (long)(bytes * ChoiceMaker.PartShare(info, _choice.Part)) : null)]);
        }
        catch (FetchException e)
        {
            Missing(link, "", e.Failure);
            return [];
        }
    }

    private IReadOnlyList<Job> Named(IReadOnlyList<Job> jobs)
    {
        foreach (var job in jobs) job.StartAt = _startAt;
        if (!IsSingle) return jobs;
        if (jobs.Count > 1) throw new Mistake($"One name is for one video, and this link has {jobs.Count}. Use a folder, or choose one with --items.");
        if (jobs.Count == 1 && (_name ?? Path.GetFileNameWithoutExtension(_target.File)) is { } name) jobs[0].Title = name;
        return jobs;
    }

    private void Missing(string link, string title, Failure failure) => Missing(link, title, FailureWords.Name(failure.Kind), FailureWords.Sentence(failure.Kind), failure.Detail);

    private void Missing(string link, string title, string error, string message, string detail = "")
    {
        if (Has(Option.Json.Name))
            _run.Result(new GotRow { Link = link, Title = title.Length > 0 ? title : null, Error = error, Message = message, Detail = detail.Length > 0 ? detail : null }, Rows.Default.GotRow, _ => "");
        _run.Fail(title.Length > 0 ? title : link, message);
        if (detail.Length > 0) _run.Note("  " + detail);
    }

    // ── get ──────────────────────────────────────────────────────

    public async Task GetAsync()
    {
        var links = await LinksAsync();
        if (!_target.Pipe)
        {
            await DownloadAsync(links, _options, null);
            return;
        }
        // The pipe is only opened for a whole file: what reads it could not tell that the rest is missing.
        await _run.SaveAsync("-", async to =>
        {
            var folder = Path.Combine(AppFolders.Data, "work", "pipe-" + Guid.NewGuid().ToString("N")[..12]);
            try
            {
                foreach (var file in await DownloadAsync(links, _options with { Folder = folder }, []))
                {
                    await using var from = File.OpenRead(file);
                    await from.CopyToAsync(to, _run.Stop);
                }
            }
            finally
            {
                if (Directory.Exists(folder)) Directory.Delete(folder, recursive: true);
            }
        });
    }

    /// <summary>Looks at one link after the other, and downloads those that are known meanwhile.</summary>
    /// <param name="quietly">When not null, the files go in here instead of being shown.</param>
    private async Task<IReadOnlyList<string>> DownloadAsync(IReadOnlyList<string> links, EngineOptions options, List<string>? quietly)
    {
        // A list of its own: the window and other command lines may be running at the same time.
        using var own = CommandLineRun.Start();
        var queue = new DownloadQueue(_fetcher, own.Folder, options);
        foreach (var old in queue.Jobs) queue.Remove(old.Id);
        queue.LearnFrom(AppFolders.Data);
        foreach (var other in CommandLineRun.All) if (other != own.Folder) queue.LearnFrom(other);

        var gate = new Lock();
        var (count, over) = (0, 0);
        var titles = new Dictionary<string, string>();
        var free = new SemaphoreSlim(0);

        void Got(Job job, IReadOnlyList<string> files, bool before)
        {
            foreach (var file in files)
                if (quietly is not null) quietly.Add(file);
                else _run.Result(new GotRow { Link = job.Link, Title = job.Title, Output = file, Bytes = new FileInfo(file).Length, Seconds = job.Seconds, AlreadyThere = before ? true : null }, Rows.Default.GotRow, r => r.Output!);
        }

        queue.Progressed += (id, p) =>
        {
            string title, place;
            lock (gate) (title, place) = (titles.GetValueOrDefault(id, ""), count > 1 ? $"{Math.Min(over + 1, count)} of {count}  " : "");
            if (p.Step == Step.Loading && p.Share is { } share)
                _run.Progress((long)(share * 1000), 1000, $"{place}{(p.BytesPerSecond is { } speed ? Engine.Media.Sizes.Say((long)speed) + "/s  " : "")}{(p.SecondsLeft is { } left ? Times.Say(left) + " left  " : "")}{title}");
            else
                _run.Progress(0, 0, $"{place}{Say(p)}  {title}");
        };
        queue.Ended += job =>
        {
            if (job.Note.Length > 0) _run.Note($"{job.Title}: {job.Note}");
            if (job.State == JobState.Done) Got(job, PutInPlace(job.Files), before: false);
            else Missing(job.Link, job.Title, new Failure(job.Failure ?? FailureKind.Unknown, job.Remedy, job.FailureDetail));
            lock (gate) over++;
            free.Release();
        };

        try
        {
            foreach (var link in links)
            {
                var jobs = (await LookUpAsync(link, queue)).ToList();
                foreach (var job in jobs.ToList())
                {
                    var there = Has("--again") ? null : queue.AlreadyThere(job.Key);
                    // Only when it is where it was asked for: a script that wants it in another folder gets it there.
                    var isThere = there is not null && (_target.File is { } file ? there == file
                        : Path.GetDirectoryName(there) == Path.TrimEndingDirectorySeparator(job.Folder) || (options.Names.Contains('/') && there.StartsWith(Path.TrimEndingDirectorySeparator(job.Folder) + Path.DirectorySeparatorChar, StringComparison.Ordinal)));
                    if (Has(Option.DryRun.Name)) Plan(job, isThere);
                    else if (isThere)
                    {
                        _run.Note("Already there:");
                        Got(job, [there!], before: true);
                    }
                    else continue;
                    jobs.Remove(job);
                }
                if (jobs.Count == 0) continue;
                if (File.Exists(_target.File)) _run.Confirm($"Replace {_target.File}?");
                lock (gate)
                {
                    count += jobs.Count;
                    foreach (var job in jobs) titles[job.Id] = job.Title;
                }
                if (_startAt is { } at) _run.Note($"It starts at {at.LocalDateTime:HH:mm}. This command has to go on running until then.");
                queue.Add(jobs);
            }
            for (var i = 0; i < count; i++) await free.WaitAsync(_run.Stop);
        }
        catch (OperationCanceledException) when (queue.Jobs.Any(j => j is { Live: true, State: JobState.Running }))
        {
            // This is how a recording ends. The file is made of what there is, and the rest is dropped.
            foreach (var job in queue.Jobs)
                if (job is { Live: true, State: JobState.Running }) queue.Finish(job.Id);
                else if (job.State != JobState.Done) queue.Remove(job.Id);
            while (queue.Jobs.Any(j => j.State is JobState.Running or JobState.Waiting)) await free.WaitAsync(TimeSpan.FromMilliseconds(200));
            var wereAllLive = queue.Jobs.All(j => j.Live);
            await queue.CloseAsync();
            if (!wereAllLive) throw;
        }
        catch
        {
            await queue.CloseAsync();
            foreach (var job in queue.Jobs) queue.Remove(job.Id);
            throw;
        }
        await queue.CloseAsync();
        return quietly ?? [];
    }

    /// <summary>The engine never writes over a file, and gives it a number instead. Whoever named the file has said yes to that.</summary>
    private IReadOnlyList<string> PutInPlace(IReadOnlyList<string> files)
    {
        if (_target.File is not { } wanted || files is not [var file] || file == wanted) return files;
        if (!Path.GetExtension(file).Equals(Path.GetExtension(wanted), StringComparison.OrdinalIgnoreCase))
        {
            _run.Note($"This one does not fit into a {Path.GetExtension(wanted)} file.");
            return files;
        }
        try
        {
            File.Move(file, wanted, overwrite: true);
            return [wanted];
        }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException)
        {
            _run.Fail(wanted, e.Message);
            return files;
        }
    }

    private void Plan(Job job, bool isThere)
    {
        var quality = _choice.AudioOnly ? _choice.Audio.ToString().ToLowerInvariant() + (_choice.AudioRate is { } rate ? " " + rate : "") : _choice.MaxHeight is { } height ? $"{height}p" : _choice.AnyCodec ? "best" : "plays everywhere";
        _run.Result(new PlanRow { Link = job.Link, Title = job.Title, Folder = job.Folder, Quality = quality, Bytes = job.ExpectedBytes, Seconds = job.Seconds, AlreadyThere = isThere }, Rows.Default.PlanRow, p =>
            $"{(isThere ? "Is there already: " : "Would get: ")}{p.Title}, {p.Quality}{(p.Bytes is { } bytes ? ", about " + Engine.Media.Sizes.Say(bytes) : "")}, in {p.Folder}");
    }

    private static string Say(JobProgress progress) => progress.Step switch
    {
        Step.Joining => "Joining",
        Step.MakingAudio => "Making the sound file",
        Step.WritingDetails => "Writing the details",
        Step.Cutting => "Cutting",
        Step.Converting => "Converting",
        Step.Finishing => "Finishing",
        Step.Recording => progress.Bytes == 0 ? "Waiting for the stream" : $"Recording  {Times.Say(Math.Floor(progress.Recorded ?? 0))}  {Engine.Media.Sizes.Say(progress.Bytes)}",
        _ => progress.Bytes > 0 ? Engine.Media.Sizes.Say(progress.Bytes) : "Starting",
    };

    // ── add ──────────────────────────────────────────────────────

    public async Task AddAsync()
    {
        if (_target.File is not null || _target.Pipe) throw new Mistake("The list of the window needs a folder, not a file.");
        var links = await LinksAsync();
        using var queue = new DownloadQueue(_fetcher, AppFolders.Data, _options, onlyList: true);
        foreach (var link in links)
        {
            var jobs = new List<Job>();
            foreach (var job in await LookUpAsync(link, queue))
                if (Has("--again") || (queue.AlreadyThere(job.Key) is null && !queue.IsQueued(job.Key))) jobs.Add(job);
                else _run.Note($"{job.Title}: You have it, or it is in the list. --again adds it anyway.");
            if (jobs.Count > 0) TheList.Show(_run, (await TheList.AskAsync(new QueueRequest(QueueControl.Add, [], jobs), _run.Stop)).Rows);
        }
        if (!WindowLine.IsOpen) _run.Note("The window gets them when it is open: odddownloader open");
    }

    // ── search ───────────────────────────────────────────────────

    public async Task SearchAsync()
    {
        var words = string.Join(' ', _run.Words);
        var site = Value("--on")?.ToLowerInvariant() ?? "youtube";
        try
        {
            _run.Progress(0, 0, "Searching");
            var found = await _fetcher.SearchAsync(words, site, Has("--most") ? _run.Number("--most", 1, 100)!.Value : 10, _options, _run.Stop);
            foreach (var one in found.Entries)
                _run.Result(new FoundRow(one.Number, one.Title, one.Link, one.Uploader.Length > 0 ? one.Uploader : null, one.Seconds, one.Picture), Rows.Default.FoundRow,
                    r => $"{r.Number,3}  {r.Title}{(r.By is { } by ? ", " + by : "")}{(r.Seconds is { } s ? "  " + Times.Say(s) : "")}{Environment.NewLine}     {r.Link}");
            if (found.Entries.Count == 0) _run.Note("Nothing was found.");
        }
        catch (FetchException e) { Missing(words, "", e.Failure); }
    }

    // ── follow ───────────────────────────────────────────────────

    public async Task FollowAsync()
    {
        if (_target.File is not null || _target.Pipe) throw new Mistake("What is followed needs a folder, not a file.");
        var following = new Following(AppFolders.Data);
        using var queue = new DownloadQueue(_fetcher, AppFolders.Data, _options, onlyList: true);
        foreach (var link in _run.Words.Count == 0 ? [] : await LinksAsync())
        {
            try
            {
                _run.Progress(0, 0, "Looking at " + link);
                var info = await _fetcher.LookUpAsync(link, true, _options, _run.Stop);
                if (info.IsList) following.Add(info, queue.Whole(_choice), queue.MakeJobs(info, [.. info.Entries.Take(1)], _choice)[0].Folder);
                else Missing(link, info.Title, "no-list", "This is one video. Only a playlist or a channel can be followed.");
            }
            catch (FetchException e) { Missing(link, "", e.Failure); }
        }
        if (Has("--now"))
        {
            _run.Progress(0, 0, "Looking for new videos");
            var jobs = await following.LookAsync(_fetcher, queue, all: true, _run.Stop);
            if (jobs.Count == 0) _run.Note("There is nothing new.");
            else TheList.Show(_run, (await TheList.AskAsync(new QueueRequest(QueueControl.Add, [], jobs), _run.Stop)).Rows);
            if (jobs.Count > 0 && !WindowLine.IsOpen) _run.Note("The window gets them when it is open: odddownloader open");
            return;
        }
        ShowFollowed(_run, following);
    }

    public static void ShowFollowed(Run run, Following following)
    {
        var number = 0;
        foreach (var one in following.All)
            run.Result(new FollowRow(++number, one.Title, one.Link, one.Folder, one.LookedAt, one.Problem is { } kind ? FailureWords.Name(kind) : null, one.Problem is { } why ? FailureWords.Sentence(why) : null), Rows.Default.FollowRow,
                r => $"{r.Number,3}  {r.Title}{(r.Message is { } message ? $"{Environment.NewLine}     {message}" : "")}");
        if (number == 0) run.Note("You follow nothing yet. \"odddownloader follow LINK\" follows a playlist or a channel.");
    }

    public static Task UnfollowAsync(Run run)
    {
        var following = new Following(AppFolders.Data);
        var all = following.All;
        foreach (var word in run.Words)
        {
            var one = int.TryParse(word, out var number) && number >= 1 && number <= all.Count ? all[number - 1] : all.FirstOrDefault(f => f.Link == word);
            if (one is null) run.Fail(word, "That is not followed. \"odddownloader follow\" shows what is.");
            else following.Remove(one.Id);
        }
        return Task.CompletedTask;
    }

    // ── convert ──────────────────────────────────────────────────

    /// <summary>Gives files that are here another form, beside the first ones.</summary>
    public static async Task ConvertAsync(Run run)
    {
        var to = run.Value("--to") ?? throw new Mistake("--to is missing: mp4, mkv, webm, mp3, m4a, opus, flac, or wav.");
        var choice = Target.Kind<AudioKind>("x." + to) is { } audio ? new DownloadChoice { AudioOnly = true, Audio = audio, AudioRate = run.Number("--audio-quality", 32, 512) } : new DownloadChoice { Video = Target.Kind<VideoKind>("x." + to)!.Value };
        if (run.Has("--audio-quality") && !(choice.AudioOnly && ChoiceMaker.HasRate(choice.Audio))) throw new Mistake("--audio-quality is for mp3, m4a, and opus.");
        var folder = run.Value(Option.Output.Name) is { } typed ? Path.GetFullPath(typed) : null;
        var files = run.Files().Select(Path.GetFullPath).ToList();

        var web = Played?.Web ?? new Web();
        var runner = Played?.Runner ?? new ProgramRunner();
        using var own = runner as IDisposable;
        var fetcher = new Fetcher(new ToolStore(AppFolders.Tools, new ToolSources(web), web, runner), runner, AppFolders.Data);
        fetcher.ToolLoading += progress => TheApp.Loading(run, progress);
        var options = Preferences.Load(AppFolders.Data).ToOptions();
        using var queue = new DownloadQueue(fetcher, AppFolders.Data, options, onlyList: true);
        for (var i = 0; i < files.Count; i++)
        {
            var file = files[i];
            void Problem(FailureKind kind, string detail)
            {
                if (run.Has(Option.Json)) run.Result(new GotRow { Link = "", Title = file, Error = FailureWords.Name(kind), Message = FailureWords.Sentence(kind), Detail = detail }, Rows.Default.GotRow, _ => "");
                run.Fail(file, FailureWords.Sentence(kind));
                if (detail.Length > 0) run.Note("  " + detail);
            }
            if (Path.GetExtension(file).Equals("." + to, StringComparison.OrdinalIgnoreCase)) { run.Note($"{file} is one already."); continue; }
            var job = queue.MakeConversion(file, choice);
            if (folder is not null) job = job with { Folder = folder };
            var place = files.Count > 1 ? $"{i + 1} of {files.Count}  " : "";
            try
            {
                var made = await fetcher.DownloadAsync(job, options, p => run.Progress(p.Share is { } share ? (long)(share * 1000) : 0, p.Share is null ? 0 : 1000, place + Path.GetFileName(file)), run.Stop);
                run.Result(new GotRow { Link = "", Title = job.Title, Output = made.Files[0], Bytes = new FileInfo(made.Files[0]).Length }, Rows.Default.GotRow, r => r.Output!);
            }
            catch (FetchException e) { Problem(e.Failure.Kind, e.Failure.Detail); }
            finally { fetcher.Forget(job); }
        }
    }

    // ── info ─────────────────────────────────────────────────────

    public async Task InfoAsync()
    {
        foreach (var link in await LinksAsync())
        {
            try
            {
                _run.Progress(0, 0, "Looking at " + link);
                Show(link, await _fetcher.LookUpAsync(link, Has("--playlist"), _options, _run.Stop));
            }
            catch (FetchException e)
            {
                var (error, message) = (FailureWords.Name(e.Failure.Kind), FailureWords.Sentence(e.Failure.Kind));
                if (Has(Option.Json.Name)) _run.Result(new InfoRow { Link = link, Error = error, Message = message, Detail = e.Failure.Detail }, Rows.Default.InfoRow, _ => "");
                _run.Fail(link, message);
                if (e.Failure.Detail.Length > 0) _run.Note("  " + e.Failure.Detail);
            }
        }
    }

    private void Show(string link, MediaInfo info)
    {
        var offers = ChoiceMaker.VideoOffers(info);
        var row = new InfoRow
        {
            Link = info.Link.Length > 0 ? info.Link : link, Title = info.Title, Site = info.Site, By = info.Uploader, Seconds = info.Seconds, Live = FailureWords.Name(info.Live),
            Videos = info.IsList ? [.. info.Entries.Select(e => new VideoRow(e.Number, e.Title, e.Link.Length > 0 ? e.Link : info.Link, e.Seconds))] : null,
            Qualities = info.IsList ? null : [.. offers.Select(o => new QualityRow(o.Height, o.FramesPerSecond, o.Codec, o.Bytes, o.PlaysEverywhere))],
            Chapters = info.IsList ? null : [.. info.Chapters.Select(c => new ChapterRow(c.Title, c.Start, c.End))],
            Subtitles = info.IsList ? null : info.SubtitleLanguages,
        };
        _run.Result(row, Rows.Default.InfoRow, _ =>
        {
            var lines = new List<string> { info.Title };
            lines.Add("  " + string.Join(", ", new[] { info.Uploader, info.Site, info.Seconds is { } s ? Times.Say(s) : "", info.IsList ? info.Entries.Count + " videos" : "" }.Where(p => p.Length > 0)));
            lines.AddRange(info.Entries.Select(e => $"  {e.Number,4}  {e.Title}{(e.Seconds is { } l ? "  " + Times.Say(l) : "")}"));
            lines.AddRange(offers.Select(o => $"  {(o.Height is { } h ? h + "p" : "Video"),-7}{(o.FramesPerSecond is > 30 ? o.FramesPerSecond + " fps" : ""),-8}{o.Codec,-7}{(o.Bytes is { } b ? (o.SizeIsGuess ? "about " : "") + Engine.Media.Sizes.Say(b) : "")}{(o.PlaysEverywhere ? "" : "  may not play on older devices")}"));
            lines.AddRange(info.Chapters.Select(c => $"  {Times.Say(c.Start),7}  {c.Title}"));
            if (info.SubtitleLanguages.Count > 0) lines.Add("  Subtitles: " + string.Join(", ", info.SubtitleLanguages));
            return string.Join(Environment.NewLine, lines.Select(l => l.TrimEnd()));
        });
    }
}
