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

/// <summary>What was found for words that somebody typed.</summary>
internal sealed class FoundCard : Border
{
    private const int Most = 15;

    private readonly Downloader _host;
    private readonly string _words;
    private readonly Action<string> _take;
    private readonly StackPanel _content = new();
    private CancellationTokenSource _stop = new();

    /// <param name="take">Gets the link of the one that was chosen.</param>
    public FoundCard(Downloader host, string words, Action<string> take)
    {
        (_host, _words, _take) = (host, words, take);
        this.Styled("SettingCard");

        var top = new DockPanel { Margin = new Thickness(0, 0, 0, 4) };
        var close = Icon("\uE711", T("Close"), Close);
        DockPanel.SetDock(close, Dock.Right);
        top.Children.Add(close);
        var site = Choice(host.Settings.SearchSite, name => { if (name != host.Settings.SearchSite) { host.Settings.Change(s => s.SearchSite = name); _ = SearchAsync(); } },
            [.. YtDlpArgs.Searches.Keys.Select(name => (Name(name), name))]);
        site.MinWidth = 128;
        site.Margin = new Thickness(8, 0, 8, 0);
        AutomationProperties.SetName(site, T("Search on"));
        DockPanel.SetDock(site, Dock.Right);
        top.Children.Add(site);
        var title = LinkCard.OneLine(words);
        title.FontWeight = FontWeights.SemiBold;
        title.VerticalAlignment = VerticalAlignment.Center;
        top.Children.Add(title);
        Child = new StackPanel { Children = { top, _content } };
        _ = SearchAsync();
    }

    public event Action<FoundCard>? Closed;

    private static string Name(string site) => site switch { "youtube" => "YouTube", "soundcloud" => "SoundCloud", _ => site };

    public void Close()
    {
        _stop.Cancel();
        Closed?.Invoke(this);
    }

    private async Task SearchAsync()
    {
        _stop.Cancel();
        var stop = (_stop = new CancellationTokenSource()).Token;
        _content.Children.Clear();
        var status = Note(T("Searching"));
        Announce(status);
        _content.Children.Add(status);
        _content.Children.Add(new ProgressBar { IsIndeterminate = true, Margin = new Thickness(0, 8, 0, 8) });
        Failure? failure = null;
        try
        {
            var found = await _host.Fetcher.SearchAsync(_words, _host.Settings.SearchSite, Most, _host.Queue.Options, stop);
            if (stop.IsCancellationRequested) return;
            _content.Children.Clear();
            if (found.Entries.Count == 0)
            {
                var none = Text(T("Nothing was found."));
                Announce(none);
                _content.Children.Add(none);
                return;
            }
            var list = new StackPanel();
            foreach (var entry in found.Entries) list.Children.Add(MakeRow(entry));
            _content.Children.Add(new ScrollViewer { MaxHeight = 336, VerticalScrollBarVisibility = ScrollBarVisibility.Auto, Content = list });
            return;
        }
        catch (OperationCanceledException) { return; }
        catch (FetchException e) { failure = e.Failure; }
        catch (Exception e) when (e is ToolException or System.Net.Http.HttpRequestException or System.IO.IOException or UnauthorizedAccessException or System.ComponentModel.Win32Exception)
        {
            Log.Write("ERROR", "search", e.GetType().Name, e);
            failure = new Failure(FailureKind.HelperMissing, Remedy.TryAgain, e.Message);
        }
        if (stop.IsCancellationRequested) return;
        var (title, help) = FailureWords.Say(failure.Kind);
        _content.Children.Clear();
        var problem = Text(T(title));
        Announce(problem, AutomationLiveSetting.Assertive);
        _content.Children.Add(problem);
        if (help.Length > 0) _content.Children.Add(Note(T(help)));
        var again = Do("Try again", () => _ = SearchAsync());
        again.HorizontalAlignment = System.Windows.HorizontalAlignment.Left;
        again.Margin = new Thickness(0, 8, 0, 4);
        _content.Children.Add(again);
    }

    private DockPanel MakeRow(MediaEntry entry)
    {
        var row = new DockPanel { Margin = new Thickness(0, 4, 0, 4) };
        Wpf.Ui.Controls.Button? get = null;
        get = Icon("\uE896", T("Download {0}", entry.Title), () =>
        {
            // Twice by mistake would be twice in the list.
            get!.Content = "\uE73E";
            get.IsEnabled = false;
            _take(entry.Link);
        });
        get.ToolTip = T("Download");
        get.Margin = new Thickness(8, 0, 12, 0);
        DockPanel.SetDock(get, Dock.Right);
        row.Children.Add(get);
        var picture = Picture(80, 45, "\uE714", _host.Pictures.GetAsync(entry.Picture, 160));
        picture.Margin = new Thickness(0, 0, 12, 0);
        DockPanel.SetDock(picture, Dock.Left);
        row.Children.Add(picture);
        var title = LinkCard.OneLine(entry.Title);
        title.ToolTip = entry.Title;
        var about = new[] { entry.Uploader, entry.Live == LiveState.LiveNow ? T("Live now") : entry.Seconds is { } seconds ? Times.Say(seconds) : "" }.Where(t => t.Length > 0);
        row.Children.Add(new StackPanel { VerticalAlignment = VerticalAlignment.Center, Children = { title, Note(string.Join(" · ", about)) } });
        return row;
    }
}
