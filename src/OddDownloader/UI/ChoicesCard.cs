using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using OddDownloader.Engine.Media;
using OddDownloader.Services;
using static OddDownloader.UI.Parts;
using Button = Wpf.Ui.Controls.Button;
using ComboBox = System.Windows.Controls.ComboBox;
using Orientation = System.Windows.Controls.Orientation;
using TextBlock = System.Windows.Controls.TextBlock;

namespace OddDownloader.UI;

/// <summary>Video or audio, how good, and in what kind of file. For the next link, and remembered.</summary>
internal sealed class ChoicesCard : Border
{
    private readonly Downloader _host;
    private readonly Preferences _settings;
    private readonly WrapPanel _line = new();
    private readonly StackPanel _more = new() { Visibility = Visibility.Collapsed };
    private readonly ComboBox _quality = new() { MinWidth = 160 }, _format = new() { MinWidth = 96 }, _preset = new() { MinWidth = 140 };
    private readonly TextBlock _qualityName, _startNote = Note(""), _presetNote = Note("");
    private readonly TextBlock _autoNote = Note(T("Auto downloads a link at once. Turn it off to see the video first, or to get only a part of it."));
    private readonly StackPanel _qualityPart;
    private readonly Button _moreButton;
    private FrameworkElement? _tabs;
    private ComboBox? _start;
    private Wpf.Ui.Controls.TextBox? _time;
    private Button? _removePreset;
    private StackPanel? _naming;
    private bool _filling;

    /// <summary>What the controls show now, so that a change of something else does not build them again.</summary>
    private object? _shown;

