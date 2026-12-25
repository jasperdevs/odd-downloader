using System.IO;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using OddDownloader.Engine.Links;
using OddDownloader.Engine.Media;
using OddDownloader.Engine.Queue;
using OddDownloader.Engine.YtDlp;
using OddDownloader.Services;
using Wpf.Ui.Controls;
using static OddDownloader.UI.Parts;
using MenuItem = System.Windows.Controls.MenuItem;
using Orientation = System.Windows.Controls.Orientation;
using ProgressBar = System.Windows.Controls.ProgressBar;
using TextBlock = System.Windows.Controls.TextBlock;

namespace OddDownloader.UI;

/// <summary>One download in the list.</summary>
internal sealed class JobRow : Border
{
    private readonly Downloader _host;
    private readonly Action _sites;
    private readonly Action<string> _wholeList, _again;
    private TextBlock? _status;
    private ProgressBar? _bar;
    private Job _job;
    private bool _fileWasThere, _wasLater;
    private long _sure;
    private static long _lastGone = -DoubleClick;

    /// <summary>X was clicked a moment ago, and is asked for once more.</summary>
    private bool IsSure => _sure > 0 && Environment.TickCount64 - _sure < 8000;

    private bool IsRecording => _job is { Live: true, Stopped: false, State: JobState.Running };

    /// <param name="wholeList">Shows all of the list that the link of this one is in.</param>
    /// <param name="again">Shows the video, to choose something else of it.</param>
    public JobRow(Downloader host, Job job, Action sites, Action<string> wholeList, Action<string> again)
    {
        (_wholeList, _again) = (wholeList, again);
        _host = host;
        _job = job;
        _sites = sites;
        this.Styled("SettingCard");
        Build();
    }

    public void Show(Job job)
    {
        if (ReferenceEquals(job, _job) || job == _job)
            return;
        // Only what can be seen counts. A row that is built again loses the keyboard focus.
        bool same = job.State == _job.State && job.Title == _job.Title && job.Failure == _job.Failure && job.Files.Count == _job.Files.Count && job.Stopped == _job.Stopped && _host.Queue.IsLater(job) == _wasLater;
        _job = job;
        if (!same)
            Build();
    }

    private void Build()
    {
        bool hadFocus = IsKeyboardFocusWithin;
        AutomationProperties.SetName(this, _job.Title);
        (_status, _bar, _wasLater, _sure) = (null, null, _host.Queue.IsLater(_job), 0);
        var title = LinkCard.OneLine(_job.Title.Length > 0 ? _job.Title : _job.Link);
        title.ToolTip = title.Text;
        if (_job is { State: JobState.Failed, Failure: { } kind })
        {
            Child = LinkCard.FailureView(new Failure(kind, _job.Remedy, _job.FailureDetail), title,
                () => _host.Queue.Remove(_job.Id), () => _host.Queue.Resume(_job.Id), _sites);
            return;
        }

        var row = new DockPanel { MinHeight = 52 };
        var buttons = new StackPanel { Orientation = Orientation.Horizontal, VerticalAlignment = VerticalAlignment.Center };
        foreach (var button in Buttons())
            buttons.Children.Add(button);
        DockPanel.SetDock(buttons, Dock.Right);
        row.Children.Add(buttons);

        var picture = Picture(80, 45, _job.Choice.OnlySubtitles ? "\uE7F0" : _job.Choice.AudioOnly ? "\uE767" : "\uE714", _host.Pictures.GetAsync(_job.Picture, 160));
        picture.Margin = new Thickness(0, 0, 16, 0);
        picture.VerticalAlignment = VerticalAlignment.Center;
        DockPanel.SetDock(picture, Dock.Left);
        row.Children.Add(picture);

        var words = new StackPanel { VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(0, 0, 12, 0) };
        words.Children.Add(title);
        _status = Note("");
        words.Children.Add(_status);
        // Nobody knows how long a stream goes on, and a bar that never fills says nothing.
        if (_job.State == JobState.Running && !IsRecording)
            words.Children.Add(_bar = new ProgressBar { Maximum = 1, Margin = new Thickness(0, 4, 0, 4) });
        row.Children.Add(words);
        Child = row;
        _fileWasThere = _job.State == JobState.Done && _job.Files.Any(File.Exists);
        Refresh();
        if (hadFocus && buttons.Children.Count > 0)
            buttons.Children[0].Focus();
    }

