using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using OddDownloader.Engine.Links;
using OddDownloader.Engine.Media;
using OddDownloader.Engine.Queue;
using OddDownloader.Engine.Tools;
using OddDownloader.Engine.YtDlp;
using OddDownloader.Services;
using static OddDownloader.UI.Parts;
using Button = Wpf.Ui.Controls.Button;
using CheckBox = System.Windows.Controls.CheckBox;
using HorizontalAlignment = System.Windows.HorizontalAlignment;
using Orientation = System.Windows.Controls.Orientation;
using ProgressBar = System.Windows.Controls.ProgressBar;
using TextBlock = System.Windows.Controls.TextBlock;

namespace OddDownloader.UI;

/// <summary>A link that was pasted: what it leads to, and what can be had of it.</summary>
internal sealed class LinkCard : Border
{
    private const int RowsAtOnce = 100;

    private readonly Downloader _host;
    private readonly CancellationTokenSource _stop = new();
    private readonly StackPanel _content = new();
    private readonly bool _quiet;
    private bool _wholeList;

    // With Auto: what the page said when the link was given. It can say something else by the time the link is known.
    private DownloadChoice? _asked;
    private readonly DateTimeOffset? _askedFor;
    private Failure? _problem;

    // What is chosen now. The rest is what the page says.
    private MediaInfo? _info;
    private PartChoice? _part;
    private int? _picked;
    private bool _filling;
    private readonly HashSet<int> _chosen = [];
    private IReadOnlyList<Offer> _videos = [];
    private System.Windows.Controls.ComboBox? _quality;
    private TextBlock? _hint, _sound;
    private CheckBox? _follow;
    private Button? _download;

    /// <param name="auto">A single video is downloaded as soon as it is known, and a list still asks which ones.</param>
    /// <param name="quiet">Nobody asked for this link, so nothing is said when there is no video behind it.</param>
    public LinkCard(Downloader host, string link, bool auto = false, bool wholeList = false, bool quiet = false)
    {
        _host = host;
        Link = link;
        (_wholeList, _quiet) = (wholeList, quiet);
        if (auto) (_asked, _askedFor) = (host.Choice, host.StartAt);
        this.Styled("SettingCard");
        Child = _content;
    }

    /// <summary>One that was still open when the app was closed.</summary>
    public LinkCard(Downloader host, OpenLink before) : this(host, before.Link, wholeList: before.WholeList) =>
        (_asked, _askedFor, _problem) = (before.Choice, before.StartAt, before.Problem);

    /// <summary>For the next start, or null for one that nobody asked for. An end without a reason is a computer that went off, so that one is looked at again.</summary>
    public OpenLink? Open => _quiet && _info is null ? null : new OpenLink { Link = Link, Choice = _asked, StartAt = _askedFor, WholeList = _wholeList, Problem = _problem is { Kind: FailureKind.Unknown, Detail: "" } ? null : _problem };

    /// <summary>It is downloaded without another click when it is known.</summary>
    public bool IsOnItsWay => _asked is not null && _info is null && _problem is null;

    /// <summary>It was looked at, and nothing came of it.</summary>
    public bool DidNotWork => _problem is not null;

    /// <summary>The same link, for the same kind of file.</summary>
    public bool IsSame(string link, DownloadChoice? asked) => Link == link && (_asked is null || asked is null || Job.MakeKey("", "", link, null, _asked) == Job.MakeKey("", "", link, null, asked));

    /// <summary>Only now, because what is known already ends the card at once, and somebody has to listen by then.</summary>
    public void Start()
    {
        if (_problem is { } before) ShowFailure(before);
        else _ = LookUpAsync();
    }

    public string Link { get; }

    /// <summary>The card is done with: its video is in the list, or was not wanted.</summary>
    public event Action<LinkCard>? Closed;

    /// <summary>The person wants to see the settings about sites.</summary>
    public event Action? SitesWanted;

    /// <summary>Something that is worth a line, because the card that did it is gone.</summary>
    public event Action<string>? Told;

