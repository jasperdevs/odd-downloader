using OddDownloader.Engine.Files;
using OddDownloader.Engine.Media;
using OddDownloader.Engine.YtDlp;

namespace OddDownloader.Engine.Queue;

/// <summary>
/// The downloads, in order. Runs a few at once, remembers all of them over a restart, and goes on where it stopped.
/// Its events come on any thread.
/// </summary>
public sealed class DownloadQueue : IDisposable
{
    private static readonly TimeSpan[] Pauses = [TimeSpan.FromSeconds(4), TimeSpan.FromSeconds(20), TimeSpan.FromSeconds(60)];
    private const int EnoughToGoOn = 256 * 1024;

    private readonly Fetcher _fetcher;
    private readonly QueueStore _store;
    private readonly TimeProvider _clock;
    private readonly Lock _lock = new();
    private readonly List<Job> _jobs;
    private readonly Dictionary<string, string> _done;
    private readonly Dictionary<string, CancellationTokenSource> _running = [];
    private readonly Dictionary<string, JobProgress> _progress = [];
    private readonly HashSet<string> _pausing = [];
    private readonly HashSet<Task> _tasks = [];
    private ITimer? _alarm;
    private EngineOptions _options;
    private bool _closing;

    /// <param name="onlyList">Changes the list and downloads nothing: for the command line, when the window is closed.</param>
    public DownloadQueue(Fetcher fetcher, string dataFolder, EngineOptions options, TimeProvider? clock = null, bool onlyList = false)
    {
        _closing = onlyList;
        _fetcher = fetcher;
        _options = options;
        _clock = clock ?? TimeProvider.System;
        _store = new QueueStore(Path.Combine(dataFolder, "queue.json"));
        var content = _store.Load();
        // What was running when the program ended goes on.
        _jobs = [.. content.Jobs.Select(j => j.State == JobState.Running ? j with { State = JobState.Waiting } : j)];
        _done = new Dictionary<string, string>(StringComparer.Ordinal);
        foreach (var done in content.Done) _done[done.Key] = done.Path;
    }

    /// <summary>A job was added, changed or removed.</summary>
    public event Action? Changed;

    /// <summary>A running job moved on.</summary>
    public event Action<string, JobProgress>? Progressed;

    /// <summary>A job ended, well or not.</summary>
    public event Action<Job>? Ended;

    public IReadOnlyList<Job> Jobs { get { lock (_lock) return [.. _jobs]; } }

    public JobProgress? Progress(string id) { lock (_lock) return _progress.GetValueOrDefault(id); }

    /// <summary>Waiting for its hour, and not for room.</summary>
    public bool IsLater(Job job) => job is { State: JobState.Waiting, StartAt: { } at } && at > _clock.GetUtcNow();

    public bool IsBusy { get { lock (_lock) return _running.Count > 0 || _jobs.Exists(j => j.State == JobState.Waiting); } }

    public EngineOptions Options
    {
        get { lock (_lock) return _options; }
        set { lock (_lock) _options = value; Pump(); }
    }

    /// <summary>The file of an earlier download of the same thing in the same form, if it is still there.</summary>
    public string? AlreadyThere(string key)
    {
        string? path;
        lock (_lock) path = _done.GetValueOrDefault(key);
        return path is not null && File.Exists(path) ? path : null;
    }

    /// <summary>Forgets which files were downloaded before. The files stay.</summary>
    public void ForgetDone()
    {
        lock (_lock) { _done.Clear(); Save(); }
        Changed?.Invoke();
    }

    /// <summary>The same for a list that is not open here.</summary>
    public static void ForgetDone(string dataFolder)
    {
        var store = new QueueStore(Path.Combine(dataFolder, "queue.json"));
        var content = store.Load();
        if (content.Done.Count == 0) return;
        content.Done.Clear();
        store.Save(content);
    }

    /// <summary>Also knows what another list has downloaded.</summary>
    public void LearnFrom(string dataFolder)
    {
        var other = new QueueStore(Path.Combine(dataFolder, "queue.json")).Load().Done;
        lock (_lock) foreach (var done in other) _done.TryAdd(done.Key, done.Path);
    }

    /// <summary>True when the same thing is waiting or running.</summary>
    public bool IsQueued(string key) { lock (_lock) return _jobs.Exists(j => j.Key == key && j.State is JobState.Waiting or JobState.Running or JobState.Paused); }

    /// <summary>A choice with what the settings add to it. Later changes of the settings are for later downloads.</summary>
    public DownloadChoice Whole(DownloadChoice choice)
    {
        var options = Options;
        return choice with { Sponsors = choice.Sponsors == SponsorParts.Keep ? options.Sponsors : choice.Sponsors, More = choice.More.Count == 0 ? options.More : choice.More, SoundLanguage = choice.SoundLanguage.Length == 0 ? options.SoundLanguage : choice.SoundLanguage };
    }

