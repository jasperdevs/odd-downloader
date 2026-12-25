using System.Windows;
using System.Windows.Controls;
using OddDownloader.Engine.Media;
using OddDownloader.Engine.Queue;
using OddDownloader.Engine.Tools;
using OddDownloader.Engine.YtDlp;
using OddDownloader.Services;
using static OddDownloader.UI.Parts;
using ProgressBar = System.Windows.Controls.ProgressBar;

namespace OddDownloader.UI;

/// <summary>Many links at once, with the choices of the page for all of them. Each is looked at when its turn comes.</summary>
internal sealed class ManyCard : Border
{
    private readonly Downloader _host;
    private IReadOnlyList<string> _links;
    private readonly DownloadChoice _choice;
    private readonly DateTimeOffset? _startAt;
    private readonly HashSet<string> _left;
    private readonly CancellationTokenSource _stop = new();
    private readonly StackPanel _content = new();

    public ManyCard(Downloader host, IReadOnlyList<string> links, OpenLink? before = null)
    {
        (_host, _links, _left) = (host, links, [.. links]);
        (_choice, _startAt) = before?.Choice is { } choice ? (choice, before.StartAt) : (host.Choice, host.StartAt);
        this.Styled("SettingCard");
        Child = _content;
    }

    /// <summary>Only now, because it can end at once, and somebody has to listen by then.</summary>
    public void Start() => _ = RunAsync(_choice);

    /// <summary>For the next start: those that are not in the list yet.</summary>
    public IEnumerable<OpenLink> Open => _left.Select(link => new OpenLink { Link = link, Choice = _choice, StartAt = _startAt, Together = true });

    /// <summary>Some are still to be looked at.</summary>
    public bool IsOnItsWay { get; private set; }

    public event Action<ManyCard>? Closed;

    /// <summary>One more link is done, or all of them are.</summary>
    public event Action? Known;

    public void Close()
    {
        _stop.Cancel();
        Closed?.Invoke(this);
    }

    private async Task RunAsync(DownloadChoice choice)
    {
        var status = Text("");
        Announce(status);
        var bar = new ProgressBar { Maximum = _links.Count, Margin = new Thickness(0, 8, 0, 8) };
        var top = new DockPanel();
        var cancel = Icon("\uE711", T("Cancel"), Close);
        DockPanel.SetDock(cancel, Dock.Right);
        top.Children.Add(cancel);
        top.Children.Add(status);
        _content.Children.Add(top);
        _content.Children.Add(bar);

        int done = 0, had = 0;
        var failed = new List<(string Link, FailureKind Kind)>();
        void Say()
        {
            status.Text = T("Looking at link {0} of {1}", Math.Min(done + 1, _links.Count), _links.Count);
            bar.Value = done;
        }

        Say();
        IsOnItsWay = true;
        // Two at a time: more looks like an attack to many sites.
        using var few = new SemaphoreSlim(2, 2);
        await Task.WhenAll(_links.Select(async link =>
        {
            try
            {
                await few.WaitAsync(_stop.Token);
                try
                {
                    var info = await _host.Fetcher.LookUpAsync(link, false, _host.Queue.Options, _stop.Token);
                    if (info.Live == LiveState.LiveNow)
                        throw new FetchException(new Failure(FailureKind.LiveNow, Remedy.WaitUntilOver, ""));
                    var able = choice with { AudioOnly = choice.AudioOnly || !info.IsList && info.Formats.Count > 0 && ChoiceMaker.VideoOffers(info).Count == 0 };
                    IReadOnlyList<Job> jobs = info.IsList ? _host.Queue.MakeJobs(info, info.Entries, able) : [_host.Queue.MakeJob(info, able, null)];
                    var fresh = jobs.Where(job => _host.Queue.AlreadyThere(job.Key) is null && !_host.Queue.IsQueued(job.Key)).ToList();
                    had += jobs.Count - fresh.Count;
                    if (fresh.Count > 0)
                        _host.Add(fresh, _startAt);
                    _left.Remove(link);
                }
                finally { few.Release(); }
            }
            catch (OperationCanceledException) { return; }
            catch (FetchException e) { failed.Add((link, e.Failure.Kind)); }
            catch (Exception e) when (e is ToolException or System.Net.Http.HttpRequestException or System.IO.IOException or UnauthorizedAccessException or System.ComponentModel.Win32Exception)
            {
                Log.Write("ERROR", "look-up", e.GetType().Name, e);
                failed.Add((link, FailureKind.HelperMissing));
            }

            done++;
            Say();
            if (!_stop.IsCancellationRequested) Known?.Invoke();
        }));

        if (_stop.IsCancellationRequested)
            return;
        IsOnItsWay = false;
        if (failed.Count == 0 && had == 0)
        {
            Close();
            return;
        }

        Known?.Invoke();
        _content.Children.Clear();
        if (had > 0)
            _content.Children.Add(Text(had == 1 ? T("1 video was left out, because you have it already.") : T("{0} videos were left out, because you have them already.", had)));
        if (failed.Count > 0)
        {
            _content.Children.Add(Text(failed.Count == 1 ? T("1 link did not work:") : T("{0} links did not work:", failed.Count)));
            foreach (var (link, kind) in failed.Take(20))
                _content.Children.Add(Note($"{link}\n{T(FailureWords.Say(kind).Title)}"));
        }

        var answers = new StackPanel { Orientation = System.Windows.Controls.Orientation.Horizontal, HorizontalAlignment = System.Windows.HorizontalAlignment.Right, Margin = new Thickness(0, 8, 0, 4) };
        if (failed.Count > 0)
        {
            var copy = Do("Copy these links", () => AppSystem.Copy(string.Join('\n', failed.Select(f => f.Link))));
            copy.Margin = new Thickness(0, 0, 8, 0);
            answers.Children.Add(copy);
            var again = Do("Try again", () => { _links = [.. failed.Select(f => f.Link)]; _content.Children.Clear(); Start(); });
            again.Margin = new Thickness(0, 0, 8, 0);
            answers.Children.Add(again);
        }
        answers.Children.Add(Do("Close", Close));
        _content.Children.Add(answers);
    }
}
