using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Threading;
using OddDownloader.Engine.Links;
using OddDownloader.Engine.Queue;
using OddDownloader.Engine.Tools;
using OddDownloader.Services;
using static OddDownloader.UI.Parts;
using Button = Wpf.Ui.Controls.Button;
using ProgressBar = System.Windows.Controls.ProgressBar;
using TextBlock = System.Windows.Controls.TextBlock;

namespace OddDownloader.UI;

public partial class MainWindow
{
    /// <summary>More links than this get one card together.</summary>
    private const int MostCards = 4;
    private const int RowsAtOnce = 60;

    private readonly StackPanel _cards = new(), _active = new(), _ended = new();
    private readonly Dictionary<string, JobRow> _rows = [];
    private readonly DispatcherTimer _tick = new() { Interval = TimeSpan.FromMilliseconds(400) };
    private Wpf.Ui.Controls.TextBox? _linkBox;
    private TextBlock? _notice, _helperText;
    private StackPanel? _helper, _empty;
    private System.Windows.Controls.Image? _emptyLogo;
    private ProgressBar? _helperBar;
    private DockPanel? _activeHead, _endedHead;
    private Button? _pauseAll, _downloadAll;
    private int _syncAsked;
    private int _rowsShown = RowsAtOnce;
    private ToolProgress? _loading;

    private StackPanel BuildDownloads()
    {
        var page = new StackPanel();

        // The box for links
        var line = new DockPanel();
        var paste = Do("Paste", Paste, main: true);
        paste.Margin = new Thickness(8, 0, 0, 0);
        paste.ToolTip = T("Take the links from the clipboard");
        DockPanel.SetDock(paste, Dock.Right);
        line.Children.Add(paste);
        _linkBox = new Wpf.Ui.Controls.TextBox { PlaceholderText = T("Paste a link, or drop one here"), Height = Sizes.ControlHeight, FontSize = Sizes.Text, ClearButtonEnabled = false };
        AutomationProperties.SetName(_linkBox, T("Link"));
        _linkBox.PreviewKeyDown += (_, e) =>
        {
            if (e.Key != Key.Enter)
                return;
            e.Handled = true;
            AddText(_linkBox.Text, typed: true);
        };
        // Several links in one paste would end up as one line in the box.
        _linkBox.TextChanged += (_, _) =>
        {
            Say("");
            if (LinkReader.Find(_linkBox.Text).Count > 1)
                AddText(_linkBox.Text, typed: true);
        };
        line.Children.Add(_linkBox);
        page.Children.Add(line);

        _notice = Note("");
        _notice.Margin = new Thickness(0, 8, 0, 0);
        _notice.Visibility = Visibility.Collapsed;
        AutomationProperties.SetLiveSetting(_notice, AutomationLiveSetting.Assertive);
        page.Children.Add(_notice);

        // The first time, and when there is a newer one
        _helperText = Note("");
        _helperBar = new ProgressBar { Margin = new Thickness(0, 6, 0, 0) };
        _helper = new StackPanel { Margin = new Thickness(0, 12, 0, 0), Visibility = Visibility.Collapsed, Children = { _helperText, _helperBar } };
        page.Children.Add(_helper);

        _cards.Margin = new Thickness(0, 12, 0, 0);
        page.Children.Add(_cards);
        _downloadAll = Do("Download all", () =>
        {
            foreach (var card in _cards.Children.OfType<LinkCard>().ToList())
                card.Download();
        });
        _downloadAll.HorizontalAlignment = System.Windows.HorizontalAlignment.Right;
        _downloadAll.Margin = new Thickness(0, 4, 0, 0);
        _downloadAll.Visibility = Visibility.Collapsed;
        page.Children.Add(_downloadAll);

        _pauseAll = Do("Pause all", () =>
        {
            if (_host.Queue.Jobs.Any(j => j.State is JobState.Running or JobState.Waiting)) _host.Queue.PauseAll();
            else _host.Queue.ResumeAll();
        });
        _activeHead = Head("Downloading", _pauseAll);
        page.Children.Add(_activeHead);
        page.Children.Add(_active);
        _endedHead = Head("Finished", Do("Clear the list", _host.Queue.ClearEnded));
        page.Children.Add(_endedHead);
        page.Children.Add(_ended);

        var logo = Logo(72);
        logo.HorizontalAlignment = System.Windows.HorizontalAlignment.Center;
        _emptyLogo = logo;
        TextBlock Line(TextBlock line, double above)
        {
            line.Margin = new Thickness(24, above, 24, 0);
            line.TextAlignment = TextAlignment.Center;
            return line;
        }

        var first = Text(T("Copy the address of a video, a song or a playlist, and paste it here"));
        _empty = new StackPanel
        {
            Margin = new Thickness(0, 96, 0, 0),
            Children = { logo, Line(first, 20), Line(Note(T("It works with more than a thousand sites. Only download what you have the right to.")), 4) },
        };
        page.Children.Add(_empty);

        page.AllowDrop = true;
        Drop += OnDrop;
        Sync();
        return page;
    }