    /// <summary>What is behind the link can be seen now, or why it can't.</summary>
    public event Action? Known;

    public bool CanDownload => _download is { IsEnabled: true };

    /// <summary>The choices of the page have changed.</summary>
    public void Refresh()
    {
        if (_info is null || _hint is null) return;
        _picked = null;
        FillQuality();
        CountChosen();
    }

    public void Close()
    {
        _stop.Cancel();
        Closed?.Invoke(this);
    }

    private async Task LookUpAsync()
    {
        _problem = null;
        ShowLooking();
        Known?.Invoke();
        try
        {
            var info = await _host.Fetcher.LookUpAsync(Link, _wholeList, _host.Queue.Options, _stop.Token);
            if (_stop.IsCancellationRequested)
                return;
            _info = info;
            _videos = ChoiceMaker.VideoOffers(info);
            if (_asked is not null && !info.IsList && !IsThere)
            {
                Take();
                return;
            }
            // From here on the person decides, and the page says how.
            _asked = null;
            Show(info);
            Known?.Invoke();
        }
        catch (OperationCanceledException) { }
        catch (FetchException e) { ShowFailure(e.Failure); }
        catch (Exception e) when (e is ToolException or System.Net.Http.HttpRequestException or System.IO.IOException or UnauthorizedAccessException or System.ComponentModel.Win32Exception)
        {
            Log.Write("ERROR", "look-up", e.GetType().Name, e);
            ShowFailure(new Failure(FailureKind.HelperMissing, Remedy.TryAgain, e.Message));
        }
    }

    private void ShowLooking()
    {
        _content.Children.Clear();
        var line = new DockPanel();
        var close = Icon("\uE711", T("Cancel"), Close);
        DockPanel.SetDock(close, Dock.Right);
        line.Children.Add(close);
        var words = new StackPanel { Margin = new Thickness(0, 4, 12, 4) };
        words.Children.Add(OneLine(Link));
        _looking = Note(T("Looking at the link"));
        Announce(_looking);
        words.Children.Add(_looking);
        words.Children.Add(_lookingBar = new ProgressBar { IsIndeterminate = true, Margin = new Thickness(0, 8, 0, 0) });
        line.Children.Add(words);
        _content.Children.Add(line);
    }

    private TextBlock? _looking;
    private ProgressBar? _lookingBar;

    /// <summary>Nothing happens to the link before somebody has said yes to the helpers.</summary>
    public void WaitForHelpers(bool waits)
    {
        if (_info is not null || _problem is not null || _looking is null) return;
        _looking.Text = T(waits ? "Waits for the helpers" : "Looking at the link");
        _lookingBar!.Visibility = waits ? Visibility.Collapsed : Visibility.Visible;
    }

    private void ShowFailure(Failure failure)
    {
        if (_quiet)
        {
            Close();
            return;
        }
        _problem = failure;
        Known?.Invoke();
        _content.Children.Clear();
        _content.Children.Add(FailureView(failure, OneLine(Link), Close, () => _ = LookUpAsync(), () => SitesWanted?.Invoke()));
    }

