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
using TextBlock = System.Windows.Controls.TextBlock;

namespace OddDownloader.UI;

public partial class MainWindow
{
    /// <summary>More links than this get one card together.</summary>
    private const int MostCards = 4;
    private const double MainHeight = 40;
    private const int RowsAtOnce = 60;

    private readonly StackPanel _cards = new(), _active = new(), _failed = new(), _ended = new();
    private readonly Dictionary<string, JobRow> _rows = [];
    private readonly DispatcherTimer _tick = new() { Interval = TimeSpan.FromMilliseconds(400) };
    private ChoicesCard? _choices;
    private Button? _paste, _folder, _getMany;
    private Wpf.Ui.Controls.TextBox? _linkBox, _manyBox;
    private FrameworkElement? _modes;
    private Wpf.Ui.Controls.ToggleSwitch? _auto;
    private StackPanel? _oneLink, _manyLinks;
    private DockPanel? _foundHead;
    private TextBlock? _foundFor, _notice, _emptyTitle, _emptyHow, _folderText, _pasteText;
    private StackPanel? _empty, _top;
    private HelperRow? _helpers;
    private DockPanel? _activeHead, _failedHead, _endedHead;
    private Button? _pauseAll, _startAll, _downloadAll, _clear;
    private int _syncAsked;
    /// <summary>For each of the lists, so that more of one does not push it down with more of those above.</summary>
    private readonly Dictionary<StackPanel, int> _rowsShown = [];
    private int _typedBefore;

    /// <summary>For tests, which leave the clipboard of the person alone.</summary>
    internal Func<string> Clipboard { get; set; } = AppSystem.ClipboardText;