    /// <summary>Makes the job that gives a finished file another form, beside the first one.</summary>
    public Job MakeConversion(string file, DownloadChoice choice, Job? from = null) => new()
    {
        Id = NewId(),
        Source = file,
        Link = from?.Link ?? "",
        MediaId = from?.MediaId ?? "",
        Site = from?.Site ?? "",
        Title = from is { Title.Length: > 0 } ? from.Title : Path.GetFileNameWithoutExtension(file),
        Picture = from?.Picture,
        Seconds = from?.Seconds,
        Choice = choice,
        Folder = Path.GetDirectoryName(file)!,
    };

    /// <summary>Makes the job for a single video.</summary>
    public Job MakeJob(MediaInfo info, DownloadChoice choice, long? expectedBytes)
    {
        var offer = choice.AudioOnly || choice.OnlySubtitles ? null : ChoiceMaker.Expected(ChoiceMaker.VideoOffers(info), choice);
        return new()
        {
            Id = NewId(),
            Link = info.Link,
            MediaId = info.Id,
            Site = info.Site,
            Title = info.Title,
            Picture = info.Picture,
            Seconds = info.Seconds,
            Live = info.Live == LiveState.LiveNow,
            Choice = Whole(choice),
            Height = offer?.Name,
            Pick = choice.MaxHeight is not null && offer?.Height is { } height && height != offer.Name ? height : null,
            ExpectedBytes = expectedBytes,
            Folder = Options.Folder,
        };
    }

    /// <summary>Makes the jobs for the chosen videos of a list.</summary>
    public IReadOnlyList<Job> MakeJobs(MediaInfo list, IReadOnlyList<MediaEntry> chosen, DownloadChoice choice)
    {
        var options = Options;
        choice = Whole(choice);
        // Three pictures of a post do not need a folder with numbers.
        var ownFolder = options.ListFolders && list.Entries.Count > 1 && list.ListTitle.Length > 0;
        var folder = ownFolder ? Path.Combine(options.Folder, FileNames.From(list.ListTitle, "List", 100)) : options.Folder;
        var count = list.Entries.Count == 0 ? 0 : list.Entries.Max(e => e.Number);
        return [.. chosen.Select(entry => new Job
        {
            Id = NewId(),
            Link = entry.Link.Length > 0 ? entry.Link : list.Link,
            ListItem = entry.Link.Length > 0 ? null : entry.ListItem,
            MediaId = entry.Id,
            Site = entry.Site.Length > 0 ? entry.Site : list.Site,
            Title = entry.Title,
            Picture = entry.Picture,
            Seconds = entry.Seconds,
            Choice = choice,
            ListTitle = list.ListTitle,
            ListNumber = ownFolder ? entry.Number : null,
            ListCount = ownFolder ? count : null,
            Folder = folder,
        })];
    }

    public void Add(IEnumerable<Job> jobs)
    {
        lock (_lock)
        {
            foreach (var job in jobs)
                _jobs.Add(job with { State = JobState.Waiting, AddedAt = _clock.GetUtcNow() });
            Save();
        }
        Changed?.Invoke();
        Pump();
    }

    /// <summary>Jobs as they are, for the tests of the windows.</summary>
    internal void Put(IEnumerable<Job> jobs)
    {
        lock (_lock) _jobs.AddRange(jobs);
        Changed?.Invoke();
    }

    /// <summary>Starts what is waiting. Call it once after the program has started.</summary>
    public void Pump()
    {
        var started = false;
        lock (_lock)
        {
            if (_closing) return;
            while (_running.Count < Math.Clamp(_options.AtOnce, 1, 10))
            {
                // One that was paused and set going again may not have stopped yet. It starts when it has.
                bool Ready(Job j) => j.State == JobState.Waiting && !_running.ContainsKey(j.Id) && !IsLater(j);
                // A recording that was ended becomes its file before anything new begins.
                var at = _jobs.FindIndex(j => j.Stopped && Ready(j));
                if (at < 0) at = _jobs.FindIndex(Ready);
                if (at < 0) break;
                var job = _jobs[at] = _jobs[at] with { State = JobState.Running, Failure = null, FailureDetail = "", Remedy = Remedy.None };
                var stop = new CancellationTokenSource();
                _running[job.Id] = stop;
                _progress[job.Id] = new JobProgress(Step.Loading, null, 0, null, null);
                var task = Task.Run(() => RunAsync(job, _options, stop.Token));
                _tasks.Add(task);
                _ = task.ContinueWith(t => { lock (_lock) _tasks.Remove(t); }, TaskScheduler.Default);
                started = true;
            }
            if (started) Save();
            // One look a minute, because a computer that slept has lost count of longer waits.
            if (_alarm is null && _jobs.Exists(IsLater)) _alarm = _clock.CreateTimer(_ => Look(), null, NextLook(), Timeout.InfiniteTimeSpan);
        }
        if (started) Changed?.Invoke();
    }

