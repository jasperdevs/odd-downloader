using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using OddDownloader.Engine.Media;
using OddDownloader.Engine.Queue;
using OddDownloader.Engine.Tools;
using OddDownloader.Engine.YtDlp;
using OddDownloader.Services;
using static OddDownloader.UI.Parts;
using ProgressBar = System.Windows.Controls.ProgressBar;

namespace OddDownloader.UI;

/// <summary>Many links at once: one choice for all of them. Each is looked at when its turn comes.</summary>
internal sealed class ManyCard : Border
{
    private readonly Downloader _host;
    private readonly IReadOnlyList<string> _links;
    private readonly CancellationTokenSource _stop = new();
    private readonly StackPanel _content = new();
    private bool _audio;
    private int? _height;
    private AudioKind _kind;

    public ManyCard(Downloader host, IReadOnlyList<string> links)
    {
        _host = host;
        _links = links;
        (_audio, _height, _kind) = (host.Settings.AudioOnly, host.Settings.MaxHeight, host.Settings.Audio);
        this.Styled("SettingCard");
        Child = _content;

        var top = new DockPanel();
        var close = Icon("\uE711", T("Remove"), Close);
        DockPanel.SetDock(close, Dock.Right);
        top.Children.Add(close);
        var title = Text(T("{0} links", links.Count));
        title.FontWeight = FontWeights.SemiBold;
        var words = new StackPanel { Margin = new Thickness(0, 4, 8, 0), Children = { title, Note(T("The same choice for all of them.")) } };
        top.Children.Add(words);
        _content.Children.Add(top);

        var line = new WrapPanel { Margin = new Thickness(0, 6, 0, 0) };
        var quality = new System.Windows.Controls.ComboBox { MinWidth = 180, VerticalAlignment = VerticalAlignment.Center };
        AutomationProperties.SetName(quality, T("Quality"));
        void FillQuality()
        {
            if (_audio) Fill(quality, _kind, [("MP3", AudioKind.Mp3), ("M4A", AudioKind.M4a), (T("Original"), AudioKind.Original)]);
            else Fill(quality, _height ?? 0, [(T("Best quality"), 0), .. ChoiceMaker.UsualHeights.Select(h => (T("Up to {0}p", h), h))]);
        }

        quality.SelectionChanged += (_, _) =>
        {
            if (quality.SelectedIndex < 0) return;
            if (_audio) _kind = (AudioKind)quality.SelectedIndex;
            else _height = quality.SelectedIndex == 0 ? null : ChoiceMaker.UsualHeights[quality.SelectedIndex - 1];
        };
        var tabs = WithIndicator(Tabs("Video or audio", _audio ? 1 : 0, index => { _audio = index == 1; FillQuality(); }, "Video", "Audio"));
        tabs.Margin = new Thickness(tabs.Margin.Left, 0, 12, 0);
        line.Children.Add(tabs);
        line.Children.Add(quality);
        FillQuality();
        _content.Children.Add(line);

        var download = Do(T("Download {0} links", links.Count), () => _ = RunAsync(), main: true);
        download.HorizontalAlignment = System.Windows.HorizontalAlignment.Right;
        download.Margin = new Thickness(0, 8, 0, 4);
        _content.Children.Add(download);
    }

    public event Action<ManyCard>? Closed;

    public void Close()
    {
        _stop.Cancel();
        Closed?.Invoke(this);
    }

    private async Task RunAsync()
    {
        _host.Settings.Change(s => (s.AudioOnly, s.MaxHeight, s.Audio) = (_audio, _audio ? s.MaxHeight : _height, _kind));
        _content.Children.Clear();
        var status = Text("");
        AutomationProperties.SetLiveSetting(status, AutomationLiveSetting.Polite);
        var bar = new ProgressBar { Maximum = _links.Count, Margin = new Thickness(0, 8, 0, 8) };
        var cancel = Do("Cancel", Close);
        cancel.HorizontalAlignment = System.Windows.HorizontalAlignment.Right;
        _content.Children.Add(status);
        _content.Children.Add(bar);
        _content.Children.Add(cancel);

        int done = 0, had = 0;
        var failed = new List<(string Link, FailureKind Kind)>();
        void Say()
        {
            status.Text = T("Looking at link {0} of {1}", Math.Min(done + 1, _links.Count), _links.Count);
            bar.Value = done;
        }

        Say();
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
                    var choice = new DownloadChoice { AudioOnly = _audio, Audio = _kind, MaxHeight = _audio ? null : _height };
                    IReadOnlyList<Job> jobs = info.IsList ? _host.Queue.MakeJobs(info, info.Entries, choice) : [_host.Queue.MakeJob(info, choice, null)];
                    var fresh = jobs.Where(job => _host.Queue.AlreadyThere(job.Key) is null && !_host.Queue.IsQueued(job.Key)).ToList();
                    had += jobs.Count - fresh.Count;
                    if (fresh.Count > 0)
                        _host.Queue.Add(fresh);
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
        }));

        if (_stop.IsCancellationRequested)
            return;
        if (failed.Count == 0 && had == 0)
        {
            Close();
            return;
        }

        _content.Children.Clear();
        if (had > 0)
            _content.Children.Add(Text(had == 1 ? T("1 video was left out, because you have it already.") : T("{0} videos were left out, because you have them already.", had)));
        if (failed.Count > 0)
        {
            _content.Children.Add(Text(failed.Count == 1 ? T("1 link did not work:") : T("{0} links did not work:", failed.Count)));
            foreach (var (link, kind) in failed.Take(20))
                _content.Children.Add(Note($"{link}\n{T(FailureWords.Say(kind).Title)}"));
        }

        var close = Do("Close", Close);
        close.HorizontalAlignment = System.Windows.HorizontalAlignment.Right;
        close.Margin = new Thickness(0, 8, 0, 4);
        _content.Children.Add(close);
    }
}
