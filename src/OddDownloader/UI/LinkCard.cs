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
    private bool _wholeList;

    // What is chosen now
    private MediaInfo? _info;
    private DownloadChoice _choice;
    private PartChoice? _part;
    private readonly HashSet<int> _chosen = [];
    private IReadOnlyList<Offer> _videos = [], _sounds = [];
    private System.Windows.Controls.ComboBox? _quality;
    private TextBlock? _hint;
    private Button? _download;

    public LinkCard(Downloader host, string link, bool wholeList = false)
    {
        _host = host;
        Link = link;
        _wholeList = wholeList;
        _choice = new DownloadChoice { AudioOnly = host.Settings.AudioOnly, MaxHeight = host.Settings.MaxHeight, AnyCodec = host.Settings.AnyCodec, Audio = host.Settings.Audio };
        this.Styled("SettingCard");
        Child = _content;
        _ = LookUpAsync();
    }

    public string Link { get; }

    /// <summary>The card is done with: its video is in the list, or was not wanted.</summary>
    public event Action<LinkCard>? Closed;

    /// <summary>The person wants to see the settings about sites.</summary>
    public event Action? SitesWanted;

    public bool CanDownload => _download is { IsEnabled: true };

    public void Close()
    {
        _stop.Cancel();
        Closed?.Invoke(this);
    }

    private async Task LookUpAsync()
    {
        ShowLooking();
        try
        {
            var info = await _host.Fetcher.LookUpAsync(Link, _wholeList, _host.Queue.Options, _stop.Token);
            if (_stop.IsCancellationRequested)
                return;
            if (info.Live == LiveState.LiveNow)
                throw new FetchException(new Failure(FailureKind.LiveNow, Remedy.WaitUntilOver, ""));
            Show(info);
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
        var status = Note(T("Looking at the link"));
        Announce(status);
        words.Children.Add(status);
        words.Children.Add(new ProgressBar { IsIndeterminate = true, Margin = new Thickness(0, 8, 0, 0) });
        line.Children.Add(words);
        _content.Children.Add(line);
    }

    private void ShowFailure(Failure failure)
    {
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
        _info = info;
        _content.Children.Clear();
        _videos = ChoiceMaker.VideoOffers(info);
        _sounds = ChoiceMaker.AudioOffers(info);
        if (!info.IsList && _videos.Count == 0)
            _choice.AudioOnly = true;
        else if (_sounds.Count == 0)
            _choice.AudioOnly = false;

        // Above: the picture, the title and where it is from.
        var top = new DockPanel();
        var close = Icon("\uE711", T("Remove"), Close);
        close.VerticalAlignment = VerticalAlignment.Top;
        DockPanel.SetDock(close, Dock.Right);
        top.Children.Add(close);
        var picture = Picture(144, 81, info.IsList ? "\uE8FD" : _choice.AudioOnly && _videos.Count == 0 ? "\uE767" : "\uE714",
            _host.Pictures.GetAsync(info.Picture ?? info.Entries.FirstOrDefault(e => e.Picture is not null)?.Picture, 288));
        picture.Margin = new Thickness(0, 4, 16, 0);
        DockPanel.SetDock(picture, Dock.Left);
        top.Children.Add(picture);
        var words = new StackPanel { Margin = new Thickness(0, 4, 8, 0) };
        var title = Text(info.IsList && info.ListTitle.Length > 0 ? info.ListTitle : info.Title.Length > 0 ? info.Title : Link);
        title.FontWeight = FontWeights.SemiBold;
        title.MaxHeight = 40;
        title.TextTrimming = TextTrimming.CharacterEllipsis;
        title.ToolTip = title.Text;
        words.Children.Add(title);
        var about = new List<string>();
        if (info.Uploader.Length > 0) about.Add(info.Uploader);
        if (info.IsList) about.Add(info.Entries.Count == 1 ? T("1 video") : T("{0} videos", info.Entries.Count));
        else if (info.Seconds is { } seconds) about.Add(Times.Say(seconds));
        if (info.Site.Length > 0) about.Add(info.Site);
        words.Children.Add(Note(string.Join(" · ", about)));

        // The choices: video or audio, and how good.
        var line = new WrapPanel { Margin = new Thickness(0, 8, 0, 0) };
        if ((info.IsList || _videos.Count > 0) && _sounds.Count > 0)
        {
            var tabs = WithIndicator(Tabs("Video or audio", _choice.AudioOnly ? 1 : 0, index =>
            {
                _choice.AudioOnly = index == 1;
                _host.Settings.Change(s => s.AudioOnly = _choice.AudioOnly);
                FillQuality();
            }, "Video", "Audio"));
            tabs.Margin = new Thickness(tabs.Margin.Left, 0, 12, 0);
            line.Children.Add(tabs);
        }

        _quality = new System.Windows.Controls.ComboBox { MinWidth = 220, VerticalAlignment = VerticalAlignment.Center };
        AutomationProperties.SetName(_quality, T("Quality"));
        _quality.SelectionChanged += (_, _) => QualityChanged();
        line.Children.Add(_quality);
        words.Children.Add(line);
        _hint = Note("");
        _hint.Margin = new Thickness(0, 8, 0, 0);
        words.Children.Add(_hint);
        top.Children.Add(words);
        _content.Children.Add(top);

        if (info.IsList)
            _content.Children.Add(MakeList(info));
        var part = info is { IsList: false, Seconds: > 1 } ? MakePart(info) : null;
        if (part is not null)
            _content.Children.Add(part);

        // Below: the answers.
        var answers = new DockPanel { Margin = new Thickness(0, 12, 0, 4) };
        _download = Do("Download", Download, main: true);
        DockPanel.SetDock(_download, Dock.Right);
        answers.Children.Add(_download);
        var more = new WrapPanel();
        if (part is not null)
            more.Children.Add(Toggle("Only a part", part));
        if (!info.IsList && !_wholeList && LinkReader.IsVideoInList(Link))
        {
            var list = Do("Show the whole list", () => { _wholeList = true; _ = LookUpAsync(); });
            list.Margin = new Thickness(more.Children.Count > 0 ? 8 : 0, 0, 0, 0);
            more.Children.Add(list);
        }

        answers.Children.Add(more);
        _content.Children.Add(answers);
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

    // ── Quality ──────────────────────────────────────────────────

    private void FillQuality()
    {
        if (_quality is null || _info is null)
            return;
        double share = ChoiceMaker.PartShare(_info, _part);
        if (_choice.AudioOnly)
            Fill(_quality, _choice.Audio, [.. _sounds.Select(o => (Words.SayAudio(o, share), o.Choice.Audio))]);
        else if (_info.IsList)
            Fill(_quality, _choice with { Audio = default, Part = null }, Words.ListQualities());
        else
            Fill(_quality, ChoiceMaker.Suggested(_videos, _choice.MaxHeight, _choice.AnyCodec)?.Height ?? 0, [.. _videos.Select(o => (Words.Say(o, share), o.Height ?? 0))]);
        ShowHint();
    }

    private bool _userChose;

    private void QualityChanged()
    {
        if (_quality is not { SelectedIndex: >= 0 } || _info is null)
            return;
        int index = _quality.SelectedIndex;
        if (_choice.AudioOnly)
            _choice.Audio = _sounds[index].Choice.Audio;
        else if (_info.IsList)
            (_choice.MaxHeight, _choice.AnyCodec) = Words.ListQualities()[index].Value is var chosen ? (chosen.MaxHeight, chosen.AnyCodec) : default;
        // The size of this video, which says nothing about the next one unless the person picked it.
        else if (_quality.IsDropDownOpen || _quality.IsKeyboardFocusWithin)
            _userChose = true;
        ShowHint();
    }

    private Offer? ChosenOffer => _quality is not { SelectedIndex: >= 0 and var i } || _info is null or { IsList: true } ? null
        : _choice.AudioOnly ? _sounds.ElementAtOrDefault(i) : _videos.ElementAtOrDefault(i);

    private void ShowHint()
    {
        if (_hint is null)
            return;
        var offer = ChosenOffer;
        var plain = _videos.FirstOrDefault(o => o.PlaysEverywhere);
        string text = "";
        if (!_choice.AudioOnly && offer is { PlaysEverywhere: false })
            text = T("Some TVs, older phones, and video editors can't play {0}.", offer.Codec.Length > 0 ? offer.Codec : T("this format"))
                + (plain?.Height is { } height ? " " + T("{0}p plays everywhere.", height) : "");
        else if (!_choice.AudioOnly && offer is not null && _videos.Any(o => !o.PlaysEverywhere && o.Height > offer.Height))
            text = T("Plays everywhere. The larger sizes need a newer player.");
        else if (_choice is { AudioOnly: true, Audio: AudioKind.Original } && offer?.Codec == "Opus")
            text = T("The best sound there is. Some car radios and older players can't play Opus.");
        if (offer is not null && _info is not null && _host.Queue.AlreadyThere(KeyOf(_info, offer)) is not null)
            text = T("You already have this one. Downloading it again makes a second file.");
        _hint.Text = text;
        _hint.Visibility = text.Length > 0 ? Visibility.Visible : Visibility.Collapsed;
    }

    private DownloadChoice FinalChoice(Offer? offer) => new()
    {
        AudioOnly = _choice.AudioOnly,
        Audio = _choice.Audio,
        MaxHeight = _choice.AudioOnly ? null : offer is null ? _choice.MaxHeight : offer.Height,
        AnyCodec = !_choice.AudioOnly && offer is null && _choice.AnyCodec,
        Part = _part,
    };

    private string KeyOf(MediaInfo info, Offer offer) => Job.MakeKey(info.Site, info.Id, info.Link, null, FinalChoice(offer));

    // ── A part of it ─────────────────────────────────────────────

    private void SetPart(PartChoice? part)
    {
        _part = part is { IsEmpty: false } ? part : null;
        FillQualityKeepingChoice();
    }

    private void FillQualityKeepingChoice()
    {
        if (_quality is null)
            return;
        int index = _quality.SelectedIndex;
        FillQuality();
        if (index >= 0 && index < _quality.Items.Count)
            _quality.SelectedIndex = index;
    }

    private StackPanel MakePart(MediaInfo info)
    {
        var all = new StackPanel { Margin = new Thickness(0, 12, 0, 0), Visibility = Visibility.Collapsed };
        var from = TimeBox(T("From"), "0:00");
        var to = TimeBox(T("To"), Times.Say(info.Seconds!.Value));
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
            else if ((start ?? 0) >= (end ?? info.Seconds!.Value) || start > info.Seconds)
                Say(T("The part has to end after it starts, and be inside the video."), false);
            else
            {
                Say("", true);
                SetPart(new PartChoice { Start = start is > 0 ? start : null, End = end < info.Seconds ? end : null });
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
                box.Click += (_, _) => Changed();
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
        all.Children.Add(new ScrollViewer { MaxHeight = 264, VerticalScrollBarVisibility = ScrollBarVisibility.Auto, Content = list });
        return all;
    }

    private DockPanel MakeRow(MediaEntry entry, bool able)
    {
        var row = new DockPanel { MinHeight = 32 };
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
        var box = new CheckBox { Content = OneLine(name), IsChecked = _chosen.Contains(entry.Number), IsEnabled = able, VerticalAlignment = VerticalAlignment.Center };
        AutomationProperties.SetName(box, name);
        box.Click += (_, _) =>
        {
            if (box.IsChecked == true) _chosen.Add(entry.Number);
            else _chosen.Remove(entry.Number);
            CountChosen();
        };
        row.Children.Add(box);
        _rows.Add((entry, box));
        return row;
    }

    private string? Have(MediaEntry entry) => _host.Queue.AlreadyThere(Job.MakeKey(entry.Site.Length > 0 ? entry.Site : _info!.Site, entry.Id,
        entry.Link.Length > 0 ? entry.Link : _info!.Link, entry.Link.Length > 0 ? null : entry.ListItem, FinalChoice(null)));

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
        _download.Content = _chosen.Count == 1 ? T("Download 1 video") : T("Download {0} videos", _chosen.Count);
        _download.IsEnabled = _chosen.Count > 0;
    }

    // ── Into the queue ───────────────────────────────────────────

    public void Download()
    {
        if (_info is null || _download is not { IsEnabled: true })
            return;
        var offer = ChosenOffer;
        if (_info.IsList)
        {
            _host.Settings.Change(s => (s.MaxHeight, s.AnyCodec, s.Audio) = _choice.AudioOnly ? (s.MaxHeight, s.AnyCodec, _choice.Audio) : (_choice.MaxHeight, _choice.AnyCodec, _choice.Audio));
            _host.Queue.Add(_host.Queue.MakeJobs(_info, [.. _info.Entries.Where(e => _chosen.Contains(e.Number))], FinalChoice(null)));
        }
        else
        {
            // The tallest one means "the best", also for the next video.
            _host.Settings.Change(s =>
            {
                s.Audio = _choice.Audio;
                if (_userChose && !_choice.AudioOnly)
                    (s.MaxHeight, s.AnyCodec) = _quality!.SelectedIndex == 0 ? (null, offer is { PlaysEverywhere: false }) : (offer?.Height, false);
            });
            long? bytes = offer?.Bytes is { } size ? (long)(size * ChoiceMaker.PartShare(_info, _part)) : null;
            _host.Queue.Add([_host.Queue.MakeJob(_info, FinalChoice(offer), bytes)]);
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
