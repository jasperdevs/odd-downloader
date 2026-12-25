using System.IO;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Threading;
using OddDownloader.Engine.Queue;
using OddDownloader.Engine.YtDlp;
using OddDownloader.Services;
using OddSnap.Helpers;
using OddSnap.UI;
using static OddDownloader.UI.Parts;

namespace OddDownloader.UI;

/// <summary>A small message in the corner when something is done and the window is not in front. It never takes the keyboard.</summary>
internal sealed class DoneToast : Window
{
    private static DoneToast? _open;
    private static int _count;
    private readonly DispatcherTimer _time = new() { Interval = TimeSpan.FromSeconds(10) };

    private DoneToast(Downloader host, Job job, int count, Action showWindow)
    {
        Title = "OddDownloader";
        WindowStyle = WindowStyle.None;
        AllowsTransparency = true;
        Background = System.Windows.Media.Brushes.Transparent;
        ResizeMode = ResizeMode.NoResize;
        ShowInTaskbar = false;
        ShowActivated = false;
        Topmost = true;
        SizeToContent = SizeToContent.Height;
        Width = 360;
        WindowStartupLocation = WindowStartupLocation.Manual;
        FontFamily = UiChrome.UiFontFamily;
        SetResourceReference(ForegroundProperty, "TextFillColorPrimaryBrush");

        bool good = job.State == JobState.Done, records = job.State == JobState.Running;
        var heading = new TextBlock { Text = records ? T("Still recording") : count > 1 ? T("{0} downloads are done", count) : good ? T("Download done") : T(FailureWords.Say(job.Failure ?? FailureKind.Unknown).Title), FontSize = Sizes.Text, FontWeight = FontWeights.SemiBold, TextWrapping = TextWrapping.Wrap };
        Announce(heading);
        var title = new TextBlock { Text = job.Title, FontSize = Sizes.SmallText, TextTrimming = TextTrimming.CharacterEllipsis, Margin = new Thickness(0, 2, 0, 0) };
        title.SetResourceReference(TextBlock.ForegroundProperty, "TextFillColorSecondaryBrush");
        var close = new Wpf.Ui.Controls.Button { Content = "\uE711", FontFamily = new System.Windows.Media.FontFamily(Icons), FontSize = Sizes.SmallIcon, Width = 28, Height = 28, Padding = default, Appearance = Wpf.Ui.Controls.ControlAppearance.Transparent, BorderThickness = default, VerticalAlignment = VerticalAlignment.Top };
        AutomationProperties.SetName(close, T("Close"));
        close.Click += (_, _) => Close();

        var buttons = new StackPanel { Orientation = System.Windows.Controls.Orientation.Horizontal, Margin = new Thickness(0, 12, 0, 0) };
        if (good && count == 1 && job.Files.Any(File.Exists))
        {
            buttons.Children.Add(Do("Open", () => { AppSystem.OpenMedia(job.Files[0]); Close(); }, main: true));
            var folder = Do("Show in folder", () => { AppSystem.ShowInFolder(job.Files[0]); Close(); });
            folder.Margin = new Thickness(8, 0, 0, 0);
            buttons.Children.Add(folder);
        }
        else if (records)
        {
            buttons.Children.Add(Do("Show", () => { showWindow(); Close(); }, main: true));
            var stop = Do("Stop", () => { host.Queue.Finish(job.Id); Close(); });
            stop.ToolTip = T("Ends the recording and keeps it");
            stop.Margin = new Thickness(8, 0, 0, 0);
            buttons.Children.Add(stop);
        }
        else
            buttons.Children.Add(Do("Show", () => { showWindow(); Close(); }, main: true));

        var words = new StackPanel { Children = { heading, title } };
        var top = new DockPanel();
        DockPanel.SetDock(close, Dock.Right);
        top.Children.Add(close);
        top.Children.Add(words);
        var card = new Border { CornerRadius = new CornerRadius(8), Padding = new Thickness(16, 12, 12, 16), Child = new StackPanel { Children = { top, buttons } } };
        card.SetResourceReference(Border.BackgroundProperty, "SolidBackgroundFillColorQuarternaryBrush");
        card.SetResourceReference(Border.BorderBrushProperty, "SurfaceStrokeColorDefaultBrush");
        card.SetResourceReference(Border.BorderThicknessProperty, Look.OutlineKey);
        Content = card;
        UiScale.ApplyToWindow(this, card, scaleWindowBounds: true);
        OddSnapWindowChrome.ApplyRoundedCorners(this);
        SizeChanged += (_, _) => PutInCorner();
        Loaded += (_, _) => PutInCorner();
        // It stays while the mouse is on it.
        MouseEnter += (_, _) => _time.Stop();
        MouseLeave += (_, _) => _time.Start();
        _time.Tick += (_, _) => Close();
        _time.Start();
        Closed += (_, _) =>
        {
            _time.Stop();
            if (ReferenceEquals(_open, this))
                (_open, _count) = (null, 0);
        };
    }

    private void PutInCorner()
    {
        var area = WindowPlacement.WorkAreaOf(this);
        // Apple's messages are at the top, the others at the bottom.
        WindowPlacement.Put(this, area.Right - ActualWidth - 8, OperatingSystem.IsMacOS() ? area.Top + 8 : area.Bottom - ActualHeight - 8);
    }

    /// <summary>One at a time: when several are done they are counted.</summary>
    public static DoneToast Tell(Downloader host, Job job, Action showWindow)
    {
        int count = _count + 1;
        _open?.Close();
        _open = new DoneToast(host, job, count, showWindow);
        _count = count;
        _open.Show();
        return _open;
    }

    /// <summary>The window was closed, and a stream has no end that anybody knows.</summary>
    public static DoneToast TellRecording(Downloader host, Job job, Action showWindow)
    {
        _open?.Close();
        _open = new DoneToast(host, job, 1, showWindow);
        _open.Show();
        return _open;
    }

    public static void CloseAll() => _open?.Close();
}