    /// <summary>What went wrong, what helps, and what the downloader said for those who want to know.</summary>
    public static StackPanel FailureView(Failure failure, UIElement about, Action close, Action again, Action sites)
    {
        var (title, help) = FailureWords.Say(failure.Kind);
        var all = new StackPanel();
        var top = new DockPanel();
        var x = Icon("\uE711", T("Remove"), close);
        DockPanel.SetDock(x, Dock.Right);
        top.Children.Add(x);
        var words = new StackPanel { Margin = new Thickness(0, 4, 12, 4) };
        words.Children.Add(about);
        var heading = Text(T(title));
        heading.FontWeight = FontWeights.SemiBold;
        heading.Margin = new Thickness(0, 4, 0, 0);
        heading.SetResourceReference(TextBlock.ForegroundProperty, "SystemFillColorCriticalBrush");
        Announce(heading, AutomationLiveSetting.Assertive);
        words.Children.Add(heading);
        if (help.Length > 0)
            words.Children.Add(Note(T(help)));
        top.Children.Add(words);
        all.Children.Add(top);

        var details = Note(failure.Detail);
        details.Visibility = Visibility.Collapsed;
        details.Margin = new Thickness(0, 8, 0, 0);
        OddSnap.Services.LocalizationService.SetIsLeftToRight(details, true);

        var buttons = new WrapPanel { Margin = new Thickness(0, 4, 0, 4) };
        void Add(Button button)
        {
            button.Margin = new Thickness(0, 4, 8, 0);
            buttons.Children.Add(button);
        }

        if (failure.Kind is not (FailureKind.Protected or FailureKind.BadLink))
            Add(Do("Try again", again));
        if (failure.Remedy is Remedy.TurnOnSignIn or Remedy.CloseBrowser or Remedy.UpdateHelpers)
            Add(Do("Open the settings for sites", sites));
        if (failure.Detail.Length > 0)
        {
            Button? show = null;
            Button? copy = null;
            show = Do("Show details", () =>
            {
                bool open = details.Visibility != Visibility.Visible;
                details.Visibility = open ? Visibility.Visible : Visibility.Collapsed;
                copy!.Visibility = details.Visibility;
                show!.Content = T(open ? "Hide details" : "Show details");
            });
            Add(show);
            copy = Do("Copy details", () => AppSystem.Copy(failure.Kind + "\n" + failure.Detail));
            copy.Visibility = Visibility.Collapsed;
            Add(copy);
        }

        all.Children.Add(buttons);
        all.Children.Add(details);
        return all;
    }

