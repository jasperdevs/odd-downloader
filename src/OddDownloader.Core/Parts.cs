using System.Runtime.InteropServices;
using OddDownloader.Engine;
using OddDownloader.Engine.Media;
using OddDownloader.Engine.Tools;

namespace OddDownloader.Engine.Queue
{
    /// <summary>Finds out what is behind a link.</summary>
    public sealed class Fetcher
    {
        private readonly DownloadHost _host;
        internal Fetcher(DownloadHost host) => _host = host;

        /// <summary>Has yt-dlp waiting already, so that the first link does not have to.</summary>
        public Task GetReadyAsync() => Task.Run(() => Rust.Run("get_ready", _host.Ask()));

        /// <summary>Throws a <see cref="FetchException"/>, or what the helpers threw.</summary>
        public Task<MediaInfo> LookUpAsync(string link, bool wholeList, CancellationToken stop) =>
            _host.WorkAsync("look_up", ask => ask.Text(link).Yes(wholeList), DownloadHost.OrWhy(Blocks.Info), stop);

        /// <summary>The first videos of a search, as a list.</summary>
        public Task<MediaInfo> SearchAsync(string words, string site, int most, CancellationToken stop) =>
            _host.WorkAsync("search", ask => ask.Text(words).Text(site).Number(most), DownloadHost.OrWhy(Blocks.Info), stop);
    }

    /// <summary>The lists that are followed.</summary>
    public sealed class Following : Followable
    {
        private readonly DownloadHost _host;
        internal Following(DownloadHost host) => _host = host;

        public IReadOnlyList<Followed> All => _host.Run("followed", null, static (ref Answer a) => a.List(Blocks.Followed));
        public bool Has(string link) => _host.Run("is_followed", ask => ask.Text(link), static (ref Answer a) => a.Yes());

        /// <summary>From now on what is new in this list comes. What is in it today is known.</summary>
        public void Add(MediaInfo list, DownloadChoice choice, string folder) => Tell(_host.Run("follow", ask => ask.Kept(list.Kept).Put(choice).Text(folder), DownloadHost.Turn));
        public void Remove(string id) => Tell(_host.Run("unfollow", ask => ask.Text(id), DownloadHost.Turn));
    }

    /// <summary>Keeps the links that are still being looked at, so that none is lost when the window closes or the computer goes off.</summary>
    public sealed class OpenLinks
    {
        private readonly DownloadHost _host;
        internal OpenLinks(DownloadHost host) => _host = host;

        public IReadOnlyList<OpenLink> Load() => _host.Run("links_load", null, static (ref Answer a) => a.List(Blocks.OpenLink));
        public void Save(IEnumerable<OpenLink> links) => Rust.Run("links_save", _host.Ask().List([.. links], static (ask, link) => ask.Put(link)));
    }

    /// <summary>The list of downloads.</summary>
    public sealed class DownloadQueue : Followable
    {
        private readonly DownloadHost _host;
        private readonly Lock _lock = new();
        private Job[] _jobs = [];
        private long _seen;

        internal DownloadQueue(DownloadHost host) => _host = host;

        /// <summary>One has ended, well or not. On any thread.</summary>
        public event Action<Job>? Ended;
        internal void TellEnded(Job job) => Ended?.Invoke(job);

        /// <summary>The list of now. Only what is new in it is carried over, and a job that has not changed stays the same object.</summary>
        public IReadOnlyList<Job> Jobs
        {
            get
            {
                lock (_lock)
                {
                    var before = _jobs;
                    (_seen, _jobs) = _host.Run("queue_jobs", ask => ask.Number(_seen), (ref Answer a) =>
                    {
                        var seen = a.Number();
                        if (!a.Yes()) return (seen, before);
                        var places = MemoryMarshal.Cast<byte, int>(a.Bytes());
                        var jobs = new Job[places.Length];
                        a.Count();
                        for (var i = 0; i < jobs.Length; i++)
                            jobs[i] = places[i] < 0 ? Blocks.Job(ref a) : before[places[i]];
                        return (seen, jobs);
                    });
                    return _jobs;
                }
            }
        }

        public JobProgress? Progress(string id) => _host.Run("queue_progress", ask => ask.Text(id), static (ref Answer a) => a.MaybeThing(Blocks.Progress));

        /// <summary>It waits for its time, not for others.</summary>
        public bool IsLater(Job job) => job is { State: JobState.Waiting, StartAt: { } at } && at > DateTimeOffset.UtcNow;
        public bool IsBusy => _host.Run("queue_is_busy", null, static (ref Answer a) => a.Yes());

        /// <summary>The file of an earlier download like this one, when it is still there.</summary>
        public string? AlreadyThere(string key) => _host.Run("queue_already_there", ask => ask.Text(key), static (ref Answer a) => a.MaybeText());
        public bool IsQueued(string key) => _host.Run("queue_is_queued", ask => ask.Text(key), static (ref Answer a) => a.Yes());

        public Job MakeConversion(string file, DownloadChoice choice, Job? from = null) => _host.Run("queue_make_conversion", ask => ask.Text(file).Put(choice).Maybe(from, Blocks.Put), Blocks.Job);
        public Job MakeJob(MediaInfo info, DownloadChoice choice, long? expectedBytes) => _host.Run("queue_make_job", ask => ask.Kept(info.Kept).Put(choice).Maybe(expectedBytes), Blocks.Job);
        public IReadOnlyList<Job> MakeJobs(MediaInfo list, IReadOnlyList<MediaEntry> chosen, DownloadChoice choice) =>
            _host.Run("queue_make_jobs", ask => ask.Kept(list.Kept).Put(choice).List(chosen, static (ask, entry) => ask.Number(entry.Number)), Blocks.Jobs);

