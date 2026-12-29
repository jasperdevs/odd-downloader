using System.IO;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using OddDownloader.Engine.Files;
using OddDownloader.Engine.Media;
using OddDownloader.Engine.Queue;
using OddDownloader.Engine.Tools;
using OddDownloader.Engine.YtDlp;
using OddDownloader.Services;
using OddSnap.UI;
using Velopack;
using static OddDownloader.UI.Parts;
using Button = Wpf.Ui.Controls.Button;
using Image = System.Windows.Controls.Image;
using ProgressBar = System.Windows.Controls.ProgressBar;
using TextBlock = System.Windows.Controls.TextBlock;

namespace OddDownloader.UI;

public partial class MainWindow
{
    private Preferences Settings => _host.Settings;

    /// <summary>The groups of the page. One is seen at a time, so that nobody scrolls past the others.</summary>
    private static readonly string[] Groups = ["General", "Downloading", "Files", "Sites"];
    private StackPanel? _groupTabs;
    private int _group;

    private StackPanel BuildSettings()
    {
        StackPanel[] all = [BuildGeneral(), BuildDownloading(), BuildFiles(), BuildSites()];
        void Show()
        {
            for (var i = 0; i < all.Length; i++) all[i].Visibility = i == _group ? Visibility.Visible : Visibility.Collapsed;
        }
        _groupTabs = Tabs("Settings", _group, index =>
        {
            _group = index;
            Show();
            if (_pages.TryGetValue(SettingsTab, out var page)) page.ScrollToVerticalOffset(0);
        }, Groups);
        var tabs = WithIndicator(_groupTabs);
        tabs.Margin = new Thickness(tabs.Margin.Left, 0, 0, 16);
        Show();
        var whole = new StackPanel { Children = { tabs } };
        foreach (var group in all) whole.Children.Add(group);
        return whole;
    }

    private void ShowGroup(int index) => ((System.Windows.Controls.RadioButton)_groupTabs!.Children[index]).IsChecked = true;

    // ── General ──────────────────────────────────────────────────

    private StackPanel BuildGeneral()
    {
        var page = new StackPanel();
        page.Children.Add(Heading("Appearance", first: true));
        page.Children.Add(Setting("\uE740", "UI scale", "Make everything in OddDownloader bigger or smaller.",
            Choice(Settings.UiScale, scale => { Settings.Change(s => s.UiScale = scale); UiScale.Set(scale); },
                [.. new[] { 0.8, 0.9, 1.0, 1.1, 1.25, 1.4 }.Select(n => (n.ToString("P0"), n))])));
        page.Children.Add(Setting("\uE7AD", "Disable animations", "Turn off movement and fades.",
            Switch(Settings.NoAnimations, on => { Settings.Change(s => s.NoAnimations = on); Motion.Disabled = on; })));

        page.Children.Add(Heading("When you do something else"));
        page.Children.Add(Setting("\uE7E8", "Keep going when the window is closed", "Downloads that are running finish first. Then OddDownloader ends by itself.",
            Switch(Settings.KeepRunning, on => Settings.Change(s => s.KeepRunning = on))));
        page.Children.Add(Setting("\uEA8F", "Tell me when a download is done", "A small message in the corner, when you are doing something else.",
            Switch(Settings.TellWhenDone, on => Settings.Change(s => s.TellWhenDone = on))));

        if (TerminalCommand.IsPossible)
        {
            page.Children.Add(Heading("Command line"));
            page.Children.Add(MakeTerminal());
        }
        return page;
    }

    private Border MakeTerminal()
    {
        var state = Note("");
        state.Visibility = Visibility.Collapsed;
        Announce(state);
        bool changing = false;
        Wpf.Ui.Controls.ToggleSwitch? box = null;
        // A Mac only finds it after a line in a file of the person, which is written when this is turned on.
        box = Switch(TerminalCommand.IsOn && !TerminalCommand.NeedsProfile, on =>
        {
            if (changing) return;
            try
            {
                TerminalCommand.Set(on);
                Settings.Change(s => s.Terminal = on);
                bool more = on && TerminalCommand.NeedsProfile;
                if (more)
                    TerminalCommand.AddToProfile();
                state.Text = on ? T("Open a new terminal and type odddownloader help.") + (more ? " " + T("Your terminal finds it because of one new line in ~/.zprofile.") : "") : "";
            }
            catch (Exception e) when (e is IOException or UnauthorizedAccessException or System.Security.SecurityException)
            {
                Log.Write("WARN", "terminal", "The command could not be changed.", e);
                state.Text = T("Your system does not allow this change.");
                changing = true;
                box!.IsChecked = !on;
                changing = false;
            }
            state.Visibility = state.Text.Length > 0 ? Visibility.Visible : Visibility.Collapsed;
        });
        return Setting("\uE765", "Use in the terminal", "Type odddownloader and a link in any new terminal. It does all the window does, also in scripts.", box, below: state);
    }

