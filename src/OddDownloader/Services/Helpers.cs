using System.IO;
using System.Net.Http;
using OddDownloader.Engine.Queue;
using OddDownloader.Engine.Tools;

namespace OddDownloader.Services;

/// <summary>
/// yt-dlp, FFmpeg, and Deno, as the windows get them: nothing is loaded before somebody has pressed Download. A link that
/// needs them waits until then.
/// </summary>
public sealed class Helpers
{
    /// <summary>An update that has said nothing for so long has ended, one way or another.</summary>
    private static readonly TimeSpan Silence = TimeSpan.FromSeconds(20);

    private readonly ToolStore _tools;
    private readonly Preferences _settings;
    private readonly Lock _lock = new();
    private Task<Exception?>? _getting;
    private CancellationTokenSource? _stop;
    private TaskCompletionSource _news = new(TaskCreationOptions.RunContinuationsAsynchronously);
    private (ToolProgress Progress, long At)? _last;
    private int _waiting;

    public Helpers(ToolStore tools, Fetcher fetcher, Preferences settings)
    {
        (_tools, _settings) = (tools, settings);
        tools.Supply = SupplyAsync;
        // A newer one, which comes when a site has changed.
        fetcher.ToolLoading += Tell;
        tools.Changed += _ => { _last = null; Pulse(); };
    }

    /// <summary>From any thread: another state, but not every bit of progress.</summary>
    public event Action? Changed;

    /// <summary>Deno is only for a few sites, and comes with the others.</summary>
    public bool AreHere => _tools.IsReady(Tool.YtDlp) && _tools.IsReady(Tool.Ffmpeg);

    /// <summary>They are on their way because somebody wanted them, so it can be canceled.</summary>
    public bool IsGetting { get { lock (_lock) return _getting is not null; } }

    /// <summary>What is loading right now, also when it is only a newer one.</summary>
    public ToolProgress? Progress => _last is { } last && (IsGetting || Environment.TickCount64 - last.At < Silence.TotalMilliseconds) ? last.Progress : null;

    /// <summary>A link can't go on before somebody has pressed Download.</summary>
    public bool IsAsking { get { lock (_lock) return _waiting > 0 && _getting is null; } }

    /// <summary>They are not all here yet, so a link can't be looked at.</summary>
    public bool HoldUpLinks => IsAsking || IsGetting && !AreHere;

    public bool DidNotWork { get; private set; }

    public void Get()
    {
        lock (_lock)
        {
            if (_getting is not null) return;
            DidNotWork = false;
            _stop = new CancellationTokenSource();
            var stop = _stop.Token;
            _getting = Task.Run(() => GetAsync(stop), CancellationToken.None);
        }
        // When the app is closed in the middle, it goes on at the next start.
        if (!_settings.GetHelpers) _settings.Change(s => s.GetHelpers = true);
        Pulse();
    }

    public void Cancel()
    {
        if (_settings.GetHelpers) _settings.Change(s => s.GetHelpers = false);
        lock (_lock) _stop?.Cancel();
    }

    /// <summary>At the start of the app: what was wanted before and is not all here.</summary>
    public void GoOn()
    {
        if (_settings.GetHelpers && !AreHere) Get();
    }

    private async Task<Exception?> GetAsync(CancellationToken stop)
    {
        Exception? problem = null;
        try
        {
            foreach (var tool in Enum.GetValues<Tool>())
            {
                await _tools.UpdateAsync(tool, daily: false, Tell, stop, onlyIfMissing: true).ConfigureAwait(false);
                Pulse();
            }
        }
        catch (OperationCanceledException) when (stop.IsCancellationRequested) { }
        catch (Exception e) when (e is ToolException or HttpRequestException or IOException or UnauthorizedAccessException or OperationCanceledException)
        {
            Log.Write("WARN", "helpers", "One could not be had.", e);
            problem = e;
        }
        lock (_lock)
        {
            (_getting, _last, DidNotWork) = (null, null, problem is not null);
        }
        Pulse();
        return problem;
    }

    /// <summary>For whoever needs one now.</summary>
    private async Task SupplyAsync(Tool tool, CancellationToken stop)
    {
        lock (_lock) _waiting++;
        try
        {
            // Yes was said before, and this is one that has gone missing or did not work then.
            if (_settings.GetHelpers && !IsGetting) Get();
            Changed?.Invoke();
            while (!_tools.IsReady(tool))
            {
                Task<Exception?>? getting;
                Task news;
                lock (_lock) (getting, news) = (_getting, _news.Task);
                if (_tools.IsReady(tool)) return;
                await (getting is null ? news : Task.WhenAny(getting, news)).WaitAsync(stop).ConfigureAwait(false);
                // It has ended without this one. Either it was canceled, and the next yes counts, or it did not work.
                bool ended;
                lock (_lock) ended = getting is not null && !ReferenceEquals(getting, _getting);
                if (ended && !_tools.IsReady(tool) && await getting!.ConfigureAwait(false) is { } problem)
                    throw new ToolException(problem.Message, problem);
            }
        }
        finally
        {
            lock (_lock) _waiting--;
            Changed?.Invoke();
        }
    }

    private void Tell(ToolProgress progress)
    {
        var first = _last is null;
        _last = (progress, Environment.TickCount64);
        if (first) Changed?.Invoke();
    }

    private void Pulse()
    {
        TaskCompletionSource before;
        lock (_lock) (before, _news) = (_news, new(TaskCreationOptions.RunContinuationsAsynchronously));
        before.TrySetResult();
        Changed?.Invoke();
    }
}
