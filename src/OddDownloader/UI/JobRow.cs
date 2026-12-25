using System.IO;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using OddDownloader.Engine.Queue;
using OddDownloader.Engine.YtDlp;
using OddDownloader.Services;
using Wpf.Ui.Controls;
using static OddDownloader.UI.Parts;
using Orientation = System.Windows.Controls.Orientation;
using ProgressBar = System.Windows.Controls.ProgressBar;
using TextBlock = System.Windows.Controls.TextBlock;

namespace OddDownloader.UI;

/// <summary>One download in the list.</summary>
internal sealed class JobRow : Border
{
    private readonly Downloader _host;
    private readonly Action _sites;
    private TextBlock? _status;
    private ProgressBar? _bar;
    private Job _job;
    private bool _fileWasThere;

    public JobRow(Downloader host, Job job, Action sites)
    {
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
        bool same = job.State == _job.State && job.Title == _job.Title && job.Failure == _job.Failure && job.Files.Count == _job.Files.Count;
        _job = job;
        if (!same)
            Build();
    }

    private void Build()
    {
        bool hadFocus = IsKeyboardFocusWithin;
        AutomationProperties.SetName(this, _job.Title);
        (_status, _bar) = (null, null);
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

        var picture = Picture(80, 45, _job.Choice.AudioOnly ? "\uE767" : "\uE714", _host.Pictures.GetAsync(_job.Picture, 160));
        picture.Margin = new Thickness(0, 0, 16, 0);
        picture.VerticalAlignment = VerticalAlignment.Center;
        DockPanel.SetDock(picture, Dock.Left);
        row.Children.Add(picture);

        var words = new StackPanel { VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(0, 0, 12, 0) };
        words.Children.Add(title);
        _status = Note("");
        words.Children.Add(_status);
        if (_job.State == JobState.Running)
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
                yield return Icon("\uE898", T("Download this one next"), () => _host.Queue.MoveToFront(id));
                yield return Icon(SymbolRegular.Pause20, T("Pause"), () => _host.Queue.Pause(id));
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
                yield return Icon("\uE8C8", T("Copy as command, for a terminal"), () => AppSystem.Copy(AsCommand.Line(_job, _host.Settings.RealFolder)));
                break;
        }

        yield return Icon("\uE711", _job.State == JobState.Done ? T("Remove from the list. The file stays.") : T("Cancel"), () => _host.Queue.Remove(id));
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
                _status.Text = progress is null ? T("Starting") : Words.Say(progress);
                if (_bar is not null)
                {
                    _bar.IsIndeterminate = progress?.Share is null || progress.Step != Step.Loading;
                    _bar.Value = progress?.Share ?? 0;
                }

                break;
            case JobState.Waiting:
                _status.Text = T("Waiting") + " · " + Words.Say(_job.Choice);
                break;
            case JobState.Paused:
                _status.Text = T("Paused") + " · " + Words.Say(_job.Choice);
                break;
            case JobState.Done when !_fileWasThere:
                _status.Text = T("The file was moved or deleted");
                break;
            case JobState.Done:
                long bytes = _job.Files.Select(f => new FileInfo(f)).Where(f => f.Exists).Sum(f => f.Length);
                _status.Text = $"{Path.GetExtension(_job.Files[0]).TrimStart('.').ToUpperInvariant()} · {Words.Size(bytes)} · {Path.GetFileName(Path.GetDirectoryName(_job.Files[0]))}";
                break;
        }
    }
}