    private IEnumerable<UIElement> Buttons()
    {
        string id = _job.Id;
        switch (_job.State)
        {
            case JobState.Waiting:
                yield return _wasLater ? Icon(SymbolRegular.Play20, T("Start now"), () => _host.Queue.MoveToFront(id))
                    : Icon("\uE898", T("Download this one next"), () => _host.Queue.MoveToFront(id));
                yield return Icon(SymbolRegular.Pause20, T("Pause"), () => _host.Queue.Pause(id));
                break;
            case JobState.Running when _job.Live:
                if (!IsRecording) break;
                var end = Do("Stop", () => _host.Queue.Finish(id));
                end.ToolTip = T("Ends the recording and keeps it");
                yield return end;
                break;
            case JobState.Running:
                yield return Icon(SymbolRegular.Pause20, T("Pause"), () => _host.Queue.Pause(id));
                break;
            case JobState.Paused:
                yield return Icon(SymbolRegular.Play20, T("Resume"), () => _host.Queue.Resume(id));
                break;
            case JobState.Done when _job.Files.Count > 0:
                yield return Icon(SymbolRegular.Play20, T("Open"), () => AppSystem.OpenMedia(_job.Files[0]));
                yield return Icon("\uE838", T("Show in folder"), () => AppSystem.ShowInFolder(_job.Files[0]));
                Wpf.Ui.Controls.Button? more = null;
                more = Icon("\uE712", T("More"), () => ShowMenu(more!, Menu()));
                yield return more;
                break;
        }

        yield return Icon("\uE711", _job.State == JobState.Done ? T("Remove from the list. The file stays.") : IsRecording ? T("Throw the recording away") : T("Cancel"), () =>
        {
            // The row below moves up under the mouse, and the second half of a double click would take that one too.
            if (Environment.TickCount64 - _lastGone < DoubleClick) return;
            // What is live can't be fetched again.
            if (IsRecording && !IsSure) { _sure = _lastGone = Environment.TickCount64; Refresh(); }
            else
            {
                _lastGone = Environment.TickCount64;
                _host.Queue.Remove(id);
            }
        });
    }