    private static DockPanel Head(string text, Button action)
    {
        var head = new DockPanel { Margin = new Thickness(0, 20, 0, 8), Visibility = Visibility.Collapsed };
        DockPanel.SetDock(action, Dock.Right);
        head.Children.Add(action);
        var heading = Heading(text, first: true);
        heading.Margin = default;
        heading.VerticalAlignment = VerticalAlignment.Center;
        head.Children.Add(heading);
        return head;
    }

    // ── Links that come in ───────────────────────────────────────

    private void Paste() => AddText(AppSystem.ClipboardText(), typed: false);

    private void OnDrop(object sender, System.Windows.DragEventArgs e)
    {
        var text = e.Data.GetData(System.Windows.DataFormats.UnicodeText) as string ?? e.Data.GetData(System.Windows.DataFormats.Text) as string;
        if (e.Data.GetData(System.Windows.DataFormats.FileDrop) is string[] { Length: > 0 } files)
            text += "\n" + AppSystem.TextOf(files);
        e.Handled = true;
        Open("Downloads");
        AddText(text ?? "", typed: false);
    }

    /// <summary>Looks for links in a text and adds a card for each. From the box, the clipboard, a drop or a second start.</summary>
    public void AddText(string text, bool typed)
    {
        var links = LinkReader.Find(text);
        if (links.Count == 0)
        {
            if (!typed || text.Trim().Length > 0)
                Say(T(typed ? "This is not a link. A link starts with https://" : "There is no link on the clipboard. Copy one from the address bar of your browser first."));
            return;
        }

        if (_linkBox is not null)
            _linkBox.Text = "";
        Say(links.Count == LinkReader.Most ? T("Only the first {0} links were taken.", LinkReader.Most) : "");
        if (links.Count > MostCards)
        {
            var many = new ManyCard(_host, links);
            many.Closed += card => { _cards.Children.Remove(card); CardsChanged(); };
            _cards.Children.Insert(0, many);
        }
        else
        {
            foreach (var link in links.Reverse())
            {
                if (_cards.Children.OfType<LinkCard>().Any(card => card.Link == link))
                    continue;
                var card = new LinkCard(_host, link);
                card.Closed += closed => { _cards.Children.Remove(closed); CardsChanged(); };
                card.SitesWanted += () => Open("Sites");
                _cards.Children.Insert(0, card);
            }
        }

        CardsChanged();
        if (_pages.TryGetValue(DownloadsTab, out var page))
            page.ScrollToTop();
    }

    private void CardsChanged()
    {
        _downloadAll!.Visibility = _cards.Children.OfType<LinkCard>().Count() > 1 ? Visibility.Visible : Visibility.Collapsed;
        Sync();
    }

    private void Say(string text)
    {
        if (_notice is null)
            return;
        _notice.Text = text;
        _notice.Visibility = text.Length > 0 ? Visibility.Visible : Visibility.Collapsed;
    }

    // ── The list ─────────────────────────────────────────────────

    private void HookQueue()
    {
        _host.Queue.Changed += AskSync;
        _host.Fetcher.ToolLoading += HelperLoading;
        _host.Tools.Changed += HelperChanged;
        _tick.Tick += (_, _) => Tick();
    }

    private void UnhookQueue()
    {
        _tick.Stop();
        _host.Queue.Changed -= AskSync;
        _host.Fetcher.ToolLoading -= HelperLoading;
        _host.Tools.Changed -= HelperChanged;
    }

