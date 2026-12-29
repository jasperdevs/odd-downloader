using System.IO;
using System.Net.Http;
using OddDownloader.Engine;
using OddDownloader.Engine.Media;
using OddDownloader.Engine.Queue;
using OddDownloader.Engine.Tools;
using OddDownloader.Engine.YtDlp;

namespace OddDownloader.Services;

/// <summary>The engine as the windows use it: one queue, and the settings it goes by.</summary>
public sealed class Downloader : IDisposable
{
    public Downloader(string dataFolder, Preferences settings, IWeb? web = null, IProgramRunner? runner = null)
    {
        DataFolder = dataFolder;
        Settings = settings;
        Web = web ?? new Web();
        runner ??= new ProgramRunner();
        Tools = new ToolStore(Path.Combine(dataFolder, "tools"), new ToolSources(Web), Web, runner);
        Fetcher = new Fetcher(Tools, runner, dataFolder) { StaysReady = true };
        Helpers = new Helpers(Tools, Fetcher, settings);
        _runner = runner as IDisposable;
        Queue = new DownloadQueue(Fetcher, dataFolder, settings.ToOptions());
        Following = new Following(dataFolder);
        OpenLinks = new OpenLinks(dataFolder);
        Pictures = new Pictures(Path.Combine(dataFolder, "pictures"));
        settings.Changed += () => Queue.Options = settings.ToOptions();
    }

    private readonly IDisposable? _runner;

    public string DataFolder { get; }
    public Preferences Settings { get; }
    public IWeb Web { get; }
    public ToolStore Tools { get; }
    public Helpers Helpers { get; }
    public Fetcher Fetcher { get; }
    public DownloadQueue Queue { get; }
    public Pictures Pictures { get; }
    public Following Following { get; }
    public OpenLinks OpenLinks { get; }

    /// <summary>When new downloads start, or null for at once.</summary>
    public DateTimeOffset? StartAt
    {
        get => Settings.StartAt > DateTimeOffset.Now ? Settings.StartAt : null;
        set { if (Settings.StartAt != value) Settings.Change(s => s.StartAt = value); }
    }

    /// <summary>What the page says now, for the next download.</summary>
    public DownloadChoice Choice => Queue.Whole(Settings.ToChoice());

    public void Add(IEnumerable<Job> jobs) => Add(jobs, StartAt);

    /// <summary>Somebody has given it something to download.</summary>
    public event Action? Added;

    /// <summary>With the time that was chosen when the link was given.</summary>
    public void Add(IEnumerable<Job> jobs, DateTimeOffset? at)
    {
        Queue.Add(jobs.Select(job => at is null ? job : job with { StartAt = at }));
        Added?.Invoke();
    }

    /// <summary>Gets what is new in the lists that are followed. All of them, or those whose time has come.</summary>
    public async Task<int> LookAtFollowedAsync(bool all, CancellationToken stop = default)
    {
        try
        {
            var jobs = await Following.LookAsync(Fetcher, Queue, all, stop).ConfigureAwait(false);
            if (jobs.Count > 0) Queue.Add(jobs);
            return jobs.Count;
        }
        catch (Exception e) when (e is ToolException or HttpRequestException or IOException or UnauthorizedAccessException or OperationCanceledException or System.ComponentModel.Win32Exception)
        {
            Log.Write("WARN", "following", "Could not look for new videos.", e);
            return -1;
        }
    }

    public static string Name(Tool tool) => tool.Name();

    /// <summary>Looks for newer helpers when it is time. Quiet: without a connection the ones that are here go on working.</summary>
    public async Task RefreshHelpersAsync(CancellationToken stop = default)
    {
        foreach (var tool in Enum.GetValues<Tool>())
        {
            if (!Tools.IsReady(tool) || !Tools.IsDue(tool))
                continue;
            try { await Tools.UpdateAsync(tool, daily: false, null, stop).ConfigureAwait(false); }
            catch (Exception e) when (e is ToolException or HttpRequestException or IOException or UnauthorizedAccessException or OperationCanceledException)
            {
                Log.Write("WARN", "helpers", $"{Name(tool)} was not updated.", e);
            }
        }
    }

    /// <summary>Forgets what was downloaded before, here and on the command line. The files stay.</summary>
    public void ForgetDone()
    {
        Queue.ForgetDone();
        var others = Path.Combine(DataFolder, "command-line");
        try
        {
            if (Directory.Exists(others))
                foreach (var folder in Directory.GetDirectories(others)) DownloadQueue.ForgetDone(folder);
        }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException) { Log.Write("WARN", "forget", "Not all of it.", e); }
    }

    public void Dispose()
    {
        Queue.Dispose();
        _runner?.Dispose();
    }
}