    // ── Downloading ──────────────────────────────────────────────

    private StackPanel BuildDownloading()
    {
        var page = new StackPanel();
        page.Children.Add(Heading("Where files go", first: true));
        var where = Note(Settings.RealFolder);
        OddSnap.Services.LocalizationService.SetIsLeftToRight(where, true);
        page.Children.Add(Setting("\uE8B7", "Folder", "", Do("Change", () => { ChooseFolder(); where.Text = Settings.RealFolder; }), below: where));
        page.Children.Add(Setting("\uE8F4", "A folder for each playlist", "With the videos numbered in their order.", Switch(Settings.ListFolders, on => Settings.Change(s => s.ListFolders = on))));

        page.Children.Add(Heading("Speed"));
        page.Children.Add(Setting("\uE896", "Downloads at the same time", "More at once is not always faster, and some sites do not like it.",
            Choice(Settings.AtOnce, n => Settings.Change(s => s.AtOnce = n), [.. new[] { 1, 2, 3, 4, 5, 6, 8, 10 }.Union([Settings.AtOnce]).Order().Select(n => (n.ToString(), n))])));
        page.Children.Add(Setting("\uE945", "Speed limit", "For each download, so that the rest of your home can use the internet too.",
            Choice(Settings.SpeedLimit ?? 0, n => Settings.Change(s => s.SpeedLimit = n == 0 ? null : n),
                [(T("No limit"), 0L), .. new long[] { 500 << 10, 1 << 20, 2 << 20, 5 << 20, 10 << 20 }.Union(Settings.SpeedLimit is { } own ? [own] : []).Order().Select(n => (T("{0}/s", Words.Size(n)), n))])));

        page.Children.Add(Heading("Links"));
        page.Children.Add(Setting("\uE8A7", "Notice copied links", "Copy the address of a video in your browser, and it is in here already. Links without a video are left alone.",
            Switch(Settings.NoticeLinks, on => { Settings.Change(s => s.NoticeLinks = on); ListenToClipboard(); })));
        Button? forget = null;
        forget = DoTwice("Forget all", () => T("Forget everything?"), () =>
        {
            _host.ForgetDone();
            forget!.IsEnabled = false;
        });
        page.Children.Add(Setting("\uE81C", "Downloaded before", "OddDownloader remembers what you have, and leaves it out of playlists. If it forgets, your files stay.", forget));

        page.Children.Add(Heading("Playlists and channels"));
        _followed = new StackPanel();
        page.Children.Add(_followed);
        ShowFollowed();
        return page;
    }

    // ── Files ────────────────────────────────────────────────────

