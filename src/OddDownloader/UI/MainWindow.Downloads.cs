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

    private readonly StackPanel _cards = new(), _active = new(), _failed = new(), _ended = new();
    private readonly Dictionary<string, JobRow> _rows = [];
    private readonly DispatcherTimer _tick = new() { Interval = TimeSpan.FromMilliseconds(400) };
    private ChoicesCard? _choices;
    private Button? _paste, _folder, _getMany;
    private Wpf.Ui.Controls.TextBox? _linkBox, _manyBox, _filter;
    private FrameworkElement? _modes;
    private Wpf.Ui.Controls.ToggleSwitch? _auto;
    private StackPanel? _oneLink, _manyLinks;
    private TextBlock? _notice, _helperText, _folderText, _pasteText;
    private StackPanel? _helper, _empty;
    private Border? _start;
    private ProgressBar? _helperBar;
    private DockPanel? _activeHead, _failedHead, _endedHead;
    private Button? _pauseAll, _downloadAll;
    private int _syncAsked;
    private int _rowsShown = RowsAtOnce;
    private int _typedBefore;
    private ToolProgress? _loading;

    /// <summary>For tests, which leave the clipboard of the person alone.</summary>
    internal Func<string> Clipboard { get; set; } = AppSystem.ClipboardText;

    private StackPanel BuildDownloads()
    {
        var page = new StackPanel();
        page.Children.Add(MakeTopRow());

        // The main thing: one click
        var words = new StackPanel { Orientation = System.Windows.Controls.Orientation.Horizontal, HorizontalAlignment = System.Windows.HorizontalAlignment.Center };
        var clip = ClipboardIcon();
        clip.Margin = new Thickness(0, 0, 12, 0);
        words.Children.Add(clip);
        _pasteText = Text("");
        (_pasteText.FontSize, _pasteText.FontWeight, _pasteText.TextWrapping) = (16, FontWeights.SemiBold, TextWrapping.NoWrap);
        words.Children.Add(_pasteText);
        var keys = Keys("Ctrl+V");
        keys.Margin = new Thickness(16, 0, 0, 0);
        words.Children.Add(keys);
        _paste = new Button { Content = words, Height = 72, HorizontalAlignment = System.Windows.HorizontalAlignment.Stretch, HorizontalContentAlignment = System.Windows.HorizontalAlignment.Center, Margin = new Thickness(0, 12, 0, 12), ToolTip = T("Takes the link that you have copied") };
        _paste.Click += (_, _) => Paste();
        page.Children.Add(_paste);

        page.Children.Add(MakeOneLink());
        page.Children.Add(MakeManyLinks());
        ShowMode();

        _notice = Note("");
        _notice.Margin = new Thickness(0, 0, 0, 12);
        _notice.TextAlignment = TextAlignment.Center;
        _notice.Visibility = Visibility.Collapsed;
        Announce(_notice, AutomationLiveSetting.Assertive);
        page.Children.Add(_notice);

        page.Children.Add(_choices = new ChoicesCard(_host));

        // The first time, and when there is a newer one
        _helperText = Note("");
        _helperBar = new ProgressBar { Margin = new Thickness(0, 8, 0, 0) };
        _helper = new StackPanel { Margin = new Thickness(0, 12, 0, 0), Visibility = Visibility.Collapsed, Children = { _helperText, _helperBar } };
        page.Children.Add(_helper);
        _start = MakeStart();
        // Apart from the choices: Linux and the Mac join cards that touch.
        page.Children.Add(new StackPanel { Margin = new Thickness(0, 8, 0, 0), Children = { _start } });

        _cards.Margin = new Thickness(0, 4, 0, 0);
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
        page.Children.Add(_activeHead = Head("Downloading", _pauseAll));
        page.Children.Add(_active);

        var again = Do("Try all again", () => { foreach (var job in _host.Queue.Jobs.Where(j => j.State == JobState.Failed)) _host.Queue.Resume(job.Id); });
        again.Margin = new Thickness(0, 0, 8, 0);
        page.Children.Add(_failedHead = Head("Did not work", again, Do("Clear", () => _host.Queue.ClearEnded(failed: true))));
        page.Children.Add(_failed);

        _filter = new Wpf.Ui.Controls.TextBox { Width = 160, Height = Sizes.ControlHeight, PlaceholderText = T("Find in the list"), ClearButtonEnabled = false, Margin = new Thickness(0, 0, 8, 0) };
        AutomationProperties.SetName(_filter, T("Find in the list"));
        _filter.TextChanged += (_, _) => Sync();
        page.Children.Add(_endedHead = Head("Finished", _filter, Do("Clear the list", () => _host.Queue.ClearEnded())));
        page.Children.Add(_ended);
        page.Children.Add(_empty = MakeEmpty());

        page.AllowDrop = true;
        Drop += OnDrop;
        _host.Settings.Changed += ChoicesChanged;
        ShowStart();
        Sync();
        return page;
    }

    /// <summary>One link or many, Auto, and where files go.</summary>
    private Grid MakeTopRow()
    {
        var row = new Grid { HorizontalAlignment = System.Windows.HorizontalAlignment.Center };
        row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        row.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        _modes = WithIndicator(Tabs("One link or many", _host.Settings.ManyLinks ? 1 : 0, index =>
        {
            if (_host.Settings.ManyLinks != (index == 1)) _host.Settings.Change(s => s.ManyLinks = index == 1);
        }, "One link", "Many links"));
        _modes.Margin = new Thickness(0, 0, 16, 0);
        row.Children.Add(_modes);

        _auto = Switch(_host.Settings.Auto, on =>
        {
            if (_host.Settings.Auto == on) return;
            _host.Settings.Change(s => s.Auto = on);
            Say(T(on ? "A link that you paste is downloaded at once now." : "You see the video first now, and download it with a click."));
        });
        _auto.VerticalAlignment = VerticalAlignment.Center;
        _auto.ToolTip = T("A link that you paste is downloaded at once, with the choices below. Without it, you see the video first.");
        AutomationProperties.SetName(_auto, T("Auto"));
        AutomationProperties.SetHelpText(_auto, _auto.ToolTip as string);
        var name = Text(T("Auto"));
        name.Margin = new Thickness(0, 0, 8, 0);
        name.ToolTip = _auto.ToolTip;
        var auto = new StackPanel { Orientation = System.Windows.Controls.Orientation.Horizontal, VerticalAlignment = VerticalAlignment.Center, Children = { name, _auto } };
        Grid.SetColumn(auto, 1);
        row.Children.Add(auto);

        var icon = Text("\uE8B7", "SettingIconGlyph");
        (icon.FontSize, icon.Margin) = (16, new Thickness(0, 0, 8, 0));
        _folderText = Text("");
        (_folderText.TextWrapping, _folderText.TextTrimming) = (TextWrapping.NoWrap, TextTrimming.CharacterEllipsis);
        OddSnap.Services.LocalizationService.SetIsLeftToRight(_folderText, true);
        OddSnap.Services.LocalizationService.SetSkipContentLocalization(_folderText, true);
        var inside = new DockPanel();
        DockPanel.SetDock(icon, Dock.Left);
        inside.Children.Add(icon);
        inside.Children.Add(_folderText);
        _folder = new Button { Content = inside, Height = Sizes.ControlHeight, Padding = new Thickness(12, 0, 12, 0), Margin = new Thickness(16, 0, 0, 0), VerticalAlignment = VerticalAlignment.Center };
        _folder.Click += (_, _) => ChooseFolder();
        Grid.SetColumn(_folder, 2);
        row.Children.Add(_folder);
        ShowFolder();
        return row;
    }

    private void ShowFolder()
    {
        var folder = _host.Settings.RealFolder;
        _folderText!.Text = _small && System.IO.Path.GetFileName(folder) is { Length: > 0 } last ? last : Words.Short(folder);
        _folder!.ToolTip = T("Files go to {0}. Click to change it.", folder);
        AutomationProperties.SetName(_folder, T("Save to {0}", folder));
    }

    internal void ChooseFolder()
    {
        var dialog = new Microsoft.Win32.OpenFolderDialog { Title = T("Where to save downloads"), InitialDirectory = _host.Settings.RealFolder };
        if (dialog.ShowDialog(this) == true)
            _host.Settings.Change(s => s.Folder = dialog.FolderName);
    }

    /// <summary>For those who type a link, or do not have one yet.</summary>
    private StackPanel MakeOneLink()
    {
        _linkBox = new Wpf.Ui.Controls.TextBox { PlaceholderText = T("Or type a link, or words to search for"), Height = Sizes.ControlHeight, FontSize = Sizes.Text, ClearButtonEnabled = false };
        AutomationProperties.SetName(_linkBox, T("Link, or words to search for"));
        _linkBox.PreviewKeyDown += (_, e) =>
        {
            if (e.Key != Key.Enter)
                return;
            e.Handled = true;
            if (LinkReader.Find(_linkBox.Text).Count == 0 && !LooksLikeLink(_linkBox.Text)) Search(_linkBox.Text);
            else AddText(_linkBox.Text, typed: true);
        };
        _linkBox.TextChanged += (_, _) =>
        {
            Say("");
            var (length, before) = (_linkBox.Text.Length, _typedBefore);
            _typedBefore = length;
            // Nobody types this fast, so it was pasted. And several links would end up as one line in the box.
            if (length > before + 10 && LinkReader.Find(_linkBox.Text).Count == 1 || LinkReader.Find(_linkBox.Text).Count > 1)
                AddText(_linkBox.Text, typed: true);
        };
        return _oneLink = new StackPanel { Margin = new Thickness(0, 0, 0, 12), Children = { _linkBox } };
    }

    /// <summary>One word with a dot in it is a link that is not whole, and not a search.</summary>
    private static bool LooksLikeLink(string text) => text.Contains("://") || !text.Trim().Contains(' ') && text.Trim().TrimEnd('.').Contains('.');

    private StackPanel MakeManyLinks()
    {
        _manyBox = new Wpf.Ui.Controls.TextBox { PlaceholderText = T("One link on each line"), Height = 112, FontSize = Sizes.Text, ClearButtonEnabled = false, AcceptsReturn = true, TextWrapping = TextWrapping.NoWrap, VerticalContentAlignment = VerticalAlignment.Top, VerticalScrollBarVisibility = ScrollBarVisibility.Auto, Padding = new Thickness(12, 8, 12, 8) };
        AutomationProperties.SetName(_manyBox, T("Links"));
        _getMany = Do("Download", TakeMany, main: true);
        _getMany.HorizontalAlignment = System.Windows.HorizontalAlignment.Center;
        _getMany.Margin = new Thickness(0, 8, 0, 0);
        _manyBox.TextChanged += (_, _) => { Say(""); CountMany(); };
        CountMany();
        return _manyLinks = new StackPanel { Margin = new Thickness(0, 0, 0, 12), Children = { _manyBox, _getMany } };
    }

    private void CountMany()
    {
        var count = LinkReader.Find(_manyBox!.Text).Count;
        _getMany!.IsEnabled = count > 0;
        _getMany.Content = count == 0 ? T("Download") : count == 1 ? T("Download 1 link") : T("Download {0} links", count);
    }

    private void TakeMany()
    {
        var links = LinkReader.Find(_manyBox!.Text);
        _manyBox.Text = "";
        AddMany(links);
    }

    private void ShowMode()
    {
        var many = _host.Settings.ManyLinks;
        _pasteText!.Text = T(many ? "Paste links" : "Paste a link");
        AutomationProperties.SetName(_paste!, _pasteText.Text);
        _oneLink!.Visibility = many ? Visibility.Collapsed : Visibility.Visible;
        _manyLinks!.Visibility = many ? Visibility.Visible : Visibility.Collapsed;
    }

    /// <summary>The settings were changed, here or on the command line.</summary>
    private void ChoicesChanged()
    {
        if (!Dispatcher.CheckAccess())
        {
            Dispatcher.BeginInvoke(ChoicesChanged);
            return;
        }
        if (_isClosed || _choices is null) return;
        _choices.Refresh();
        ShowFolder();
        _auto!.IsChecked = _host.Settings.Auto;
        var tabs = ((System.Windows.Controls.Panel)((Grid)_modes!).Children[0]).Children.OfType<System.Windows.Controls.RadioButton>().ToList();
        tabs[_host.Settings.ManyLinks ? 1 : 0].IsChecked = true;
        ShowMode();
        foreach (var card in _cards.Children.OfType<LinkCard>()) card.Refresh();
    }

    private static StackPanel MakeEmpty()
    {
        var icon = Text("\uE896", "SettingIconGlyph");
        icon.FontSize = 24;
        icon.SetResourceReference(TextBlock.ForegroundProperty, "TextFillColorSecondaryBrush");
        var circle = new Border { Child = icon, Width = 64, Height = 64, CornerRadius = new CornerRadius(32), HorizontalAlignment = System.Windows.HorizontalAlignment.Center };
        circle.SetResourceReference(Border.BackgroundProperty, "ControlFillColorSecondaryBrush");
        var none = Text(T("No downloads yet"));
        (none.FontWeight, none.TextAlignment, none.Margin) = (FontWeights.SemiBold, TextAlignment.Center, new Thickness(0, 12, 0, 0));
        var how = Note(T("Copy the address of a video, a song, or a playlist, and paste it here."));
        (how.TextAlignment, how.Margin) = (TextAlignment.Center, new Thickness(0, 4, 0, 0));
        return new StackPanel { Margin = new Thickness(0, 32, 0, 0), MaxWidth = 420, Children = { circle, none, how } };
    }

    // ── The first start ──────────────────────────────────────────

    private TextBlock? _startText;
    private Button? _getHelpers;

    /// <summary>Nothing has to be done before the first link. It only says what is about to happen.</summary>
    private Border MakeStart()
    {
        _startText = Note(T("OddDownloader needs three free helpers: yt-dlp, FFmpeg, and Deno. They come from their makers with the first download, up to 170 MB. Only download what you have the right to."));
        _startText.Margin = new Thickness(0, 4, 16, 4);
        _startText.VerticalAlignment = VerticalAlignment.Center;
        Announce(_startText);
        _getHelpers = Do("Get them now", () => _ = GetHelpersAsync());
        var line = new DockPanel();
        DockPanel.SetDock(_getHelpers, Dock.Right);
        line.Children.Add(_getHelpers);
        line.Children.Add(_startText);
        return Card(line);
    }

    private void ShowStart()
    {
        if (_start is null) return;
        _start.Visibility = _loading is null && !(_host.Tools.IsReady(Tool.YtDlp) && _host.Tools.IsReady(Tool.Ffmpeg)) ? Visibility.Visible : Visibility.Collapsed;
    }

    private async Task GetHelpersAsync()
    {
        _getHelpers!.IsEnabled = false;
        try
        {
            foreach (var tool in Enum.GetValues<Tool>())
                await _host.Tools.NeedAsync(tool, HelperLoading, CancellationToken.None);
        }
        catch (Exception e) when (e is ToolException or System.Net.Http.HttpRequestException or System.IO.IOException or UnauthorizedAccessException or OperationCanceledException)
        {
            Log.Write("WARN", "helpers", "One could not be had.", e);
            _loading = null;
            _startText!.Text = T("This did not work. Check your connection and that there is enough space, then try again.");
            _getHelpers.Content = T("Try again");
            _getHelpers.IsEnabled = true;
            ShowHelperProgress();
        }
    }

    private static DockPanel Head(string text, params FrameworkElement[] actions)
    {
        var head = new DockPanel { Margin = new Thickness(0, 20, 0, 8), Visibility = Visibility.Collapsed };
        var side = new StackPanel { Orientation = System.Windows.Controls.Orientation.Horizontal };
        foreach (var action in actions) side.Children.Add(action);
        DockPanel.SetDock(side, Dock.Right);
        head.Children.Add(side);
        var heading = Heading(text, first: true);
        heading.Margin = default;
        heading.VerticalAlignment = VerticalAlignment.Center;
        head.Children.Add(heading);
        return head;
    }

    // ── Links that come in ───────────────────────────────────────

    internal void Paste() => AddText(Clipboard(), typed: false);

    private void OnDrop(object sender, System.Windows.DragEventArgs e)
    {
        var text = e.Data.GetData(System.Windows.DataFormats.UnicodeText) as string ?? e.Data.GetData(System.Windows.DataFormats.Text) as string;
        if (e.Data.GetData(System.Windows.DataFormats.FileDrop) is string[] { Length: > 0 } files)
            text += "\n" + AppSystem.TextOf(files);
        e.Handled = true;
        Open("Downloads");
        AddText(text ?? "", typed: false);
    }

    /// <summary>Looks for links in a text and gets them, or shows what they are first. From the box, the clipboard, a drop or a second start.</summary>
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
        var auto = _host.Settings.Auto;
        // Without Auto, many are looked over in the box first.
        if (!auto && (links.Count > MostCards || _host.Settings.ManyLinks))
        {
            if (!_host.Settings.ManyLinks) _host.Settings.Change(s => s.ManyLinks = true);
            var before = LinkReader.Find(_manyBox!.Text);
            _manyBox.Text = string.Join('\n', before.Union(links)) + "\n";
            _manyBox.CaretIndex = _manyBox.Text.Length;
        }
        else if (links.Count > MostCards)
            AddMany(links);
        else
            foreach (var link in links.Reverse())
                AddCard(link, auto);
        Say(links.Count == LinkReader.Most ? T("Only the first {0} links were taken.", LinkReader.Most) : "");
        ToTop();
    }

    private void AddMany(IReadOnlyList<string> links, OpenLink? before = null)
    {
        if (links.Count == 0) return;
        var many = new ManyCard(_host, links, before);
        many.Known += CardsChanged;
        many.Closed += card => { _cards.Children.Remove(card); CardsChanged(); };
        _cards.Children.Insert(0, many);
        CardsChanged();
        many.Start();
    }

    private void AddCard(string link, bool auto, bool wholeList = false, bool quiet = false)
    {
        if (_cards.Children.OfType<LinkCard>().Any(card => !wholeList && card.IsSame(link, auto ? _host.Choice : null)))
            return;
        AddCard(new LinkCard(_host, link, auto, wholeList, quiet));
    }

    private void AddCard(LinkCard card)
    {
        card.Closed += closed => { _cards.Children.Remove(closed); CardsChanged(); };
        card.SitesWanted += () => Open("Sites");
        card.Known += CardsChanged;
        card.Told += Say;
        _cards.Children.Insert(0, card);
        CardsChanged();
        card.Start();
    }

    internal void Search(string words)
    {
        if (words.Trim() is not { Length: > 0 } wanted) return;
        foreach (var old in _cards.Children.OfType<FoundCard>().ToList()) old.Close();
        // Whoever has looked at the title and the picture has chosen, so it is downloaded with or without Auto.
        var found = new FoundCard(_host, wanted, link => AddCard(link, auto: true));
        found.Closed += card => { _cards.Children.Remove(card); CardsChanged(); };
        _cards.Children.Insert(0, found);
        CardsChanged();
        ToTop();
    }

    private void ToTop()
    {
        if (_pages.TryGetValue(DownloadsTab, out var page))
            page.ScrollToTop();
    }

    /// <summary>The links that were still open when the app was closed.</summary>
    internal void BringBackLinks()
    {
        var before = _host.OpenLinks.Load();
        foreach (var group in before.Where(l => l.Together).GroupBy(l => (Key: Job.MakeKey("", "", "", null, l.Choice ?? new()), l.StartAt)))
            AddMany([.. group.Select(l => l.Link)], group.First());
        foreach (var link in before.Where(l => !l.Together).Reverse())
            AddCard(new LinkCard(_host, link));
        _broughtBack = true;
        CardsChanged();
    }

    private bool _broughtBack;

    /// <summary>Links are looked at whose videos are downloaded without another click.</summary>
    public bool IsLooking => _cards.Children.OfType<LinkCard>().Any(c => c.IsOnItsWay) || _cards.Children.OfType<ManyCard>().Any(c => c.IsOnItsWay);

    /// <summary>One of those links is known now, or did not work.</summary>
    public event Action? Looked;

    private void CardsChanged()
    {
        if (_isClosed) return;
        // Not before the old ones are here again, or they would be forgotten.
        if (_broughtBack)
            _host.OpenLinks.Save(_cards.Children.OfType<UIElement>().SelectMany(c => c switch { LinkCard { Open: { } one } => [one], ManyCard many => many.Open, _ => Enumerable.Empty<OpenLink>() }));
        if (!IsLooking) Looked?.Invoke();
        _downloadAll!.Visibility = _cards.Children.OfType<LinkCard>().Count(c => c.CanDownload) > 1 ? Visibility.Visible : Visibility.Collapsed;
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
        _noticing.Tick += (_, _) => Notice();
        _host.Queue.Changed += AskSync;
        _host.Following.Changed += FollowedChanged;
        _host.Fetcher.ToolLoading += HelperLoading;
        _host.Tools.Changed += HelperChanged;
        _tick.Tick += (_, _) => Tick();
    }

    // ── Links that are copied elsewhere ──────────────────────────

    private readonly DispatcherTimer _noticing = new() { Interval = TimeSpan.FromSeconds(1) };
    private readonly HashSet<string> _noticed = [];
    private string? _lastCopied;

    /// <summary>Starts or stops to look at the clipboard, as the settings say. What is on it now does not count.</summary>
    internal void ListenToClipboard()
    {
        if (_noticing.IsEnabled == _host.Settings.NoticeLinks) return;
        _lastCopied = _host.Settings.NoticeLinks ? Clipboard() : null;
        _noticing.IsEnabled = _host.Settings.NoticeLinks;
    }

    internal void Notice()
    {
        var text = Clipboard();
        if (text == _lastCopied) return;
        _lastCopied = text;
        // What was copied here is known here. And a whole text that has a link somewhere is not meant.
        if (text == AppSystem.LastCopied || LinkReader.Find(text) is not { Count: > 0 and <= MostCards } links || text.Trim().Length > links.Sum(l => l.Length + 8)) return;
        foreach (var link in links)
            if (_noticed.Add(link)) AddCard(link, _host.Settings.Auto, quiet: true);
    }

    private void UnhookQueue()
    {
        _noticing.Stop();
        // They are written down, and nobody waits for these any more.
        foreach (var card in _cards.Children.OfType<UIElement>().ToList())
        {
            if (card is LinkCard link) link.Close();
            else if (card is ManyCard many) many.Close();
        }
        _host.Settings.Changed -= ChoicesChanged;
        _tick.Stop();
        _host.Queue.Changed -= AskSync;
        _host.Following.Changed -= FollowedChanged;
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
        var failed = jobs.Where(j => j.State == JobState.Failed).OrderByDescending(j => j.EndedAt).ToList();
        var over = jobs.Where(j => j.State == JobState.Done).OrderByDescending(j => j.EndedAt).ToList();
        var known = jobs.Select(j => j.Id).ToHashSet();
        foreach (var gone in _rows.Keys.Where(id => !known.Contains(id)).ToList())
            _rows.Remove(gone);
        // Only when there is something to look for in.
        _filter!.Visibility = over.Count > 8 || _filter.Text.Length > 0 ? Visibility.Visible : Visibility.Collapsed;
        var wanted = _filter.Text.Trim();
        var shown = wanted.Length == 0 ? over : over.Where(j => j.Title.Contains(wanted, StringComparison.CurrentCultureIgnoreCase) || j.Site.Contains(wanted, StringComparison.CurrentCultureIgnoreCase)).ToList();
        Arrange(_active, going);
        Arrange(_failed, failed);
        Arrange(_ended, shown);
        if (over.Count > 0 && shown.Count == 0) _ended.Children.Add(Note(T("Nothing found")));

        bool busy = going.Any(j => j.State is JobState.Running or JobState.Waiting);
        _pauseAll!.Content = T(busy ? "Pause all" : "Resume all");
        // Nothing is on its way when all of them wait for a time or are paused.
        ((TextBlock)_activeHead.Children[1]).Text = T(going.Any(j => j.State == JobState.Running || j.State == JobState.Waiting && !_host.Queue.IsLater(j)) ? "Downloading" : "Waiting");
        _activeHead.Visibility = going.Count > 0 ? Visibility.Visible : Visibility.Collapsed;
        _failedHead!.Visibility = failed.Count > 0 ? Visibility.Visible : Visibility.Collapsed;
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
                _rows[jobs[i].Id] = row = new JobRow(_host, jobs[i], () => Open("Sites"), link => { AddCard(link, auto: false, wholeList: true); ToTop(); });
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

    internal void Tick()
    {
        if (!IsVisible)
            return;
        foreach (var row in _active.Children.OfType<JobRow>())
            row.Refresh();
        ShowHelperProgress();
        _choices?.Tick();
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
        ShowStart();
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