    private void Show(MediaInfo info)
    {
        _content.Children.Clear();

        // Above: the picture, the title and where it is from.
        var top = new Grid { ColumnDefinitions = { new ColumnDefinition { Width = GridLength.Auto }, new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) }, new ColumnDefinition { Width = GridLength.Auto } } };
        var close = Icon("\uE711", T("Remove"), Close);
        close.VerticalAlignment = VerticalAlignment.Top;
        Grid.SetColumn(close, 2);
        var picture = Picture(144, 81, info.IsList ? "\uE8FD" : _videos.Count == 0 ? "\uE767" : "\uE714",
            _host.Pictures.GetAsync(info.Picture ?? info.Entries.FirstOrDefault(e => e.Picture is not null)?.Picture, 288));
        picture.Margin = new Thickness(0, 4, 16, 0);
        top.Children.Add(picture);
        var words = new StackPanel { Margin = new Thickness(0, 4, 8, 0) };
        Grid.SetColumn(words, 1);
        var title = Text(info.IsList && info.ListTitle.Length > 0 ? info.ListTitle : info.Title.Length > 0 ? info.Title : Link);
        title.FontWeight = FontWeights.SemiBold;
        title.MaxHeight = 40;
        title.TextTrimming = TextTrimming.CharacterEllipsis;
        title.ToolTip = title.Text;
        words.Children.Add(title);
        var about = new List<string>();
        if (info.Uploader.Length > 0) about.Add(info.Uploader);
        if (info.IsList) about.Add(info.Entries.Count == 1 ? T("1 video") : T("{0} videos", info.Entries.Count));
        else if (IsLive) about.Add(T("Live now"));
        else if (info.Seconds is { } seconds) about.Add(Times.Say(seconds));
        if (info.Site.Length > 0) about.Add(info.Site);
        words.Children.Add(Note(string.Join(" · ", about)));

        // The sizes that this video has. What kind of file it becomes is chosen above, for all links.
        _quality = new System.Windows.Controls.ComboBox { MinWidth = 220, Margin = new Thickness(0, 8, 8, 0) };
        AutomationProperties.SetName(_quality, T("Quality"));
        _quality.SelectionChanged += (_, _) => QualityChanged();
        _sound = Note("");
        _sound.Margin = new Thickness(0, 8, 16, 0);
        _sound.VerticalAlignment = VerticalAlignment.Center;
        // The main button is up here, because a list or chapters below can be longer than the window.
        var go = new WrapPanel();
        if (!info.IsList)
        {
            go.Children.Add(_quality);
            go.Children.Add(_sound);
        }
        _download = Do(IsLive ? "Record" : "Download", Download, main: true);
        _download.Margin = new Thickness(0, 8, 0, 0);
        go.Children.Add(_download);
        words.Children.Add(go);
        _hint = Note("");
        _hint.Margin = new Thickness(0, 8, 0, 0);
        words.Children.Add(_hint);
        top.Children.Add(words);
        // After "Download" with the Tab key too.
        top.Children.Add(close);
        _content.Children.Add(top);

        if (info.IsList)
            _content.Children.Add(MakeList(info));
        else
            _follow = null;
        var part = info is { IsList: false, Seconds: null or > 1 } && !IsLive ? MakePart(info) : null;
        if (part is not null)
            _content.Children.Add(part);

        // Below: what is wanted less often.
        var more = new WrapPanel { Margin = new Thickness(0, 12, 0, 4) };
        if (part is not null)
            more.Children.Add(Toggle("Only a part", part));
        if (!info.IsList && !IsLive && !_host.Choice.OnlySubtitles && HasSubtitles)
        {
            var subtitles = Do("Only the subtitles", () => { _host.Add([_host.Queue.MakeJob(info, new DownloadChoice { OnlySubtitles = true }, null)]); Close(); });
            subtitles.Margin = new Thickness(more.Children.Count > 0 ? 8 : 0, 0, 0, 0);
            more.Children.Add(subtitles);
        }
        if (!info.IsList && !_wholeList && LinkReader.IsVideoInList(Link))
        {
            var list = Do("Show the whole list", () => { _wholeList = true; _picked = null; _ = LookUpAsync(); });
            list.Margin = new Thickness(more.Children.Count > 0 ? 8 : 0, 0, 0, 0);
            more.Children.Add(list);
        }

        if (more.Children.Count > 0)
            _content.Children.Add(more);
        FillQuality();
        CountChosen();
    }

    private Button Toggle(string text, UIElement part)
    {
        Button? button = null;
        button = Do(text, () =>
        {
            bool open = part.Visibility != Visibility.Visible;
            part.Visibility = open ? Visibility.Visible : Visibility.Collapsed;
            button!.Content = T(open ? "All of it" : text);
            if (!open)
                SetPart(null);
        });
        return button;
    }

    private bool IsLive => _info is { IsList: false, Live: LiveState.LiveNow };
    private bool HasSubtitles => _info is { } info && (info.SubtitleLanguages.Count > 0 || info.HasAutomaticSubtitles);

    // ── Quality ──────────────────────────────────────────────────

    private bool IsAudio => _info is { IsList: false } && _videos.Count == 0 && _info.Formats.Count > 0 || (_asked?.AudioOnly ?? _host.Settings.AudioOnly) && _info?.Formats.Any(f => f.HasAudio) != false;

    /// <summary>What the page says, with the size that was picked here and the part.</summary>
    private DownloadChoice Final
    {
        get
        {
            var choice = (_asked ?? _host.Choice) with { AudioOnly = IsAudio, Part = _part };
            if (choice.OnlySubtitles) return choice with { AudioOnly = false, Part = null };
            return _picked is { } height && !choice.AudioOnly ? choice with { MaxHeight = height, AnyCodec = false } : choice;
        }
    }

    private string Key => Job.MakeKey(_info!.Site, _info.Id, _info.Link, null, Final);
    /// <summary>What is live now is something else than an hour ago.</summary>
    private bool IsThere => IsLive ? _host.Queue.IsQueued(Key) : _host.Queue.AlreadyThere(Key) is not null || _host.Queue.IsQueued(Key);

    private void FillQuality()
    {
        if (_quality is null || _info is null)
            return;
        _filling = true;
        double share = ChoiceMaker.PartShare(_info, _part);
        var final = Final;
        bool sizes = !IsAudio && _videos.Count > 0 && !final.OnlySubtitles;
        _quality.Visibility = sizes ? Visibility.Visible : Visibility.Collapsed;
        _sound!.Visibility = sizes ? Visibility.Collapsed : Visibility.Visible;
        if (sizes)
            Fill(_quality, ChoiceMaker.Expected(_videos, Final)?.Height ?? 0, [.. _videos.Select(o => (Words.Say(o, share), o.Height ?? 0))]);
        else if (!_info.IsList)
            _sound.Text = Words.Say(new Job { Id = "", Link = Link, Folder = "", Choice = final with { Part = null } })
                + (!final.OnlySubtitles && ChoiceMaker.AudioBytes(_info, Final) is { } bytes ? " · " + T("about {0}", Words.Size((long)(bytes * share))) : "");
        _filling = false;
        ShowHint();
    }

    private void QualityChanged()
    {
        if (_filling || ChosenOffer is not { } offer)
            return;
        // For this video only. What is chosen above stays.
        _picked = offer.Name ?? offer.Height;
        ShowHint();
    }

    private Offer? ChosenOffer => _quality is not { SelectedIndex: >= 0 and var i } || _info is null or { IsList: true } || IsAudio || _host.Choice.OnlySubtitles ? null : _videos.ElementAtOrDefault(i);

    private void ShowHint()
    {
        if (_hint is null || _info is null)
            return;
        var offer = ChosenOffer;
        var text = "";
        if (IsLive && !IsThere)
            text = T("It is recorded from now until the stream is over, or until you stop it.");
        else if (!_info.IsList && _host.Choice.OnlySubtitles && !IsThere)
            text = HasSubtitles ? "" : T("The site shows no subtitles for this one.");
        else if (!_info.IsList && IsThere)
            text = T(_host.Queue.IsQueued(Key) ? "This one is in the list already." : "You already have this one. Downloading it again makes a second file.");
        else if (offer is not null && Words.Missing(_picked is null ? _host.Choice.MaxHeight : null, offer.Name ?? offer.Height) is { Length: > 0 } missing)
            text = missing;
        else if (offer is { PlaysEverywhere: false } && _host.Settings.Video == VideoKind.Mp4)
            text = T("Some TVs, older phones, and video editors can't play {0}.", offer.Codec.Length > 0 ? offer.Codec : T("this format"))
                + (_videos.FirstOrDefault(o => o.PlaysEverywhere) is { } plain && (plain.Name ?? plain.Height) is { } height ? " " + T("{0}p plays everywhere.", height) : "");
        else if (offer is not null && _videos.Any(o => !o.PlaysEverywhere && o.Height > offer.Height))
            text = T("Plays everywhere. The larger sizes need a newer player.");
        else if (_host.Settings.AudioOnly && IsAudio == false && !_info.IsList)
            text = T("There is no sound in this one, so it stays a video.");
        else if (!_host.Settings.AudioOnly && IsAudio && !_info.IsList)
            text = T("There is only sound here, so it becomes a sound file.");
        _hint.Text = text;
        _hint.Visibility = text.Length > 0 ? Visibility.Visible : Visibility.Collapsed;
    }

    // ── A part of it ─────────────────────────────────────────────

    private void SetPart(PartChoice? part)
    {
        _part = part is { IsEmpty: false } ? part : null;
        FillQuality();
    }

    private StackPanel MakePart(MediaInfo info)
    {
        var all = new StackPanel { Margin = new Thickness(0, 12, 0, 0), Visibility = Visibility.Collapsed };
        var from = TimeBox(T("From"), "0:00");
        var to = TimeBox(T("To"), info.Seconds is { } whole ? Times.Say(whole) : T("the end"));
        var note = Note("");
        Announce(note);
        var chapters = new List<CheckBox>();

        void Changed()
        {
            var picked = chapters.Where(c => c.IsChecked == true).Select(c => (string)c.Tag).ToList();
            from.IsEnabled = to.IsEnabled = picked.Count == 0;
            if (picked.Count > 0)
            {
                Say("", true);
                SetPart(new PartChoice { Chapters = picked });
                return;
            }

            double? start = from.Text.Trim().Length == 0 ? null : Times.Read(from.Text), end = to.Text.Trim().Length == 0 ? null : Times.Read(to.Text);
            bool wrong = from.Text.Trim().Length > 0 && start is null || to.Text.Trim().Length > 0 && end is null;
            if (wrong)
                Say(T("Write times like 1:30 or 1:02:03."), false);
            else if ((start ?? 0) >= (end ?? info.Seconds ?? double.MaxValue) || start > info.Seconds)
                Say(T("The part has to end after it starts, and be inside the video."), false);
            else
            {
                Say("", true);
                SetPart(new PartChoice { Start = start is > 0 ? start : null, End = info.Seconds is null || end < info.Seconds ? end : null });
                return;
            }
        }

        void Say(string text, bool good)
        {
            note.Text = text;
            note.Visibility = text.Length > 0 ? Visibility.Visible : Visibility.Collapsed;
            if (_download is not null)
                _download.IsEnabled = good;
        }

        all.IsVisibleChanged += (_, _) => { if (all.Visibility != Visibility.Visible && _download is not null) _download.IsEnabled = true; else Changed(); };
        from.TextChanged += (_, _) => Changed();
        to.TextChanged += (_, _) => Changed();
        var line = new StackPanel { Orientation = Orientation.Horizontal };
        foreach (var (name, box) in ((string, FrameworkElement)[])[(T("From"), from), (T("To"), to)])
        {
            var label = Text(name);
            label.Margin = new Thickness(line.Children.Count > 0 ? 16 : 0, 0, 8, 0);
            line.Children.Add(label);
            line.Children.Add(box);
        }

        all.Children.Add(line);
        note.Visibility = Visibility.Collapsed;
        all.Children.Add(note);
        if (info.Chapters.Count > 1)
        {
            var label = Note(T("Or whole chapters:"));
            label.Margin = new Thickness(0, 12, 0, 4);
            all.Children.Add(label);
            var list = new StackPanel();
            foreach (var chapter in info.Chapters.Take(200))
            {
                var box = new CheckBox { Content = OneLine($"{Times.Say(chapter.Start)}  {chapter.Title}"), Tag = chapter.Title };
                AutomationProperties.SetName(box, chapter.Title);
                box.Checked += (_, _) => Changed();
                box.Unchecked += (_, _) => Changed();
                chapters.Add(box);
                list.Children.Add(box);
            }

            all.Children.Add(new ScrollViewer { MaxHeight = 200, VerticalScrollBarVisibility = ScrollBarVisibility.Auto, Content = list });
        }

        return all;
    }

    private static Wpf.Ui.Controls.TextBox TimeBox(string name, string hint)
    {
        var box = new Wpf.Ui.Controls.TextBox { Width = 104, Height = Sizes.ControlHeight, PlaceholderText = hint, ClearButtonEnabled = false, MaxLength = 14 };
        AutomationProperties.SetName(box, name);
        OddSnap.Services.LocalizationService.SetIsLeftToRight(box, true);
        return box;
    }

    // ── A list ───────────────────────────────────────────────────

    private TextBlock? _count;
    private readonly List<(MediaEntry Entry, CheckBox Box)> _rows = [];

    private StackPanel MakeList(MediaInfo info)
    {
        var all = new StackPanel { Margin = new Thickness(0, 12, 0, 0) };
        var able = info.Entries.Where(e => e.Live is not (LiveState.LiveNow or LiveState.NotStarted)).ToList();
        foreach (var entry in able)
            if (Have(entry) is null)
                _chosen.Add(entry.Number);

        var line = new WrapPanel { Margin = new Thickness(0, 0, 0, 4) };
        line.Children.Add(Do("All", () => Choose(able.Select(e => e.Number))));
        var none = Do("None", () => Choose([]));
        none.Margin = new Thickness(8, 0, 16, 0);
        line.Children.Add(none);
        var numbers = new Wpf.Ui.Controls.TextBox { Width = 180, Height = Sizes.ControlHeight, PlaceholderText = T("Numbers, like 1-5, 8"), ClearButtonEnabled = false, MaxLength = 200 };
        AutomationProperties.SetName(numbers, T("Numbers of the videos"));
        numbers.TextChanged += (_, _) =>
        {
            try { if (numbers.Text.Trim().Length > 0) Choose(ItemNumbers.Read(numbers.Text).Where(n => able.Exists(e => e.Number == n))); }
            catch (FormatException) { /* Still being written. */ }
        };
        line.Children.Add(numbers);
        _count = Note("");
        _count.VerticalAlignment = VerticalAlignment.Center;
        _count.Margin = new Thickness(16, 0, 0, 0);
        line.Children.Add(_count);
        all.Children.Add(line);

        // They tell videos apart better than names. Those of a site that has none are left out.
        _withPictures = info.Entries.Any(e => e.Picture is not null);
        var list = new StackPanel();
        void ShowMore()
        {
            if (list.Children.Count > 0 && list.Children[^1] is Button)
                list.Children.RemoveAt(list.Children.Count - 1);
            foreach (var entry in info.Entries.Skip(_rows.Count).Take(RowsAtOnce))
                list.Children.Add(MakeRow(entry, able.Contains(entry)));
            if (info.Entries.Count - _rows.Count is > 0 and var left)
                list.Children.Add(Do(T("Show {0} more", Math.Min(left, RowsAtOnce)), ShowMore));
        }

        ShowMore();
        var view = new ScrollViewer { MaxHeight = _withPictures ? 7 * PictureRow : 264, VerticalScrollBarVisibility = ScrollBarVisibility.Auto, Content = list };
        view.ScrollChanged += (_, _) => LoadPictures(view.VerticalOffset + view.ViewportHeight);
        LoadPictures(7 * PictureRow);
        all.Children.Add(view);
        _follow = new CheckBox { Content = T("From now on, also get new videos of this list"), IsChecked = _host.Following.Has(info.Link), Margin = new Thickness(0, 8, 0, 0) };
        _follow.ToolTip = T("OddDownloader looks for them every few hours while it is open. Settings shows what you follow.");
        _follow.Checked += (_, _) => CountChosen();
        _follow.Unchecked += (_, _) => CountChosen();
        all.Children.Add(_follow);
        return all;
    }

    private const double PictureRow = 44;
    private readonly Queue<Func<Task>> _pictures = [];
    private bool _withPictures;
    private int _loaded;

    /// <summary>Only those that somebody gets to see: a list can have thousands.</summary>
    private void LoadPictures(double down)
    {
        while (_pictures.Count > 0 && _loaded < down / PictureRow + 2)
        {
            _loaded++;
            _ = _pictures.Dequeue()();
        }
    }

    private DockPanel MakeRow(MediaEntry entry, bool able)
    {
        var row = new DockPanel { MinHeight = _withPictures ? PictureRow : 32 };
        var side = entry.Live switch
        {
            LiveState.LiveNow => T("Live now"),
            LiveState.NotStarted => T("Not started yet"),
            _ => (Have(entry) is not null ? T("You have it") + " · " : "") + (entry.Seconds is { } seconds ? Times.Say(seconds) : ""),
        };
        var time = Note(side.TrimEnd(' ', '·'));
        time.Margin = new Thickness(12, 0, 12, 0);
        time.VerticalAlignment = VerticalAlignment.Center;
        DockPanel.SetDock(time, Dock.Right);
        row.Children.Add(time);
        var name = $"{entry.Number}. {(entry.Title.Length > 0 ? entry.Title : T("Video {0}", entry.Number))}";
        UIElement content = OneLine(name);
        if (_withPictures)
        {
            var coming = new TaskCompletionSource<System.Windows.Media.Imaging.BitmapSource?>();
            _pictures.Enqueue(async () => coming.TrySetResult(await _host.Pictures.GetAsync(entry.Picture, 128)));
            var picture = Picture(64, 36, "\uE714", coming.Task);
            picture.Margin = new Thickness(0, 0, 12, 0);
            ((TextBlock)content).VerticalAlignment = VerticalAlignment.Center;
            DockPanel.SetDock(picture, Dock.Left);
            content = new DockPanel { Children = { picture, content } };
        }
        var box = new CheckBox { Content = content, IsChecked = _chosen.Contains(entry.Number), IsEnabled = able, VerticalAlignment = VerticalAlignment.Center };
        AutomationProperties.SetName(box, name);
        // Not Click: a screen reader ticks a box without one.
        void Ticked(bool on)
        {
            if (on ? _chosen.Add(entry.Number) : _chosen.Remove(entry.Number)) CountChosen();
        }
        box.Checked += (_, _) => Ticked(true);
        box.Unchecked += (_, _) => Ticked(false);
        row.Children.Add(box);
        _rows.Add((entry, box));
        return row;
    }

    private string? Have(MediaEntry entry) => _host.Queue.AlreadyThere(Job.MakeKey(entry.Site.Length > 0 ? entry.Site : _info!.Site, entry.Id,
        entry.Link.Length > 0 ? entry.Link : _info!.Link, entry.Link.Length > 0 ? null : entry.ListItem, Final));

    private void Choose(IEnumerable<int> numbers)
    {
        var wanted = numbers.ToHashSet();
        _chosen.Clear();
        _chosen.UnionWith(wanted);
        foreach (var (entry, box) in _rows)
            box.IsChecked = _chosen.Contains(entry.Number);
        CountChosen();
    }

    private void CountChosen()
    {
        if (_info is not { IsList: true } || _download is null)
            return;
        if (_count is not null)
            _count.Text = T("{0} of {1} chosen", _chosen.Count, _info.Entries.Count);
        bool onlyFollow = _chosen.Count == 0 && _follow?.IsChecked == true;
        _download.Content = onlyFollow ? T("Follow the list")
            : Final.OnlySubtitles ? _chosen.Count == 1 ? T("Download subtitles of 1 video") : T("Download subtitles of {0} videos", _chosen.Count)
            : _chosen.Count == 1 ? T("Download 1 video") : T("Download {0} videos", _chosen.Count);
        _download.IsEnabled = _chosen.Count > 0 || onlyFollow;
    }

    // ── Into the queue ───────────────────────────────────────────

    public void Download()
    {
        if (_info is not null && _download is { IsEnabled: true }) Take();
    }

    private void Take()
    {
        var choice = Final;
        if (_info!.IsList)
        {
            var jobs = _host.Queue.MakeJobs(_info, [.. _info.Entries.Where(e => _chosen.Contains(e.Number))], choice);
            if (_follow?.IsChecked == true)
            {
                if (!_host.Following.Has(_info.Link)) Told?.Invoke(T("You follow this list now. New videos come while OddDownloader is open. Settings shows what you follow."));
                _host.Following.Add(_info, choice, _host.Queue.MakeJobs(_info, [.. _info.Entries.Take(1)], choice)[0].Folder);
            }
            else if (_host.Following.All.FirstOrDefault(f => f.Link == _info.Link) is { } before)
                _host.Following.Remove(before.Id);
            _host.Add(jobs);
        }
        else
        {
            var known = choice.OnlySubtitles ? null : choice.AudioOnly ? ChoiceMaker.AudioBytes(_info, choice) : ChoiceMaker.Expected(_videos, choice)?.Bytes;
            _host.Add([_host.Queue.MakeJob(_info, choice, known is { } size ? (long)(size * ChoiceMaker.PartShare(_info, _part)) : null)], _asked is null ? _host.StartAt : _askedFor);
        }

        Close();
    }

    internal static TextBlock OneLine(string text)
    {
        var line = Text(text);
        line.TextWrapping = TextWrapping.NoWrap;
        line.TextTrimming = TextTrimming.CharacterEllipsis;
        line.HorizontalAlignment = HorizontalAlignment.Left;
        OddSnap.Services.LocalizationService.SetSkipContentLocalization(line, true);
        return line;
    }
}