    /// <summary>From any thread. Many changes at once are shown once.</summary>
    private void AskSync()
    {
        if (Interlocked.Exchange(ref _syncAsked, 1) == 0)
            Dispatcher.BeginInvoke(() =>
            {
                Interlocked.Exchange(ref _syncAsked, 0);
                if (!_isClosed)
                    Sync();
            });
    }

    private void Sync()
    {
        if (_activeHead is null || _endedHead is null)
            return;
        var jobs = _host.Queue.Jobs;
        var going = jobs.Where(j => j.State is not (JobState.Done or JobState.Failed)).OrderByDescending(j => j.State == JobState.Running).ToList();
        var over = jobs.Where(j => j.State is JobState.Done or JobState.Failed).OrderByDescending(j => j.EndedAt).ToList();
        var known = jobs.Select(j => j.Id).ToHashSet();
        foreach (var gone in _rows.Keys.Where(id => !known.Contains(id)).ToList())
            _rows.Remove(gone);
        Arrange(_active, going);
        Arrange(_ended, over);

        bool busy = going.Any(j => j.State is JobState.Running or JobState.Waiting);
        _pauseAll!.Content = T(busy ? "Pause all" : "Go on with all");
        _activeHead.Visibility = going.Count > 0 ? Visibility.Visible : Visibility.Collapsed;
        _endedHead.Visibility = over.Count > 0 ? Visibility.Visible : Visibility.Collapsed;
        _empty!.Visibility = jobs.Count == 0 && _cards.Children.Count == 0 ? Visibility.Visible : Visibility.Collapsed;
        if (going.Any(j => j.State == JobState.Running)) _tick.Start();
        else if (_loading is null) _tick.Stop();
    }

    /// <summary>Puts the rows into this order, and leaves those alone that are already in their place.</summary>
    private void Arrange(StackPanel panel, List<Job> jobs)
    {
        int count = Math.Min(jobs.Count, _rowsShown);
        for (int i = 0; i < count; i++)
        {
            if (!_rows.TryGetValue(jobs[i].Id, out var row))
                _rows[jobs[i].Id] = row = new JobRow(_host, jobs[i], () => Open("Sites"));
            else
                row.Show(jobs[i]);
            if (i < panel.Children.Count && ReferenceEquals(panel.Children[i], row))
                continue;
            (row.Parent as StackPanel)?.Children.Remove(row);
            panel.Children.Insert(Math.Min(i, panel.Children.Count), row);
        }

        while (panel.Children.Count > count)
            panel.Children.RemoveAt(panel.Children.Count - 1);
        if (jobs.Count > count)
            panel.Children.Add(Do(T("Show {0} more", Math.Min(jobs.Count - count, RowsAtOnce)), () => { _rowsShown += RowsAtOnce; Sync(); }));
    }

    private void Tick()
    {
        if (!IsVisible)
            return;
        foreach (var row in _active.Children.OfType<JobRow>())
            row.Refresh();
        ShowHelperProgress();
    }

    // ── Helpers that are being fetched ───────────────────────────

    private void HelperLoading(ToolProgress progress)
    {
        bool first = _loading is null;
        _loading = progress;
        if (first)
            Dispatcher.BeginInvoke(() => { _tick.Start(); ShowHelperProgress(); });
    }

    private void HelperChanged(Tool tool)
    {
        _loading = null;
        Dispatcher.BeginInvoke(() =>
        {
            if (_isClosed)
                return;
            ShowHelperProgress();
            Sync();
            if (_currentTab == SitesTab)
                ShowHelpers();
        });
    }

    private void ShowHelperProgress()
    {
        if (_helper is null)
            return;
        _helper.Visibility = _loading is null ? Visibility.Collapsed : Visibility.Visible;
        if (_loading is not { } now)
            return;
        _helperText!.Text = now.Unpacking ? T("Unpacking {0}", Downloader.Name(now.Tool))
            : now.Total is > 0 and var total ? T("Getting {0}, {1} of {2}. This is only needed once.", Downloader.Name(now.Tool), Words.Size(now.Bytes), Words.Size(total))
            : T("Getting {0}. This is only needed once.", Downloader.Name(now.Tool));
        _helperBar!.IsIndeterminate = now.Unpacking || now.Total is not > 0;
        _helperBar.Maximum = 1;
        _helperBar.Value = now.Total is > 0 and var all ? (double)now.Bytes / all : 0;
    }
}