    private TimeSpan NextLook()
    {
        var left = _jobs.Where(IsLater).Min(j => j.StartAt!.Value) - _clock.GetUtcNow();
        return left < TimeSpan.FromSeconds(1) ? TimeSpan.FromSeconds(1) : left > TimeSpan.FromMinutes(1) ? TimeSpan.FromMinutes(1) : left;
    }

    private void Look()
    {
        lock (_lock) { _alarm?.Dispose(); _alarm = null; }
        Pump();
    }

    /// <summary>Stops one until it is resumed. What is live does not wait, so a recording ends here and is kept.</summary>
    public void Pause(string id)
    {
        if (Jobs.Any(j => j.Id == id && j is { Live: true, State: JobState.Running })) Finish(id);
        else Stop(id, pause: true);
    }

    /// <summary>What "all" does next: true to pause, false to go on, and null when there is nothing for it to do.</summary>
    public bool? CanPauseAll
    {
        get
        {
            var jobs = Jobs;
            return jobs.Any(j => j.State == JobState.Waiting || j is { State: JobState.Running, Live: false }) ? true : jobs.Any(j => j.State == JobState.Paused) ? false : null;
        }
    }

    /// <summary>All but recordings, which would miss what goes on meanwhile.</summary>
    public void PauseAll()
    {
        foreach (var job in Jobs) if (job.State == JobState.Waiting || job is { State: JobState.Running, Live: false }) Pause(job.Id);
    }

    /// <summary>Ends a recording, and makes its file of what is there.</summary>
    public void Finish(string id)
    {
        CancellationTokenSource? stop;
        lock (_lock)
        {
            var at = _jobs.FindIndex(j => j.Id == id && j is { Live: true, State: JobState.Running, Stopped: false });
            if (at < 0) return;
            _jobs[at] = _jobs[at] with { Stopped = true };
            _running.TryGetValue(id, out stop);
            Save();
        }
        stop?.Cancel();
        Changed?.Invoke();
    }

    public void ResumeAll()
    {
        foreach (var job in Jobs) if (job.State == JobState.Paused) Resume(job.Id);
    }

    /// <summary>Goes on with a paused job, or tries a failed one again.</summary>
    public void Resume(string id)
    {
        Change(id, j => j.State is JobState.Paused or JobState.Failed ? j with { State = JobState.Waiting, Stopped = false, Failure = null, FailureDetail = "", Remedy = Remedy.None, EndedAt = null } : j);
        Pump();
    }

    /// <summary>Takes a job off the list. Files that are finished stay; what was half done goes.</summary>
    public void Remove(string id)
    {
        Job? job;
        CancellationTokenSource? stop;
        lock (_lock)
        {
            job = _jobs.Find(j => j.Id == id);
            if (job is null) return;
            _jobs.Remove(job);
            _running.TryGetValue(id, out stop);
            Save();
        }
        stop?.Cancel();
        if (stop is null) _fetcher.Forget(job);
        Changed?.Invoke();
    }

    /// <param name="failed">Those that did not work. Otherwise those that are finished.</param>
    /// <param name="only">Not more than these, or null for all.</param>
    public void ClearEnded(bool failed = false, IReadOnlySet<string>? only = null)
    {
        var state = failed ? JobState.Failed : JobState.Done;
        List<Job> gone;
        lock (_lock)
        {
            gone = _jobs.FindAll(j => j.State == state && only?.Contains(j.Id) != false);
            _jobs.RemoveAll(j => j.State == state && only?.Contains(j.Id) != false);
            Save();
        }
        if (failed) foreach (var job in gone) _fetcher.Forget(job);
        Changed?.Invoke();
    }

    /// <summary>Those that wait for a time do not wait any more. Their order stays.</summary>
    public void StartAllNow()
    {
        lock (_lock)
        {
            for (var i = 0; i < _jobs.Count; i++)
                if (IsLater(_jobs[i])) _jobs[i] = _jobs[i] with { StartAt = null };
            Save();
        }
        Changed?.Invoke();
        Pump();
    }

    /// <summary>Puts a waiting job at the front. One that was for later starts now.</summary>
    public void MoveToFront(string id)
    {
        lock (_lock)
        {
            var job = _jobs.Find(j => j.Id == id && j.State == JobState.Waiting);
            if (job is null) return;
            _jobs.Remove(job);
            var first = _jobs.FindIndex(j => j.State == JobState.Waiting);
            _jobs.Insert(first < 0 ? _jobs.Count : first, job with { StartAt = null });
            Save();
        }
        Changed?.Invoke();
        Pump();
    }