    private StackPanel BuildFiles()
    {
        var page = new StackPanel();
        page.Children.Add(Heading("Names", first: true));
        page.Children.Add(MakeNames());

        page.Children.Add(Heading("Inside the file"));
        page.Children.Add(Fold("\uE946", "Title, cover, and chapters", "What players and file managers show about it.",
            Setting("\uE946", "Details", "Title, author, date, and the link it came from.", Switch(Settings.Details, on => Settings.Change(s => s.Details = on))),
            Setting("\uE91B", "Cover", "The picture of the video, for your music player and file manager.", Switch(Settings.Cover, on => Settings.Change(s => s.Cover = on))),
            Setting("\uE8FD", "Chapters", "Jump to them in players that show chapters.", Switch(Settings.Chapters, on => Settings.Change(s => s.Chapters = on)))));
        page.Children.Add(Setting("\uE8C6", "Sponsor parts", "The parts that viewers have marked in SponsorBlock, for videos from YouTube.",
            Choice(Settings.Sponsors, parts => Settings.Change(s => s.Sponsors = parts), (T("Keep"), SponsorParts.Keep), (T("Mark as chapters"), SponsorParts.Mark), (T("Cut out"), SponsorParts.Remove), (T("Cut out, with intros and endings"), SponsorParts.More))));
        page.Children.Add(Setting("\uE767", "Language of the sound", "Some videos come in several. Where yours is missing, you get the original.",
            Choice(Settings.SoundLanguage, code => Settings.Change(s => s.SoundLanguage = code), [(T("Original"), ""), .. SoundLanguages().Select(l => (l.Name, l.Code))])));

        page.Children.Add(Heading("Subtitles"));
        var languages = new Wpf.Ui.Controls.TextBox { Text = Settings.SubtitleLanguages, Width = 160, Height = Sizes.ControlHeight, ClearButtonEnabled = false, MaxLength = 60 };
        var wrong = Note("");
        Announce(wrong);
        languages.TextChanged += (_, _) =>
        {
            var good = SettingNames.Codes(languages.Text) is not null;
            if (good) Settings.Change(s => s.SubtitleLanguages = languages.Text);
            var unknown = OddDownloader.Engine.Media.Languages.ReadAll(languages.Text).Unknown;
            Complain(wrong, good ? "" : (unknown.Count > 0 ? T("{0} is not a language known here.", string.Join(", ", unknown)) + " " : "") + T("Write codes such as en, or names such as English. Until then, {0} is used.", string.Join(", ", Preferences.Languages(Settings.SubtitleLanguages))));
            wrong.Visibility = good ? Visibility.Collapsed : Visibility.Visible;
        };
        wrong.Visibility = Visibility.Collapsed;
        var languageCard = Setting("\uE8C1", "Languages", "Codes or names with commas between them, such as en, German, pt-BR.", languages, below: wrong);
        var automatic = Setting("\uE945", "Also automatic ones", "What a computer has heard or translated. Used where nobody has written any.", Switch(Settings.AutoSubtitles, on => Settings.Change(s => s.AutoSubtitles = on)));
        void ShowMore() => automatic.Visibility = Settings.Subtitles || Settings.SubtitleFiles ? Visibility.Visible : Visibility.Collapsed;
        page.Children.Add(Setting("\uE7F0", "Subtitles", "Put them into the video when the site has them. You can turn them on in your player.", Switch(Settings.Subtitles, on => { Settings.Change(s => s.Subtitles = on); ShowMore(); })));
        page.Children.Add(Setting("\uE8A5", "Save them beside the video", "As files that end in .srt, for players and editors that want them apart.", Switch(Settings.SubtitleFiles, on => { Settings.Change(s => s.SubtitleFiles = on); ShowMore(); })));
        page.Children.Add(languageCard);
        page.Children.Add(automatic);
        ShowMore();

        return page;
    }

    /// <summary>A few ways to name a file, and one's own.</summary>
    private Border MakeNames()
    {
        var example = Note("");
        var own = new Wpf.Ui.Controls.TextBox { Text = Settings.FileNames, Height = Sizes.ControlHeight, ClearButtonEnabled = false, MaxLength = NamePattern.Longest, Margin = new Thickness(0, 8, 0, 4) };
        AutomationProperties.SetName(own, T("Your own pattern"));
        Announce(example);
        (string Text, string Pattern)[] usual = [(T("Title"), NamePattern.Usual), (T("Author and title"), "{author} - {title}"), (T("Date and title"), "{date} {title}"), (T("Title and quality"), "{title} ({quality})"), (T("A folder for each author"), "{author}/{title}")];
        void Say()
        {
            var problem = NamePattern.Check(own.Text);
            var (folders, name) = problem is null ? NamePattern.Make(own.Text, new NameParts { Title = "Elephants Dream", Author = "Blender Studio", Date = "20060324", Site = "YouTube", Id = "TLkA0RELQ1g", Quality = "1080p", Playlist = "Open films", Number = "03" }) : ([], "");
            Complain(example, problem is null ? "" : T(problem) + " " + T("Until then, the last pattern that worked is used."));
            if (problem is null) example.Text = T("Example: {0}", string.Join(System.IO.Path.DirectorySeparatorChar, [.. folders, name]) + ".mp4");
        }
        System.Windows.Controls.ComboBox? box = null;
        own.TextChanged += (_, _) =>
        {
            if (NamePattern.Check(own.Text) is null) Settings.Change(s => s.FileNames = own.Text);
            Say();
        };
        box = Choice(usual.Any(u => u.Pattern == Settings.FileNames) ? Settings.FileNames : "", pattern =>
        {
            own.Visibility = pattern.Length == 0 ? Visibility.Visible : Visibility.Collapsed;
            if (pattern.Length > 0) own.Text = pattern;
        }, [.. usual, (T("Your own"), "")]);
        own.Visibility = usual.Any(u => u.Pattern == Settings.FileNames) ? Visibility.Collapsed : Visibility.Visible;
        Say();
        return Setting("\uE8AC", "File names", "Your own can have {title}, {author}, {date}, {site}, {quality}, {id}, {number}, and {playlist} in it. The date is the day it was put online. A / makes a folder.", box, below: new StackPanel { Children = { own, example } });
    }