    internal IEnumerable<MenuItem?> Menu()
    {
        var there = _job.Files.FirstOrDefault(File.Exists);
        if (there is not null && !_job.Choice.OnlySubtitles)
        {
            var end = Path.GetExtension(there);
            var kinds = new List<DownloadChoice>();
            if (!_job.Choice.AudioOnly) kinds.AddRange(Enum.GetValues<VideoKind>().Select(k => new DownloadChoice { Video = k }));
            kinds.AddRange(new[] { AudioKind.Mp3, AudioKind.M4a, AudioKind.Opus, AudioKind.Flac, AudioKind.Wav }.Select(k => new DownloadChoice { AudioOnly = true, Audio = k }));
            yield return MenuLine("Convert to", null, [.. kinds.Where(k => !ChoiceMaker.Extension(k).Equals(end, StringComparison.OrdinalIgnoreCase))
                .Select(k => MenuLine(k.AudioOnly ? Words.Say(k.Audio) : Words.Say(k.Video), () => _host.Queue.Add([_host.Queue.MakeConversion(there, k, _job)])))]);
        }
        if (_job.Link.Length > 0)
        {
            if (LinkReader.IsVideoInList(_job.Link)) yield return MenuLine("Show the whole list", () => _wholeList(_job.Link));
            if (_job is { Source: null, Live: false }) yield return MenuLine("Another quality, or only a part", () => _again(_job.Link));
            yield return MenuLine("Download again", () => _host.Queue.Add([_job with
            {
                Id = Guid.NewGuid().ToString("N"), State = JobState.Waiting, Files = [], EndedAt = null, Note = "", Source = null, Stopped = false, StartAt = _host.StartAt, AddedAt = DateTimeOffset.UtcNow,
            }]));
            if (_job is { Choice: { AudioOnly: false, OnlySubtitles: false }, Source: null, Live: false }) yield return MenuLine("Get the subtitles", () => _host.Queue.Add([_job with
            {
                Id = Guid.NewGuid().ToString("N"), State = JobState.Waiting, Files = [], EndedAt = null, Note = "", Height = null, Pick = null, ExpectedBytes = null, AddedAt = DateTimeOffset.UtcNow, Choice = new DownloadChoice { OnlySubtitles = true },
            }]));
            yield return null;
            yield return MenuLine("Open the page", () => AppSystem.Open(_job.Link));
            yield return MenuLine("Copy the link", () => AppSystem.Copy(_job.Link));
        }
        yield return MenuLine("Copy as command, for a terminal", () => AppSystem.Copy(AsCommand.Line(_job, _host.Settings.RealFolder)));
        if (there is null) yield break;
        yield return null;
        yield return MenuLine(OperatingSystem.IsWindows() ? "Move the file to the Recycle Bin" : "Move the file to the Trash", () =>
        {
            if (AppSystem.ToTrash(_job.Files.Where(File.Exists))) _host.Queue.Remove(_job.Id);
        });
    }

    /// <summary>The line below the title and the bar. Called a few times a second while something runs.</summary>
    public void Refresh()
    {
        if (_status is null)
            return;
        switch (_job.State)
        {
            case JobState.Running:
                var progress = _host.Queue.Progress(_job.Id);
                _status.Text = (progress is null ? T("Starting") : Words.Say(progress)) + (IsSure ? "\n" + T("Click X once more to throw this recording away.") : "");
                // The same song as MP3 and as FLAC, one below the other.
                if (_host.Queue.Jobs.Any(j => j.Id != _job.Id && j.Title == _job.Title && j.State != JobState.Failed)) _status.Text = Words.Say(_job) + " · " + _status.Text;
                if (_bar is not null)
                {
                    _bar.IsIndeterminate = progress?.Share is null || progress.Step != Step.Loading;
                    _bar.Value = progress?.Share ?? 0;
                }

                break;
            case JobState.Waiting:
                _status.Text = (_job.StartAt is { } at && _wasLater ? T("Starts at {0}", Clock.Say(at)) : T("Waiting")) + " · " + About();
                break;
            case JobState.Paused:
                _status.Text = T("Paused") + ((_host.Queue.Progress(_job.Id)?.Share ?? _job.Came) is > 0 and var share ? " · " + share.ToString("P0", OddSnap.Services.LocalizationService.CurrentCulture) : "") + " · " + About();
                break;
            case JobState.Done when !_fileWasThere:
                _status.Text = T("The file was moved or deleted");
                break;
            case JobState.Done:
                long bytes = _job.Files.Select(f => new FileInfo(f)).Where(f => f.Exists).Sum(f => f.Length);
                _status.Text = $"{Words.Say(_job, Path.GetExtension(_job.Files[0]))} · {Words.Size(bytes)} · {Path.GetFileName(Path.GetDirectoryName(_job.Files[0]))}";
                break;
        }
        if (_job.State != JobState.Running && _fileWasThere | _job.State != JobState.Done)
            foreach (var more in (string[])[_job.Choice.AudioOnly || _job.Choice.OnlySubtitles || _job.Source is not null ? "" : Words.Missing(_job.Choice.MaxHeight, _job.Height), _job.Note.Length > 0 ? T(_job.Note) : ""])
                if (more.Length > 0) _status.Text += "\n" + more;
    }

    private string About() => (_job.Source is null ? "" : T("Convert to") + " ") + Words.Say(_job);
}