    /// <summary>Stops everything and waits until it has stopped. What was running goes on after the next start.</summary>
    public async Task CloseAsync()
    {
        Task[] tasks;
        lock (_lock)
        {
            _closing = true;
            foreach (var stop in _running.Values) stop.Cancel();
            tasks = [.. _tasks];
        }
        try { await Task.WhenAll(tasks).WaitAsync(TimeSpan.FromSeconds(8)).ConfigureAwait(false); }
        catch (Exception e) when (e is TimeoutException or OperationCanceledException) { }
        lock (_lock) Save();
    }

    public void Dispose()
    {
        lock (_lock)
        {
            _closing = true;
            _alarm?.Dispose();
            foreach (var stop in _running.Values) stop.Cancel();
        }
    }

    private void Stop(string id, bool pause)
    {
        lock (_lock)
        {
            if (_running.TryGetValue(id, out var stop))
            {
                if (pause) _pausing.Add(id);
                stop.Cancel();
            }
        }
        Change(id, j => j.State is JobState.Waiting or JobState.Running ? j with { State = JobState.Paused, Came = _progress.GetValueOrDefault(id)?.Share ?? j.Came } : j);
    }

    private async Task RunAsync(Job job, EngineOptions options, CancellationToken stop)
    {
        Job? ended = null;
        try
        {
            long furthest = 0, before = 0;
            for (var turn = 0; ; turn++)
            {
                try
                {
                    before = furthest;
                    var (files, height, note) = await _fetcher.DownloadAsync(job, options, p => { furthest = Math.Max(furthest, p.Bytes); Report(job.Id, p); }, stop).ConfigureAwait(false);
                    ended = job with { State = JobState.Done, Files = files, Height = height ?? job.Height, Note = note, EndedAt = _clock.GetUtcNow() };
                    lock (_lock) if (files.Count > 0 && job is { Link.Length: > 0, Live: false }) _done[job.Key] = files[0];
                    break;
                }
                catch (FetchException e) when (e.Failure.WorthRetrying && (turn < Pauses.Length || furthest > before + EnoughToGoOn))
                {
                    // A connection that keeps breaking still gets there, as long as every try comes further than the last.
                    if (furthest > before + EnoughToGoOn) turn = 0;
                    Report(job.Id, new JobProgress(Step.Loading, null, 0, null, null, "again"));
                    await Task.Delay(Pauses[turn], _clock, stop).ConfigureAwait(false);
                }
            }
        }
        catch (OperationCanceledException) { }
        catch (FetchException e) { ended = Fail(job, e.Failure); }
        catch (Exception e) { ended = Fail(job, new Failure(FailureKind.Unknown, Remedy.TryAgain, e.Message)); }

        var removed = false;
        lock (_lock)
        {
            _running.Remove(job.Id);
            var paused = _pausing.Remove(job.Id);
            // How far a paused one came is still worth knowing.
            if (!paused || ended is not null) _progress.Remove(job.Id);
            var at = _jobs.FindIndex(j => j.Id == job.Id);
            removed = at < 0;
            // Paused and set going again before it had stopped: its state is already what it should be.
            if (at >= 0 && ended is not null) _jobs[at] = ended;
            else if (at >= 0 && !paused && _jobs[at].State == JobState.Running) _jobs[at] = _jobs[at] with { State = JobState.Waiting };
            Save();
        }

        if (removed && ended?.State != JobState.Done) _fetcher.Forget(job);
        Changed?.Invoke();
        if (ended is not null && !removed) Ended?.Invoke(ended);
        Pump();
    }

    private Job Fail(Job job, Failure failure) => job with
    {
        State = JobState.Failed,
        Failure = failure.Kind,
        Remedy = failure.Remedy,
        FailureDetail = failure.Detail.Length > 1000 ? failure.Detail[..1000] : failure.Detail,
        EndedAt = _clock.GetUtcNow(),
    };

    private void Report(string id, JobProgress progress)
    {
        lock (_lock)
        {
            if (!_running.ContainsKey(id)) return;
            _progress[id] = progress;
        }
        Progressed?.Invoke(id, progress);
    }

    private void Change(string id, Func<Job, Job> change)
    {
        lock (_lock)
        {
            var at = _jobs.FindIndex(j => j.Id == id);
            if (at < 0) return;
            _jobs[at] = change(_jobs[at]);
            Save();
        }
        Changed?.Invoke();
    }

    private void Save()
    {
        try { _store.Save(new QueueContent { Jobs = [.. _jobs], Done = [.. _done.Select(d => new DoneFile(d.Key, d.Value))] }); }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException) { /* The list in memory is still right. */ }
    }

    private static string NewId() => Guid.NewGuid().ToString("N")[..12];
}