    /// <summary>Those that videos are dubbed in most, and the one that is set.</summary>
    private IEnumerable<(string Name, string Code)> SoundLanguages()
    {
        IEnumerable<string> codes = ["ar", "de", "en", "es", "fr", "hi", "id", "it", "ja", "ko", "nl", "pl", "pt", "ru", "tr", "uk", "zh"];
        if (Settings.SoundLanguage.Length > 0) codes = codes.Append(Settings.SoundLanguage).Distinct();
        return codes.Select(code =>
        {
            try { var name = System.Globalization.CultureInfo.GetCultureInfo(code).NativeName; return (char.ToUpper(name[0], System.Globalization.CultureInfo.CurrentCulture) + name[1..], code); }
            catch (System.Globalization.CultureNotFoundException) { return (code, code); }
        }).OrderBy(l => l.Item1, StringComparer.CurrentCulture);
    }

    private StackPanel? _followed;
    private bool _lookingForNew;

    /// <summary>From any thread, and also when the command line changed it.</summary>
    private void FollowedChanged() => Dispatcher.BeginInvoke(() => { if (!_isClosed && !_lookingForNew) ShowFollowed(); });

    /// <summary>The lists whose new videos come by themselves.</summary>
    private void ShowFollowed()
    {
        if (_followed is null) return;
        _followed.Children.Clear();
        var all = _host.Following.All;
        var state = Note("");
        Announce(state);
        Button? now = null;
        now = Do("Look now", async () =>
        {
            now!.IsEnabled = false;
            _lookingForNew = true;
            state.Text = T("Looking for new videos");
            var found = await Task.Run(() => _host.LookAtFollowedAsync(all: true));
            _lookingForNew = false;
            if (_isClosed) return;
            ShowFollowed();
            if (_followed.Children[0] is Border { Child: Grid row } && row.Children.OfType<StackPanel>().First().Children[^1] is TextBlock said)
                said.Text = found switch { < 0 => T("This did not work. Check your connection, then try again."), 0 => T("Nothing new."), 1 => T("1 new video. It is under Downloads."), _ => T("{0} new videos. They are under Downloads.", found) };
        });
        now.IsEnabled = all.Count > 0;
        _followed.Children.Add(Setting("\uE895", "Playlists and channels you follow", all.Count > 0 ? "New videos come by themselves while OddDownloader is open. It looks every few hours."
            : "New videos can come by themselves. Paste the link of a playlist or a channel, and tick the box below its videos.", now, below: state));
        foreach (var one in all)
        {
            var about = Note((one.Choice.OnlySubtitles ? T("Subtitles") : one.Choice.AudioOnly ? Words.Say(one.Choice.Audio) : Words.Say(one.Choice.Video)) + " · " + one.Folder
                + (one.Problem is { } why ? "\n" + T(FailureWords.Say(why).Title) : one.LookedAt is { } at ? " · " + T("looked at {0}", at.LocalDateTime.ToString("g", OddSnap.Services.LocalizationService.CurrentCulture)) : ""));
            var name = LinkCard.OneLine(one.Title);
            var words = new StackPanel { VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(44, 0, 16, 0), Children = { name, about } };
            var stop = Icon("\uE711", T("Stop following. The files stay."), () => { _host.Following.Remove(one.Id); ShowFollowed(); });
            var line = new DockPanel { MinHeight = 52 };
            DockPanel.SetDock(stop, Dock.Right);
            line.Children.Add(stop);
            line.Children.Add(words);
            _followed.Children.Add(Card(line));
        }
    }

