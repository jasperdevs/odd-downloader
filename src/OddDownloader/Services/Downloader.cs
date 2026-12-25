using System.IO;
using System.Net.Http;
using OddDownloader.Engine;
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
        _runner = runner as IDisposable;
        Queue = new DownloadQueue(Fetcher, dataFolder, settings.ToOptions());
        Pictures = new Pictures(Path.Combine(dataFolder, "pictures"));
        settings.Changed += () => Queue.Options = settings.ToOptions();
    }

    private readonly IDisposable? _runner;

    public string DataFolder { get; }
    public Preferences Settings { get; }
    public IWeb Web { get; }
    public ToolStore Tools { get; }
    public Fetcher Fetcher { get; }
    public DownloadQueue Queue { get; }
    public Pictures Pictures { get; }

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