    public ChoicesCard(Downloader host)
    {
        (_host, _settings) = (host, host.Settings);
        this.Styled("SettingCard");
        Padding = new Thickness(16, 4, 12, 4);

        var quality = _qualityPart = Named("Quality", _quality);
        _qualityName = (TextBlock)quality.Children[0];
        _line.Children.Add(quality);
        var format = Named("Format", _format);
        _line.Children.Add(format);
        // "1080p" and "MP4" say what they are. Without the words before them all of it stays on one line in a narrow window.
        SizeChanged += (_, _) =>
        {
            _qualityName!.Visibility = format.Children[0].Visibility = ActualWidth < 620 ? Visibility.Collapsed : Visibility.Visible;
            _quality.MinWidth = ActualWidth < 480 ? 112 : 160;
        };
        _quality.SelectionChanged += (_, _) => QualityChosen();
        _format.SelectionChanged += (_, _) => FormatChosen();

        _moreButton = Icon("\uE712", T("Presets, and when to start"), () => ShowMore(_more.Visibility != Visibility.Visible));
        _moreButton.VerticalAlignment = VerticalAlignment.Top;
        _moreButton.Margin = new Thickness(0, 6, 0, 0);
        // A grid, so that the button comes last with the Tab key too.
        var top = new Grid { ColumnDefinitions = { new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) }, new ColumnDefinition { Width = GridLength.Auto } } };
        Grid.SetColumn(_moreButton, 1);
        top.Children.Add(_line);
        top.Children.Add(_moreButton);
        BuildMore();
        // The time stays in sight when the rest is closed: a download that waits has to have a reason.
        Child = new StackPanel { Children = { top, _more, _startNote } };
        Refresh();
    }

    /// <summary>From the settings, which can also be changed on the command line.</summary>
    public void Refresh()
    {
        var now = (_settings.AudioOnly, _settings.MaxHeight, _settings.AnyCodec, _settings.Video, _settings.Audio, _settings.AudioRate, _settings.Sponsors, _settings.YtDlpOptions, _settings.Folder, _settings.Presets, _settings.OnlySubtitles, _settings.Auto);
        if (now.Equals(_shown)) return;
        _shown = now;
        TakeBackQuestion();
        _filling = true;
        var audio = _settings.AudioOnly;
        if (_tabs is null || (bool)_tabs.Tag != audio)
        {
            var hadFocus = _tabs is { IsKeyboardFocusWithin: true };
            if (_tabs is not null) _line.Children.Remove(_tabs);
            _tabs = WithIndicator(Tabs("Video or audio", audio ? 1 : 0, index => Change(s => s.AudioOnly = index == 1), "Video", "Audio"));
            _tabs.Tag = audio;
            _tabs.Margin = new Thickness(_tabs.Margin.Left, 4, 16, 4);
            _line.Children.Insert(0, _tabs);
            if (hadFocus) ((StackPanel)((Grid)_tabs).Children[0]).Children[audio ? 1 : 0].Focus();
        }

        if (audio)
        {
            var rated = ChoiceMaker.HasRate(_settings.Audio);
            if (rated) Fill(_quality, _settings.AudioRate, Words.Rates(_settings.AudioRate));
            else Fill(_quality, 0, [(T("As it is"), 0)]);
            _quality.IsEnabled = rated;
            _quality.ToolTip = rated ? null : T("This keeps all the sound that the site has. It can't add what isn't there.");
            Fill(_format, _settings.Audio, [.. new[] { AudioKind.Mp3, AudioKind.M4a, AudioKind.Opus, AudioKind.Flac, AudioKind.Wav, AudioKind.Original }.Select(k => (Words.Say(k), k))]);
        }
        else
        {
            var choice = _settings.ToChoice();
            if (!choice.OnlySubtitles) Fill(_quality, (choice.MaxHeight, choice.AnyCodec), Words.Qualities(choice.Video, choice.MaxHeight));
            (_quality.IsEnabled, _quality.ToolTip) = (true, null);
            _format.ToolTip = choice.OnlySubtitles ? T("Files with the words and their times. Settings has the languages.") : null;
            Fill<VideoKind?>(_format, choice.OnlySubtitles ? null : _settings.Video, [.. Enum.GetValues<VideoKind>().Select(k => (Words.Say(k), (VideoKind?)k)), (T("Only subtitles"), null)]);
        }

        // Words have no quality.
        _qualityPart.Visibility = !audio && _settings.OnlySubtitles ? Visibility.Collapsed : Visibility.Visible;
        ShowAutoNote();

        var current = _settings.Presets.FirstOrDefault(p => Preset.Of(_settings, p.Name) == p)?.Name ?? "";
        Fill(_preset, current, [(T(_settings.Presets.Count == 0 ? "None yet" : "None"), ""), .. _settings.Presets.OrderBy(p => p.Name, StringComparer.CurrentCultureIgnoreCase).Select(p => (p.Name, p.Name))]);
        _removePreset!.Visibility = current.Length > 0 ? Visibility.Visible : Visibility.Collapsed;
        _filling = false;
    }

    private void Change(Action<Preferences> change)
    {
        if (_filling) return;
        _settings.Change(change);
        Refresh();
    }

    private void QualityChosen()
    {
        if (_filling || _quality.SelectedIndex < 0) return;
        var index = _quality.SelectedIndex;
        if (_settings.AudioOnly) Change(s => s.AudioRate = Words.Rates(s.AudioRate)[index].Value);
        else Change(s => (s.MaxHeight, s.AnyCodec) = Words.Qualities(s.Video, s.MaxHeight)[index].Value);
    }

    private void FormatChosen()
    {
        if (_filling || _format.SelectedIndex < 0) return;
        var name = (_format.SelectedItem as ComboBoxItem)?.Content as string;
        if (_settings.AudioOnly) Change(s => s.Audio = Enum.GetValues<AudioKind>().First(k => Words.Say(k) == name));
        else Change(s =>
        {
            s.OnlySubtitles = !Enum.GetValues<VideoKind>().Any(k => Words.Say(k) == name);
            if (!s.OnlySubtitles) s.Video = Enum.GetValues<VideoKind>().First(k => Words.Say(k) == name);
        });
    }

    // ── Presets, and when to start ───────────────────────────────

    internal void ShowMore(bool open)
    {
        _more.Visibility = open ? Visibility.Visible : Visibility.Collapsed;
        AutomationProperties.SetHelpText(_moreButton, T(open ? "Open" : "Closed"));
    }

    private void BuildMore()
    {
        var line = new WrapPanel { Margin = new Thickness(0, 4, 0, 0) };
        var preset = Named("Preset", _preset);
        _preset.SelectionChanged += (_, _) =>
        {
            if (_filling || (_preset.SelectedItem as ComboBoxItem)?.Content is not string name || _preset.SelectedIndex == 0) return;
            if (_settings.FindPreset(name) is { } one) Change(one.PutInto);
        };
        preset.Children.Add(Icon("\uE74E", T("Save the choices and the folder as a preset"), () => { _naming!.Visibility = Visibility.Visible; _naming.Children.OfType<Wpf.Ui.Controls.TextBox>().First().Focus(); }));
        _removePreset = Icon("\uE74D", T("Delete this preset"), () =>
        {
            if ((_preset.SelectedItem as ComboBoxItem)?.Content is not string name) return;
            if (!Sure("- " + name, T("Click once more to delete {0}.", name))) return;
            Change(s => s.Presets = [.. s.Presets.Where(p => p.Name != name)]);
        });
        preset.Children.Add(_removePreset);
        line.Children.Add(preset);

        _start = new ComboBox { MinWidth = 120 };
        Fill(_start, false, [(T("At once"), false), (T("At a time"), true)]);
        _time = new Wpf.Ui.Controls.TextBox { Width = 88, Height = Sizes.ControlHeight, Text = Clock.Late, PlaceholderText = Clock.Late, ClearButtonEnabled = false, MaxLength = 8, Margin = new Thickness(8, 0, 0, 0), Visibility = Visibility.Collapsed };
        AutomationProperties.SetName(_time, T("Time"));
        _start.SelectionChanged += (_, _) =>
        {
            var later = _start.SelectedIndex == 1;
            _time.Visibility = later ? Visibility.Visible : Visibility.Collapsed;
            TimeChanged();
            if (!later) return;
            _time.Focus();
            _time.SelectAll();
        };
        _time.TextChanged += (_, _) => TimeChanged();
        // What is no time does not stay, so that nobody thinks it counts.
        _time.LostFocus += (_, _) =>
        {
            if (Clock.Next(_time.Text) is not null) return;
            var typed = _time.Text.Trim();
            _time.Text = _lastTime;
            if (typed.Length > 0) _startNote.Text = T("{0} is not a time, so it stays {1}.", typed, _lastTime) + " " + _startNote.Text;
        };
        var start = Named("Start", _start);
        start.Children.Add(_time);
        line.Children.Add(start);
        _more.Children.Add(line);

        // The name of a new preset
        var name = new Wpf.Ui.Controls.TextBox { Width = 200, Height = Sizes.ControlHeight, PlaceholderText = T("Name of the preset"), ClearButtonEnabled = false, MaxLength = Preset.LongestName };
        AutomationProperties.SetName(name, T("Name of the preset"));
        void Save()
        {
            if (name.Text.Trim() is not { Length: > 0 } typed) return;
            if (_settings.FindPreset(typed) is { } there && !Sure("+ " + typed, T("You have a preset {0} already. Save once more to replace it.", there.Name))) return;
            _settings.SavePreset(typed);
            name.Text = "";
            _naming!.Visibility = Visibility.Collapsed;
            Refresh();
        }
        name.PreviewKeyDown += (_, e) =>
        {
            if (e.Key == System.Windows.Input.Key.Enter) { e.Handled = true; Save(); }
            else if (e.Key == System.Windows.Input.Key.Escape) { e.Handled = true; _naming!.Visibility = Visibility.Collapsed; }
        };
        var save = Do("Save", Save);
        save.Margin = new Thickness(8, 0, 0, 0);
        _naming = new StackPanel { Orientation = Orientation.Horizontal, Margin = new Thickness(0, 4, 0, 4), Visibility = Visibility.Collapsed, Children = { name, save } };
        _more.Children.Add(_naming);
        _more.Children.Add(_presetNote);
        _more.Children.Add(_autoNote);
        _startNote.Margin = _presetNote.Margin = _autoNote.Margin = new Thickness(0, 0, 0, 8);
        _startNote.Visibility = _presetNote.Visibility = Visibility.Collapsed;
        Announce(_startNote);
        Announce(_presetNote);
        _question.Tick += (_, _) => TakeBackQuestion();
        if (_host.StartAt is { } before)
        {
            (_lastTime, _time.Text) = (Clock.Say(before), Clock.Say(before));
            _start.SelectedIndex = 1;
        }
    }

    private (string What, long At) _sure;

    /// <summary>True the second time in a row. The first time it says what would happen.</summary>
    private bool Sure(string what, string question)
    {
        var now = Environment.TickCount64;
        var yes = _sure.What == what && now - _sure.At is > DoubleClick and < 8000;
        if (!yes && _sure.What == what && now - _sure.At <= DoubleClick) return false;
        _sure = yes ? default : (what, now);
        _presetNote.Text = yes ? "" : question;
        _presetNote.Visibility = yes ? Visibility.Collapsed : Visibility.Visible;
        _question.Stop();
        if (!yes) _question.Start();
        return yes;
    }

    private string _lastTime = Clock.Late;

    private void TimeChanged()
    {
        var later = _start!.SelectedIndex == 1;
        var good = Clock.Next(_time!.Text) is not null;
        if (good) _lastTime = _time.Text;
        // While something else is written, the last good time goes on counting.
        _host.StartAt = later ? Clock.Next(_lastTime) : null;
        _startNote.Text = !later || _host.StartAt is not { } at ? "" : good ? T("New downloads wait until {0}. Leave OddDownloader running until then.", Clock.Say(at))
            : T("Write a time, such as {0}. Until then, new downloads wait until {1}.", Clock.Late, Clock.Say(at));
        _startNote.Visibility = later ? Visibility.Visible : Visibility.Collapsed;
        ShowAutoNote();
        TakeBackQuestion();
    }

    /// <summary>"At once" next to a time would be two different things.</summary>
    private void ShowAutoNote() => _autoNote.Visibility = _settings.Auto && _start?.SelectedIndex != 1 ? Visibility.Visible : Visibility.Collapsed;

    private readonly System.Windows.Threading.DispatcherTimer _question = new() { Interval = TimeSpan.FromSeconds(8) };

    private void TakeBackQuestion()
    {
        _question.Stop();
        _sure = default;
        _presetNote.Visibility = Visibility.Collapsed;
    }

    /// <summary>The time has come, so the next ones start at once again.</summary>
    public void Tick()
    {
        if (_start?.SelectedIndex == 1 && _host.StartAt is null) _start.SelectedIndex = 0;
    }
}