        public void Add(IEnumerable<Job> jobs) => Tell(_host.Run("queue_add", ask => ask.List([.. jobs], static (ask, job) => ask.Put(job)), DownloadHost.Turn));

        /// <summary>Jobs as they are, for tests with stand-ins.</summary>
        internal void Put(IEnumerable<Job> jobs) => Tell(_host.Run("queue_put", ask => ask.List([.. jobs], static (ask, job) => ask.Put(job)), DownloadHost.Turn));

        /// <summary>Starts what can start.</summary>
        public void Pump() => Do(0);
        public void Pause(string id) => Do(1, id);
        public void PauseAll() => Do(2);

        /// <summary>Ends a recording, and keeps what is there.</summary>
        public void Finish(string id) => Do(3, id);
        public void Resume(string id) => Do(4, id);
        public void ResumeAll() => Do(5);
        public void Remove(string id) => Do(6, id);
        public void StartAllNow() => Do(7);
        public void MoveToFront(string id) => Do(8, id);

        private void Do(int button, string id = "") => Tell(_host.Run("queue_do", ask => ask.Number(button).Text(id), DownloadHost.Turn));

        /// <summary>True when something runs or waits, false when all of it is paused, null when there is neither.</summary>
        public bool? CanPauseAll => _host.Run("queue_can_pause_all", null, static (ref Answer a) => a.Maybe(static (ref Answer a) => a.Yes()));

        public void ClearEnded(bool failed = false, IReadOnlySet<string>? only = null) => Tell(_host.Run("queue_clear_ended", ask => ask.Yes(failed).Maybe(only, static (ask, only) => ask.Texts(only)), DownloadHost.Turn));

        /// <summary>Stops the downloads and waits for that. What was running goes on after the next start.</summary>
        public Task CloseAsync() => Rust.RunAsync("queue_close", _host.Ask());
    }
}

namespace OddDownloader.Engine.Tools
{
    /// <summary>yt-dlp, FFmpeg and Deno on the disk.</summary>
    public sealed class ToolStore
    {
        private readonly DownloadHost _host;
        internal ToolStore(DownloadHost host) => _host = host;

        /// <summary>On any thread.</summary>
        public event Action<Tool>? Changed;
        internal void Tell(Tool tool) => Changed?.Invoke(tool);

        public ToolState State(Tool tool) => _host.Run("tool_state", ask => ask.Number((long)tool), static (ref Answer a) => new ToolState
        {
            Current = a.MaybeText(), Previous = a.MaybeText(), Proven = a.Yes(), Bad = a.Texts(), CheckedAt = a.MaybeTime(), InstalledAt = a.MaybeTime(),
        });
        public bool IsReady(Tool tool) => _host.Run("tool_is_ready", ask => ask.Number((long)tool), static (ref Answer a) => a.Yes());
        public bool CanGoBack(Tool tool) => _host.Run("tool_can_go_back", ask => ask.Number((long)tool), static (ref Answer a) => a.Yes());
        public bool GoBack(Tool tool) => _host.Run("tool_go_back", ask => ask.Number((long)tool), DownloadHost.OrWhy(static (ref Answer a) => a.Yes()));

        /// <summary>Gets a newer one when there is one. True when there was.</summary>
        public Task<bool> UpdateAsync(Tool tool, bool daily, Action<ToolProgress>? progress, CancellationToken stop) => _host.WorkAsync("tool_update", ask => ask.Number((long)tool).Yes(daily),
            DownloadHost.OrWhy(static (ref Answer a) => a.Yes()), stop, (ref Answer part) =>
            {
                var now = Read(ref part);
                progress?.Invoke(now);
            });

        internal static ToolProgress Read(ref Answer a) => new((Tool)a.Number(), a.Number(), a.MaybeNumber(), a.Yes());
    }
}

namespace OddDownloader.Services
{
    /// <summary>yt-dlp, FFmpeg, and Deno, as the windows get them: nothing is loaded before somebody has pressed Download.</summary>
    public sealed class Helpers : Followable
    {
        private readonly DownloadHost _host;
        internal Helpers(DownloadHost host) => _host = host;

        private (bool Here, bool Getting, bool Asking, bool HoldUp, bool Bad, ToolProgress? Progress) Now => _host.Run("helpers_now", null, static (ref Answer a) =>
            (a.Yes(), a.Yes(), a.Yes(), a.Yes(), a.Yes(), a.Maybe(ToolStore.Read)));

        /// <summary>Deno is only for a few sites, and comes with the others.</summary>
        public bool AreHere => Now.Here;

        /// <summary>They are on their way because somebody wanted them, so it can be canceled.</summary>
        public bool IsGetting => Now.Getting;

        /// <summary>What is loading right now, also when it is only a newer one.</summary>
        public ToolProgress? Progress => Now.Progress;

        /// <summary>A link can't go on before somebody has pressed Download.</summary>
        public bool IsAsking => Now.Asking;

        /// <summary>They are not all here yet, so a link can't be looked at.</summary>
        public bool HoldUpLinks => Now.HoldUp;
        public bool DidNotWork => Now.Bad;

        public void Get() => Do(0);
        public void Cancel() => Do(1);

        /// <summary>At the start of the app: what was wanted before and is not all here.</summary>
        public void GoOn() => Do(2);

        private void Do(int what)
        {
            var turn = _host.Run("helpers_do", ask => ask.Number(what), DownloadHost.Turn);
            // Whether somebody has said yes is one of the settings.
            _host.Settings.Pull();
            Tell(turn);
        }
    }
}
