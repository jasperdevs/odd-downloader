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
    private const int Way = 24, LeaveTime = 150;
    private readonly DispatcherTimer _time = new();
    private readonly TimeSpan _stay;
    private bool _leaves, _answered;

    /// <param name="moves">False when it takes the place of one that is already there.</param>
    private DoneToast(Downloader host, Job job, int count, bool moves, Action showWindow)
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
        // What went wrong takes longer to read.
        _stay = TimeSpan.FromSeconds(good ? 4 : 6);
        moves &= !Motion.Disabled;
        Opacity = moves ? 0 : 1;
        var heading = new TextBlock { Text = records ? T("Still recording") : count > 1 ? T("{0} downloads are done", count) : good ? T("Download done") : T(FailureWords.Say(job.Failure ?? FailureKind.Unknown).Title), FontSize = Sizes.Text, FontWeight = FontWeights.SemiBold, TextWrapping = TextWrapping.Wrap };
        Announce(heading);
        var title = new TextBlock { Text = job.Title, FontSize = Sizes.SmallText, TextTrimming = TextTrimming.CharacterEllipsis, Margin = new Thickness(0, 2, 0, 0) };
        title.SetResourceReference(TextBlock.ForegroundProperty, "TextFillColorSecondaryBrush");
        var close = new Wpf.Ui.Controls.Button { Content = "\uE711", FontFamily = new System.Windows.Media.FontFamily(Icons), FontSize = Sizes.SmallIcon, Width = 28, Height = 28, Padding = default, Appearance = Wpf.Ui.Controls.ControlAppearance.Transparent, BorderThickness = default, VerticalAlignment = VerticalAlignment.Top };
        AutomationProperties.SetName(close, T("Close"));
        close.Click += (_, _) => Answered();

        var buttons = new StackPanel { Orientation = System.Windows.Controls.Orientation.Horizontal, Margin = new Thickness(0, 12, 0, 0) };
        if (good && count == 1 && job.Files.Any(File.Exists))
        {
            buttons.Children.Add(Do("Open", () => { AppSystem.OpenMedia(job.Files[0]); Answered(); }, main: true));
            var folder = Do("Show in folder", () => { AppSystem.ShowInFolder(job.Files[0]); Answered(); });
            folder.Margin = new Thickness(8, 0, 0, 0);
            buttons.Children.Add(folder);
        }
        else if (records)
        {
            buttons.Children.Add(Do("Show", () => { showWindow(); Answered(); }, main: true));
            var stop = Do("Stop", () => { host.Queue.Finish(job.Id); Answered(); });
            stop.ToolTip = T("Ends the recording and keeps it");
            stop.Margin = new Thickness(8, 0, 0, 0);
            buttons.Children.Add(stop);
        }
        else
            buttons.Children.Add(Do("Show", () => { showWindow(); Answered(); }, main: true));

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
        Loaded += (_, _) =>
        {
            PutInCorner();
            Wait();
        };
        // Not earlier: the first picture takes a while, and the way in would be over before anybody sees it.
        ContentRendered += (_, _) =>
        {
            if (!moves || _leaves)
                return;
            Move(from: Hidden, to: Corner.Y, opacity: 1, 200, Motion.SmoothOut);
            Wait();
        };
        // It stays while the mouse is on it, and comes back when the mouse gets there in time.
        MouseEnter += (_, _) =>
        {
            if (_answered)
                return;
            _time.Stop();
            if (!_leaves)
                return;
            _leaves = false;
            Move(from: Top, to: Corner.Y, opacity: 1, LeaveTime, Motion.SmoothOut);
        };
        MouseLeave += (_, _) =>
        {
            if (!_leaves)
                Wait();
        };
        _time.Tick += (_, _) =>
        {
            if (_leaves)
                Close();
            else
                Leave();
        };
        Closed += (_, _) =>
        {
            _time.Stop();
            if (ReferenceEquals(_open, this))
                (_open, _count) = (null, 0);
        };
    }

    // Apple's messages are at the top, the others at the bottom.
    private System.Windows.Point Corner => WindowPlacement.WorkAreaOf(this) is var area
        ? new(area.Right - ActualWidth - 8, OperatingSystem.IsMacOS() ? area.Top + 8 : area.Bottom - ActualHeight - 8) : default;

    /// <summary>Where it comes from and goes to: a little nearer to the edge of the screen.</summary>
    private double Hidden => Corner.Y + (OperatingSystem.IsMacOS() ? -Way : Way);

    private void PutInCorner()
    {
        if (_leaves)
            return;
        BeginAnimation(TopProperty, null);
        WindowPlacement.Put(this, Corner.X, Corner.Y);
    }

    private void Wait()
    {
        _time.Stop();
        _time.Interval = _stay;
        _time.Start();
    }

    /// <summary>The whole window moves and fades. Its content alone would leave an empty panel behind.</summary>
    private void Move(double from, double to, double opacity, int milliseconds, System.Windows.Media.Animation.IEasingFunction easing)
    {
        BeginAnimation(TopProperty, Motion.FromTo(from, to, milliseconds, easing));
        BeginAnimation(OpacityProperty, Motion.To(opacity, milliseconds, easing));
    }

    private void Answered()
    {
        if (_answered)
            return;
        _answered = true;
        // A second click on the way out does nothing.
        IsHitTestVisible = false;
        Leave();
    }

    private void Leave()
    {
        if (_leaves)
            return;
        _leaves = true;
        _time.Stop();
        if (Motion.Disabled || !IsLoaded)
        {
            Close();
            return;
        }
        Move(from: Top, to: Hidden, opacity: 0, LeaveTime, Motion.SoftOut);
        _time.Interval = TimeSpan.FromMilliseconds(LeaveTime);
        _time.Start();
    }

    /// <summary>One at a time: when several are done they are counted.</summary>
    public static DoneToast Tell(Downloader host, Job job, Action showWindow)
    {
        bool isThere = _open is { _leaves: false };
        int count = isThere ? _count + 1 : 1;
        _open?.Close();
        _open = new DoneToast(host, job, count, moves: !isThere, showWindow);
        _count = count;
        _open.Show();
        return _open;
    }

    /// <summary>The window was closed, and a stream has no end that anybody knows.</summary>
    public static DoneToast TellRecording(Downloader host, Job job, Action showWindow)
    {
        _open?.Close();
        _open = new DoneToast(host, job, 1, moves: true, showWindow);
        _open.Show();
        return _open;
    }

    public static void CloseAll() => _open?.Answered();
}