    private StackPanel BuildDownloads()
    {
        // While something is looked for, only what was found is on the page.
        var page = _top = new StackPanel();
        page.Children.Add(MakeTopRow());

        // The main thing: one click. The link, the button, and how to get it are one card.
        var words = new StackPanel { Orientation = System.Windows.Controls.Orientation.Horizontal, HorizontalAlignment = System.Windows.HorizontalAlignment.Center };
        var clip = ClipboardIcon("TextOnAccentFillColorPrimaryBrush");
        clip.Margin = new Thickness(0, 0, 8, 0);
        words.Children.Add(clip);
        _pasteText = Text("");
        (_pasteText.FontWeight, _pasteText.TextWrapping) = (FontWeights.SemiBold, TextWrapping.NoWrap);
        _pasteText.SetResourceReference(TextBlock.ForegroundProperty, "TextOnAccentFillColorPrimaryBrush");
        words.Children.Add(_pasteText);
        _paste = new Button
        {
            Content = words, Height = MainHeight, Padding = new Thickness(16, 0, 16, 0), Appearance = Wpf.Ui.Controls.ControlAppearance.Primary, VerticalAlignment = VerticalAlignment.Top, Margin = new Thickness(8, 0, 0, 0),
            ToolTip = T("Takes the link that you have copied") + " (" + OddSnap.Helpers.HotkeyFormatter.Shown("Ctrl+V") + ")",
        };
        _paste.Click += (_, _) => Paste();
        var line = new Grid { ColumnDefinitions = { new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) }, new ColumnDefinition { Width = GridLength.Auto } } };
        line.Children.Add(MakeOneLink());
        line.Children.Add(MakeManyLinks());
        Grid.SetColumn(_paste, 1);
        line.Children.Add(_paste);
        ShowMode();
        _choices = new ChoicesCard(_host);
        var card = new Border { Child = new StackPanel { Children = { line, _choices } }, Margin = new Thickness(0, 12, 0, 12) }.Styled("SettingCard");
        card.Padding = new Thickness(16, 16, 16, 8);
        page.Children.Add(card);

        _notice = Note("");
        _notice.Margin = new Thickness(0, 0, 0, 12);
        _notice.TextAlignment = TextAlignment.Center;
        _notice.Visibility = Visibility.Collapsed;
        Announce(_notice, AutomationLiveSetting.Assertive);
        page.Children.Add(_notice);

        // In a narrow window the box with the words is out of sight, and nobody should wonder where the rest of the page went.
        _foundFor = Text("");
        (_foundFor.TextWrapping, _foundFor.TextTrimming, _foundFor.VerticalAlignment) = (TextWrapping.NoWrap, TextTrimming.CharacterEllipsis, VerticalAlignment.Center);
        var away = Do("Show everything", () => { SearchBox.Text = ""; _paste.Focus(); });
        DockPanel.SetDock(away, Dock.Right);
        _foundHead = new DockPanel { Visibility = Visibility.Collapsed, Children = { away, _foundFor } };
        page = new StackPanel { Children = { _foundHead, _top } };
        _helpers = new HelperRow(_host, stays: false);
        // Apart from the choices: Linux and the Mac join cards that touch.
        page.Children.Add(new StackPanel { Margin = new Thickness(0, 8, 0, 0), Children = { _helpers.View } });

        _cards.Margin = new Thickness(0, 4, 0, 0);
        page.Children.Add(_cards);
        _downloadAll = Do("Download all", () =>
        {
            foreach (var card in _cards.Children.OfType<LinkCard>().ToList())
                card.Download();
        });
        _closeBad = Do("Close all that did not work", () => { foreach (var card in _cards.Children.OfType<LinkCard>().Where(c => c.DidNotWork).ToList()) card.Close(); });
        _closeBad.Margin = new Thickness(0, 0, 8, 0);
        _downloadAll.Visibility = _closeBad.Visibility = Visibility.Collapsed;
        page.Children.Add(new StackPanel { Orientation = System.Windows.Controls.Orientation.Horizontal, HorizontalAlignment = System.Windows.HorizontalAlignment.Right, Margin = new Thickness(0, 4, 0, 0), Children = { _closeBad, _downloadAll } });

        _pauseAll = Do("Pause all", () =>
        {
            if (_host.Queue.CanPauseAll == true) _host.Queue.PauseAll();
            else _host.Queue.ResumeAll();
        });
        _startAll = Do("Start all now", () => _host.Queue.StartAllNow());
        _startAll.Margin = new Thickness(0, 0, 8, 0);
        // Each head keeps its distance from the list above it. The first one has nothing above it but the choices.
        var lists = new StackPanel { Margin = new Thickness(0, -12, 0, 0) };
        page.Children.Add(lists);
        lists.Children.Add(_activeHead = Head("Downloading", _startAll, _pauseAll));
        lists.Children.Add(_active);

        var again = Do("Try all again", () => { foreach (var id in _bad.ToList()) _host.Queue.Resume(id); });
        again.Margin = new Thickness(0, 0, 8, 0);
        lists.Children.Add(_failedHead = Head("Did not work", again, Do("Clear", () => _host.Queue.ClearEnded(failed: true, only: _bad.ToHashSet()))));
        lists.Children.Add(_failed);

        // Only what can be seen goes. Those that a word has hidden stay.
        lists.Children.Add(_endedHead = Head("Finished", _clear = DoTwice("Clear the list", () => IsSearching ? T("Clear these {0}?", _found.Count) : T("Clear all {0}?", _found.Count),
            () => { _host.Queue.ClearEnded(only: _found.ToHashSet()); _linkBox?.Focus(); })));
        _clear.ToolTip = T("The files stay.");
        lists.Children.Add(_ended);
        page.Children.Add(_empty = MakeEmpty());

        page.AllowDrop = true;
        Drop += OnDrop;
        _host.Settings.Changed += ChoicesChanged;
        Sync();
        return page;
    }

    /// <summary>One link or many, Auto, and where files go.</summary>
    private Grid MakeTopRow()
    {
        // In line with what is below: the tabs at the left edge, the rest at the right one.
        var row = new Grid();
        row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        row.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        _modes = WithIndicator(Tabs("One link or many", _host.Settings.ManyLinks ? 1 : 0, index =>
        {
            if (_host.Settings.ManyLinks != (index == 1)) _host.Settings.Change(s => s.ManyLinks = index == 1);
        }, "One link", "Many links"));
        _modes.Margin = new Thickness(_modes.Margin.Left, 0, 16, 0);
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
        _folder = new Button { Content = inside, Height = Sizes.ControlHeight, Padding = new Thickness(12, 0, 12, 0), Margin = new Thickness(0, 0, 16, 0), HorizontalAlignment = System.Windows.HorizontalAlignment.Right, VerticalAlignment = VerticalAlignment.Center };
        _folder.Click += (_, _) => ChooseFolder();
        Grid.SetColumn(_folder, 1);
        row.Children.Add(_folder);
        Grid.SetColumn(auto, 2);
        row.Children.Add(auto);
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
        _linkBox = new Wpf.Ui.Controls.TextBox { PlaceholderText = T("Type a link, or words to search for"), Height = MainHeight, VerticalContentAlignment = VerticalAlignment.Center, FontSize = Sizes.Text, ClearButtonEnabled = false };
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
        return _oneLink = new StackPanel { Children = { _linkBox } };
    }

    /// <summary>One word with a dot in it is a link that is not whole, and not a search.</summary>
    private static bool LooksLikeLink(string text) => text.Contains("://") || !text.Trim().Contains(' ') && text.Trim().TrimEnd('.').Contains('.');

    private Button? _closeBad;

    /// <summary>The finished ones and those that did not work, as far as the list shows them.</summary>
    private List<string> _found = [], _bad = [];

    private bool IsSearching => SearchBox.Text.Trim().Length > 0;

    private StackPanel MakeManyLinks()
    {
        _manyBox = new Wpf.Ui.Controls.TextBox { PlaceholderText = T("One link on each line"), Height = 112, FontSize = Sizes.Text, ClearButtonEnabled = false, AcceptsReturn = true, TextWrapping = TextWrapping.NoWrap, VerticalContentAlignment = VerticalAlignment.Top, VerticalScrollBarVisibility = ScrollBarVisibility.Auto, Padding = new Thickness(12, 8, 12, 8) };
        AutomationProperties.SetName(_manyBox, T("Links"));
        _getMany = Do("Download", TakeMany, main: true);
        _getMany.HorizontalAlignment = System.Windows.HorizontalAlignment.Left;
        _getMany.Margin = new Thickness(0, 8, 0, 0);
        _manyBox.TextChanged += (_, _) => { Say(""); CountMany(); SaveOpenLinks(); };
        CountMany();
        return _manyLinks = new StackPanel { Children = { _manyBox, _getMany } };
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

    private StackPanel MakeEmpty()
    {
        _emptyTitle = Text("");
        (_emptyTitle.FontSize, _emptyTitle.FontWeight, _emptyTitle.TextAlignment) = (Sizes.Subtitle, FontWeights.SemiBold, TextAlignment.Center);
        Announce(_emptyTitle);
        _emptyHow = Quiet(T("Copy the address of a video, a song, or a playlist, and paste it above."));
        (_emptyHow.TextAlignment, _emptyHow.MaxWidth, _emptyHow.Margin) = (TextAlignment.Center, 360, new Thickness(0, 4, 0, 0));
        var arrow = Text("\uE896", "SettingIconGlyph");
        (arrow.FontSize, arrow.Margin, arrow.HorizontalAlignment, arrow.Opacity) = (40, new Thickness(0, 0, 0, 16), System.Windows.HorizontalAlignment.Center, 0.6);
        return new StackPanel { Margin = new Thickness(0, 56, 0, 0), Children = { arrow, _emptyTitle, _emptyHow } };
    }

    private void ShowFoundHead()
    {
        if (_foundHead is null) return;
        _foundFor!.Text = T("Results for {0}", SearchBox.Text.Trim());
        _foundHead.Visibility = IsSearching && _narrow == true ? Visibility.Visible : Visibility.Collapsed;
    }

    /// <summary>The first button of the first thing that was found.</summary>
    private void FocusFirst()
    {
        if (new[] { _active, _failed, _ended }.SelectMany(p => p.Children.OfType<JobRow>()).FirstOrDefault() is { } row)
            row.MoveFocus(new TraversalRequest(FocusNavigationDirection.First));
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
        SearchBox.Text = "";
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

    /// <summary>From a row of the list, to choose something else.</summary>
    private void ShowCard(string link, bool wholeList)
    {
        SearchBox.Text = "";
        AddCard(link, auto: false, wholeList);
        ToTop();
    }

    private void AddCard(LinkCard card)
    {
        card.Closed += closed =>
        {
            // Whoever uses the keyboard goes on with the next link, and not at the beginning of the window.
            if (closed.IsKeyboardFocusWithin && !_isClosed) (_host.Settings.ManyLinks ? _manyBox : _linkBox)?.Focus();
            _cards.Children.Remove(closed);
            CardsChanged();
        };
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
        var all = _host.OpenLinks.Load();
        if (all.Where(l => l.Draft).Select(l => l.Link).ToList() is { Count: > 0 } drafts) _manyBox!.Text = string.Join('\n', drafts) + "\n";
        var before = all.Where(l => !l.Draft).ToList();
        foreach (var group in before.Where(l => l.Together).GroupBy(l => (Key: Job.MakeKey("", "", "", null, l.Choice ?? new()), l.StartAt)))
            AddMany([.. group.Select(l => l.Link)], group.First());
        foreach (var link in before.Where(l => !l.Together).Reverse())
            AddCard(new LinkCard(_host, link));
        _broughtBack = true;
        CardsChanged();
    }

    private bool _broughtBack;

    private void SaveOpenLinks()
    {
        // Not before the old ones are here again, or they would be forgotten.
        if (!_broughtBack || _isClosed) return;
        _host.OpenLinks.Save(_cards.Children.OfType<UIElement>().SelectMany(c => c switch { LinkCard { Open: { } one } => [one], ManyCard many => many.Open, _ => Enumerable.Empty<OpenLink>() })
            .Concat(LinkReader.Find(_manyBox!.Text).Select(link => new OpenLink { Link = link, Draft = true })));
    }

    /// <summary>Links are looked at whose videos are downloaded without another click. Those that wait for an answer do not count.</summary>
    public bool IsLooking => !_host.Helpers.IsAsking && (_cards.Children.OfType<LinkCard>().Any(c => c.IsOnItsWay) || _cards.Children.OfType<ManyCard>().Any(c => c.IsOnItsWay));

    /// <summary>One of those links is known now, or did not work.</summary>
    public event Action? Looked;

    private void CardsChanged()
    {
        if (_isClosed) return;
        SaveOpenLinks();
        if (!IsLooking) Looked?.Invoke();
        _closeBad!.Visibility = _cards.Children.OfType<LinkCard>().Count(c => c.DidNotWork) > 1 ? Visibility.Visible : Visibility.Collapsed;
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
        _host.Helpers.Changed += AskSync;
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
        _host.Helpers.Changed -= AskSync;
        _helpers?.Close();
        _host.Tools.Changed -= HelperChanged;
    }

    /// <summary>From any thread. Many changes at once are shown once.</summary>
    private void AskSync()
    {
        if (Interlocked.Exchange(ref _syncAsked, 1) == 0) AskSync(DispatcherPriority.Normal);
    }

    private void AskSync(DispatcherPriority when) => Dispatcher.BeginInvoke(when, () =>
    {
        if (when == DispatcherPriority.Normal) Interlocked.Exchange(ref _syncAsked, 0);
        if (!_isClosed)
            Sync();
    });

    private void Sync()
    {
        if (_activeHead is null || _endedHead is null)
            return;
        // "uber" finds "Über" too.
        var wanted = SearchBox.Text.Trim();
        bool Has(string text) => System.Globalization.CultureInfo.CurrentCulture.CompareInfo.IndexOf(text, wanted, System.Globalization.CompareOptions.IgnoreCase | System.Globalization.CompareOptions.IgnoreNonSpace) >= 0;
        var all = _host.Queue.Jobs;
        var jobs = wanted.Length == 0 ? all : [.. all.Where(j => Has(j.Title) || Has(j.Site))];
        var going = jobs.Where(j => j.State is not (JobState.Done or JobState.Failed)).OrderByDescending(j => j.State == JobState.Running).ToList();
        var failed = jobs.Where(j => j.State == JobState.Failed).OrderByDescending(j => j.EndedAt).ToList();
        var over = jobs.Where(j => j.State == JobState.Done).OrderByDescending(j => j.EndedAt).ToList();
        var known = all.Select(j => j.Id).ToHashSet();
        foreach (var gone in _rows.Keys.Where(id => !known.Contains(id)).ToList())
            _rows.Remove(gone);
        (_found, _bad) = ([.. over.Select(j => j.Id)], [.. failed.Select(j => j.Id)]);
        // Making a row takes far longer than showing it. What can be seen comes first, and the rest once nobody waits.
        var mayMake = _rows.Count == 0 ? Math.Max(12, (int)(ActualHeight / 60)) : 8;
        Arrange(_active, going, ref mayMake);
        Arrange(_failed, failed, ref mayMake);
        Arrange(_ended, over, ref mayMake);
        if (mayMake < 0) AskSync(DispatcherPriority.Background);
        var asking = _host.Helpers.HoldUpLinks;
        foreach (var card in _cards.Children.OfType<LinkCard>()) card.WaitForHelpers(asking);

        ShowFoundHead();
        _top!.Visibility = _cards.Visibility = wanted.Length == 0 ? Visibility.Visible : Visibility.Collapsed;
        var pause = _host.Queue.CanPauseAll;
        _pauseAll!.Visibility = pause is null || wanted.Length > 0 ? Visibility.Collapsed : Visibility.Visible;
        _startAll!.Visibility = wanted.Length == 0 && going.Count(_host.Queue.IsLater) > 1 ? Visibility.Visible : Visibility.Collapsed;
        _pauseAll.Content = T(pause == false ? "Resume all" : "Pause all");
        // Nothing is on its way when all of them wait for a time or are paused.
        ((TextBlock)_activeHead.Children[1]).Text = T(going.Any(j => j.State == JobState.Running || j.State == JobState.Waiting && !_host.Queue.IsLater(j)) ? "Downloading" : "Waiting");
        _activeHead.Visibility = going.Count > 0 ? Visibility.Visible : Visibility.Collapsed;
        _failedHead!.Visibility = failed.Count > 0 ? Visibility.Visible : Visibility.Collapsed;
        _endedHead.Visibility = over.Count > 0 ? Visibility.Visible : Visibility.Collapsed;
        _empty!.Visibility = jobs.Count == 0 && (wanted.Length > 0 || _cards.Children.Count == 0) ? Visibility.Visible : Visibility.Collapsed;
        var none = T(all.Count > 0 && wanted.Length > 0 ? "No downloads match your search" : "No downloads yet");
        if (_emptyTitle!.Text != none) _emptyTitle.Text = none;
        _emptyHow!.Visibility = wanted.Length > 0 ? Visibility.Collapsed : Visibility.Visible;
        if (going.Any(j => j.State == JobState.Running)) _tick.Start();
        else _tick.Stop();
    }

    /// <summary>Puts the rows into this order, and leaves those alone that are already in their place.</summary>
    /// <param name="mayMake">How many rows may still be made. Below 0 when some are missing.</param>
    private void Arrange(StackPanel panel, List<Job> jobs, ref int mayMake)
    {
        int place = 0, most = _rowsShown.GetValueOrDefault(panel, RowsAtOnce);
        foreach (var job in jobs.Take(most))
        {
            if (_rows.TryGetValue(job.Id, out var row))
                row.Show(job);
            else if (mayMake <= 0)
            {
                mayMake = -1;
                continue;
            }
            else
            {
                mayMake--;
                _rows[job.Id] = row = new JobRow(_host, job, () => Open("Sites"), link => ShowCard(link, wholeList: true), link => ShowCard(link, wholeList: false));
            }
            int at = place++;
            if (at < panel.Children.Count && ReferenceEquals(panel.Children[at], row))
                continue;
            (row.Parent as StackPanel)?.Children.Remove(row);
            panel.Children.Insert(Math.Min(at, panel.Children.Count), row);
        }

        while (panel.Children.Count > place)
            panel.Children.RemoveAt(panel.Children.Count - 1);
        if (jobs.Count > most)
            panel.Children.Add(Do(T("Show {0} more", Math.Min(jobs.Count - most, RowsAtOnce)), () => { _rowsShown[panel] = most + RowsAtOnce; Sync(); }));
    }

    internal void Tick()
    {
        if (!IsVisible)
            return;
        foreach (var row in _active.Children.OfType<JobRow>())
            row.Refresh();
        _choices?.Tick();
    }

    // ── Helpers that are being fetched ───────────────────────────

    private void HelperChanged(Tool tool) => Dispatcher.BeginInvoke(() =>
    {
        if (!_isClosed && SettingsTabs.Contains(_currentTab)) ShowHelpers();
    });
}