    private Border MakeOptions()
    {
        var note = Note("");
        note.Visibility = Visibility.Collapsed;
        Announce(note);
        var box = new Wpf.Ui.Controls.TextBox { Text = Settings.YtDlpOptions, Height = Sizes.ControlHeight, ClearButtonEnabled = false, MaxLength = 500, PlaceholderText = T("For example: {0}", "-N 8 --retries 20"), Margin = new Thickness(0, 8, 0, 0) };
        AutomationProperties.SetName(box, T("Options for yt-dlp"));
        OddSnap.Services.LocalizationService.SetIsLeftToRight(box, true);
        box.TextChanged += (_, _) =>
        {
            var good = PassedOn.TryRead(box.Text, out _, out var problem);
            if (good) Settings.Change(s => s.YtDlpOptions = box.Text.Trim());
            Complain(note, good ? "" : problem);
            note.Visibility = good ? Visibility.Collapsed : Visibility.Visible;
        };
        return Setting("\uE943", "Options for yt-dlp", "They are added to every download, as in a terminal. Those that run programs, read other files, or hide who you are don't work here.", null, below: new StackPanel { Children = { box, note } });
    }

    // ── Sites ────────────────────────────────────────────────────

    private readonly Dictionary<Tool, (TextBlock About, Button Back)> _helperCards = [];
    private Button? _updateHelpers;

    private StackPanel BuildSites()
    {
        var page = new StackPanel();
        page.Children.Add(Heading("Sign-in", first: true));
        page.Children.Add(MakeSignIn());

        page.Children.Add(Heading("Helpers"));
        var inside = new List<UIElement>();
        foreach (var (tool, text) in ((Tool, string)[])[(Tool.YtDlp, "Knows the sites and downloads from them."), (Tool.Ffmpeg, "Joins picture and sound, and makes audio files."), (Tool.Deno, "Runs the small programs that YouTube needs, shut off from your files.")])
        {
            var state = Note("");
            Announce(state);
            var back = Do("Go back", () =>
            {
                if (_host.Queue.IsBusy)
                {
                    state.Text = T("Pause the downloads first.");
                    return;
                }

                _host.Tools.GoBack(tool);
                ShowHelpers();
            });
            back.ToolTip = T("Use the version from before the last update");
            inside.Add(Setting("\uE90F", Downloader.Name(tool), text, back, below: state));
            _helperCards[tool] = (state, back);
        }

        _updateHelpers = Do("Update now", () => _ = UpdateHelpersAsync());
        inside.Add(Setting("\uE895", "Look for newer ones", "This also happens by itself every few days, and when a site stops working.", _updateHelpers));
        inside.Add(Setting("\uE945", "Use the daily yt-dlp when needed", "When a site has changed, the fix is often there the same day. OddDownloader only takes it when the usual one fails.",
            Switch(Settings.DailyWhenNeeded, on => Settings.Change(s => s.DailyWhenNeeded = on))));
        page.Children.Add(Fold("\uE90F", "yt-dlp, FFmpeg, and Deno", "These do the work. They keep themselves up to date, and each file is checked before it is used.", [.. inside]));

        page.Children.Add(Heading("For people who know yt-dlp"));
        page.Children.Add(MakeOptions());
        return page;
    }

