using System.IO;
using OddDownloader.Engine;
using OddDownloader.Engine.Media;
using OddDownloader.Engine.Queue;
using OddDownloader.Engine.Tools;
using OddDownloader.Engine.YtDlp;

namespace OddDownloader.Services;

/// <summary>The engine as the windows use it, and what only a window has: its pictures, and when somebody has given it something.</summary>
public sealed class Downloader(string dataFolder, Preferences settings, IWeb? web = null, IProgramRunner? runner = null) : IDisposable
{
    private readonly DownloadHost _engine = new(dataFolder, settings, web, runner);

    public Preferences Settings => settings;
    public ToolStore Tools => _engine.Tools;
    public Helpers Helpers => _engine.Helpers;
    public Fetcher Fetcher => _engine.Fetcher;
    public DownloadQueue Queue => _engine.Queue;
    public Following Following => _engine.Following;
    public OpenLinks OpenLinks => _engine.OpenLinks;
    public Pictures Pictures { get; } = new(Path.Combine(dataFolder, "pictures"));

    /// <summary>When new downloads start, or null for at once.</summary>
    public DateTimeOffset? StartAt
    {
        get => Settings.StartAt > DateTimeOffset.Now ? Settings.StartAt : null;
        set { if (Settings.StartAt != value) Settings.Change(s => s.StartAt = value); }
    }

    /// <summary>What the page says now, for the next download.</summary>
    public DownloadChoice Choice => _engine.Choice;

    public void Add(IEnumerable<Job> jobs) => Add(jobs, StartAt);

    /// <summary>Somebody has given it something to download.</summary>
    public event Action? Added;

    /// <summary>With the time that was chosen when the link was given.</summary>
    public void Add(IEnumerable<Job> jobs, DateTimeOffset? at)
    {
        Queue.Add(jobs.Select(job => at is null ? job : job with { StartAt = at }));
        Added?.Invoke();
    }

    /// <inheritdoc cref="DownloadHost.OnWindow"/>
    public Action<Action> OnWindow { set => _engine.OnWindow = value; }

    /// <inheritdoc cref="DownloadHost.Commanded"/>
    public event Action? Commanded { add => _engine.Commanded += value; remove => _engine.Commanded -= value; }

    /// <inheritdoc cref="DownloadHost.AnswerCommands"/>
    public void AnswerCommands() => _engine.AnswerCommands();

    /// <inheritdoc cref="DownloadHost.LookAtFollowedAsync"/>
    public Task<int> LookAtFollowedAsync(bool all) => _engine.LookAtFollowedAsync(all);

    /// <inheritdoc cref="DownloadHost.RefreshHelpersAsync"/>
    public Task RefreshHelpersAsync() => _engine.RefreshHelpersAsync();

    /// <inheritdoc cref="DownloadHost.ForgetDone"/>
    public void ForgetDone() => _engine.ForgetDone();

    public static string Name(Tool tool) => tool.Name();

    public void Dispose() => _engine.Dispose();
}