    /// <summary>Off until it is turned on here, after reading what it means.</summary>
    private Border MakeSignIn()
    {
        string Name(string browser) => char.ToUpperInvariant(browser[0]) + browser[1..];
        System.Windows.Controls.ComboBox? box = null;
        bool changing = false;
        var able = YtDlpSetup.Browsers.Where(b => b != "safari" || OperatingSystem.IsMacOS()).OrderByDescending(b => b == "firefox").ToList();
        box = Choice(Settings.SignInBrowser ?? "", browser =>
        {
            if (changing || browser == (Settings.SignInBrowser ?? ""))
                return;
            if (browser.Length > 0 && Settings.SignInBrowser is null && !ThemedConfirmDialog.Confirm(this, T("Use your sign-in?"),
                T("yt-dlp will read the sign-ins that {0} has saved, and show them to the site a link leads to. OddDownloader does not keep them.", Name(browser)) + "\n\n"
                + T("Some sites close accounts that download a lot. Use an account you could do without."), "Use it", "Cancel", danger: false))
            {
                changing = true;
                box!.SelectedIndex = 0;
                changing = false;
                return;
            }

            Settings.Change(s => s.SignInBrowser = browser.Length > 0 ? browser : null);
        }, [(T("Off"), ""), .. able.Select(b => (Name(b), b))]);
        return Setting("\uE8D7", "Use the sign-in of my browser", OperatingSystem.IsWindows()
            ? "For videos you can only see when you are signed in. On Windows this works with Firefox. Other browsers keep their sign-ins locked."
            : "For videos you can only see when you are signed in.", box);
    }

    private void ShowHelpers()
    {
        foreach (var (tool, (about, back)) in _helperCards)
        {
            var state = _host.Tools.State(tool);
            about.Text = _host.Tools.IsReady(tool)
                // Some builds have no number, only the mark of a change in their source.
                ? (state.Current?.Contains('.') == false && state.Current.Length > 6 ? T("The newest build") : T("Version {0}", state.Current)) + (state.InstalledAt is { } at ? " · " + T("since {0}", at.LocalDateTime.ToString("d", OddSnap.Services.LocalizationService.CurrentCulture)) : "")
                : T("Comes with the first download that needs it");
            back.Visibility = _host.Tools.CanGoBack(tool) ? Visibility.Visible : Visibility.Collapsed;
        }
    }

    private async Task UpdateHelpersAsync()
    {
        _updateHelpers!.IsEnabled = false;
        foreach (var (tool, (about, _)) in _helperCards.ToList())
        {
            // The others come when they are needed.
            if (!_host.Tools.IsReady(tool) && tool != Tool.YtDlp)
                continue;
            about.Text = T("Looking for a newer version");
            try
            {
                bool isNew = await _host.Tools.UpdateAsync(tool, daily: false, p => Dispatcher.BeginInvoke(() =>
                    about.Text = p.Unpacking ? T("Unpacking") : p.Total is { } total ? T("{0} of {1}", Words.Size(p.Bytes), Words.Size(total)) : Words.Size(p.Bytes)), CancellationToken.None);
                ShowHelpers();
                about.Text += " · " + T(isNew ? "Updated" : "This is the newest");
            }
            catch (Exception e) when (e is ToolException or System.Net.Http.HttpRequestException or IOException or UnauthorizedAccessException or OperationCanceledException)
            {
                Log.Write("WARN", "helpers", "Update failed.", e);
                ShowHelpers();
                about.Text += " · " + T("The update did not work. Check your connection, then try again.");
            }
        }

        _updateHelpers.IsEnabled = true;
    }

    // ── About ────────────────────────────────────────────────────

    private Image? _aboutLogo;
    private TextBlock? _updateText;
    private ProgressBar? _updateBar;
    private Button? _updateButton;
    private UpdateInfo? _update;

    private StackPanel BuildAbout()
    {
        var page = new StackPanel();
        _aboutLogo = Logo(56);
        var words = new StackPanel { Margin = new Thickness(16, 0, 0, 0), VerticalAlignment = VerticalAlignment.Center };
        var name = Text("OddDownloader");
        name.FontWeight = FontWeights.SemiBold;
        words.Children.Add(name);
        words.Children.Add(Note(T("Version {0}", Updates.Version)));
        page.Children.Add(new StackPanel { Orientation = System.Windows.Controls.Orientation.Horizontal, Margin = new Thickness(0, 4, 0, 20), Children = { _aboutLogo, words } });

        page.Children.Add(Heading("Updates", first: true));
        _updateText = Note("");
        Announce(_updateText);
        _updateBar = new ProgressBar { Margin = new Thickness(0, 8, 0, 0), Visibility = Visibility.Collapsed };
        _updateButton = Do("Check now", () => _ = UpdateAsync());
        page.Children.Add(Setting("\uE895", "OddDownloader", "", _updateButton, below: new StackPanel { Children = { _updateText, _updateBar } }));
        page.Children.Add(Setting("\uE81C", "Look for updates when it starts", "It asks GitHub for the newest version, and sends nothing about you.",
            Switch(Settings.CheckForUpdates, on => Settings.Change(s => s.CheckForUpdates = on))));
        page.Children.Add(Setting("\uE789", "Show what's new after an update", "", Switch(Settings.ShowNews, on => Settings.Change(s => s.ShowNews = on))));
        ShowUpdate();

        page.Children.Add(Heading("Help"));
        page.Children.Add(Setting("\uE8A7", "Website", "", Do("Open", () => AppSystem.Open(Updates.Website))));
        page.Children.Add(Setting("\uEBE8", "Report a problem", "Ideas are welcome too.", Do("Open GitHub", () => AppSystem.Open(Updates.Repository + "/issues/new/choose"))));
        page.Children.Add(Setting("\uE923", "More Odd apps", "OddDownloader is part of OddSuite.", Do("Open", () => AppSystem.Open(Updates.Suite))));
        page.Children.Add(Setting("\uE734", "Support the work", "OddDownloader is free. A small donation helps to keep it that way.", Do("Donate", () => AppSystem.Open(Updates.Website + "donate"))));
        page.Children.Add(Setting("\uE8A5", "Log", "What went wrong lately, for a report. There are no links and no titles in it.", Do("Show", () =>
        {
            if (!File.Exists(Log.File))
                Log.Write("INFO", "log", "Nothing went wrong yet.", null);
            AppSystem.ShowInFolder(Log.File);
        })));

        var small = Text(T("Only download what you have the right to. OddDownloader is not connected with any of the sites it works with."), "SectionDescription");
        small.Margin = new Thickness(0, 16, 0, 0);
        page.Children.Add(small);
        page.Children.Add(Text(T("Free and open source under the GPL-3.0. It uses yt-dlp, FFmpeg, and Deno, which are the work of others."), "SectionDescription"));
        return page;
    }

    private void ShowUpdate()
    {
        if (_updateText is null || _updateButton is null)
            return;
        if (!Updates.CanUpdate)
        {
            _updateText.Text = T("This copy was not installed, so it can't update itself.");
            _updateButton.Content = T("Open downloads");
            return;
        }

        _updateText.Text = _update is { } update ? T("Version {0} is ready to install.", update.TargetFullRelease.Version) : T("Version {0}", Updates.Version);
        _updateButton.Content = T(_update is null ? "Check now" : "Update and restart");
    }

    /// <summary>At the start, and quiet when it does not work.</summary>
    public async Task LookForUpdateAsync()
    {
        if (!Updates.CanUpdate)
            return;
        try
        {
            _update = await Updates.CheckAsync();
            if (_update is null || _isClosed)
                return;
            AboutTab.Content = T("About (update ready)");
            ShowUpdate();
            MenuChanged();
        }
        catch (Exception e) { Log.Write("INFO", "update", "Could not look for updates.", e); }
    }

    private async Task UpdateAsync()
    {
        if (!Updates.CanUpdate)
        {
            AppSystem.Open(Updates.Website + "downloads");
            return;
        }

        _updateButton!.IsEnabled = false;
        try
        {
            if (_update is null)
            {
                _updateText!.Text = T("Looking for a newer version");
                _update = await Updates.CheckAsync();
                ShowUpdate();
                if (_update is null)
                    _updateText.Text = T("You have the newest version, {0}.", Updates.Version);
                return;
            }

            _updateBar!.Visibility = Visibility.Visible;
            await Updates.DownloadAsync(_update, percent => Dispatcher.BeginInvoke(() =>
            {
                _updateBar.Value = percent;
                _updateText!.Text = T("Getting the update, {0} %", percent);
            }), CancellationToken.None);
            // What was running goes on after the restart.
            await _host.Queue.CloseAsync();
            Updates.Restart(_update);
        }
        catch (Exception e)
        {
            Log.Write("WARN", "update", "The update did not work.", e);
            _updateText!.Text = T("The update did not work. Check your connection, then try again.");
        }
        finally
        {
            _updateButton.IsEnabled = true;
            _updateBar!.Visibility = Visibility.Collapsed;
        }
    }
}
