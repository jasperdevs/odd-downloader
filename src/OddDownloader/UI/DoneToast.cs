using System.IO;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Media.Animation;
using System.Windows.Threading;
using OddDownloader.Engine.Queue;
using OddDownloader.Engine.YtDlp;
using OddDownloader.Services;
using OddSnap.Helpers;
using OddSnap.Native;
using OddSnap.UI;
using OddSnap.UI.Controls;
using static OddDownloader.UI.Parts;

namespace OddDownloader.UI;

/// <summary>
/// OddSnap's preview, for a download: the picture of the video with its name below. The buttons are on the picture while
/// the mouse is there, a click shows the file in its folder, and the file can be dragged out. It never takes the keyboard.
/// </summary>
internal sealed class DoneToast : Window
{
    private static DoneToast? _open;
    private static int _count;

    // As in OddSnap's ToastWindow.
    private const int PictureWidth = 320, PictureHeight = 180, ComeTime = 140, LeaveTime = 150, ShortWay = 40;
    private readonly DispatcherTimer _time = new();
    private readonly System.Diagnostics.Stopwatch _seen = new();
    private readonly List<ButtonBorder> _onPicture = [];
    private readonly Action _clicked;
    private readonly string? _file;
    private TimeSpan _left;
    private System.Windows.Point _pressedAt;
    private bool _leaves, _answered, _drags;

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
        WindowStartupLocation = WindowStartupLocation.Manual;
        FontFamily = UiChrome.UiFontFamily;
        Cursor = System.Windows.Input.Cursors.Hand;
        SetResourceReference(ForegroundProperty, "TextFillColorPrimaryBrush");

        bool good = job.State == JobState.Done, records = job.State == JobState.Running, failed = !good && !records;
        _file = good && count == 1 ? job.Files.FirstOrDefault(File.Exists) : null;
        bool hasPicture = good && job.Picture is not null;
        Width = hasPicture ? PictureWidth : 360;
        // What has to be answered or read stays longer.
        _left = TimeSpan.FromSeconds(good ? 4 : 10);
        moves &= !Motion.Disabled;
        Opacity = moves ? 0 : 1;
        void Show() { showWindow(); Answered(); }
        void Open() { AppSystem.OpenMedia(_file!); Answered(); }
        void Folder() { AppSystem.ShowInFolder(_file!); Answered(); }
        _clicked = _file is not null ? Folder : Show;

        var heading = new TextBlock { Text = records ? T("Still recording") : count > 1 ? T("{0} downloads are done", count) : good ? T("Download done") : T(FailureWords.Say(job.Failure ?? FailureKind.Unknown).Title), FontSize = Sizes.Text, FontWeight = FontWeights.SemiBold, TextWrapping = TextWrapping.Wrap };
        Announce(heading);
        var title = new TextBlock { Text = job.Title, FontSize = Sizes.Text, TextTrimming = TextTrimming.CharacterEllipsis, Margin = new Thickness(0, 2, 0, 0) };
        title.SetResourceReference(TextBlock.ForegroundProperty, "TextFillColorSecondaryBrush");
        var words = new StackPanel { VerticalAlignment = VerticalAlignment.Center, Children = { heading, title } };

        var line = new DockPanel { Margin = new Thickness(16, 12, 12, 12) };
        if (!hasPicture)
        {
            // Not Icon: its look is in the main window.
            var close = new Wpf.Ui.Controls.Button { Content = "\uE711", FontFamily = new System.Windows.Media.FontFamily(Icons), FontSize = Sizes.SmallIcon, Width = 32, Height = 32, Padding = default, Appearance = Wpf.Ui.Controls.ControlAppearance.Transparent, BorderThickness = default };
            AutomationProperties.SetName(close, T("Close"));
            close.Click += (_, _) => Answered();
            close.VerticalAlignment = VerticalAlignment.Top;
            close.Margin = new Thickness(8, -4, -4, 0);
            DockPanel.SetDock(close, Dock.Right);
            line.Children.Add(close);
            if (failed)
            {
                var sign = new TextBlock { Text = "\uEB90", FontFamily = new System.Windows.Media.FontFamily(Icons), FontSize = 16, Margin = new Thickness(0, 2, 12, 0), VerticalAlignment = VerticalAlignment.Top };
                sign.SetResourceReference(TextBlock.ForegroundProperty, "SystemFillColorCriticalBrush");
                DockPanel.SetDock(sign, Dock.Left);
                line.Children.Add(sign);
            }

            var answers = new StackPanel { Orientation = System.Windows.Controls.Orientation.Horizontal, Margin = new Thickness(0, 8, 0, 0) };
            answers.Children.Add(_file is not null ? Do("Open", Open) : Do("Show", Show));
            if (records)
            {
                var stop = Do("Stop", () => { host.Queue.Finish(job.Id); Answered(); });
                stop.ToolTip = T("Ends the recording and keeps it");
                stop.Margin = new Thickness(8, 0, 0, 0);
                answers.Children.Add(stop);
            }
            words.Children.Add(answers);
        }
        line.Children.Add(words);

        var inside = new StackPanel();
        if (hasPicture)
        {
            var picture = Picture(PictureWidth, PictureHeight, job.Choice.AudioOnly ? "\uE767" : "\uE714", host.Pictures.GetAsync(job.Picture, PictureWidth * 2));
            picture.CornerRadius = new CornerRadius(Look.SurfaceRadius, Look.SurfaceRadius, 0, 0);
            var area = new Grid { Children = { picture } };
            area.Children.Add(OnPicture("\uE711", T("Close"), Answered, System.Windows.HorizontalAlignment.Right, VerticalAlignment.Top, new Thickness(0, 8, 8, 0)));
            if (_file is not null)
            {
                area.Children.Add(OnPicture("\uE768", T("Open"), Open, System.Windows.HorizontalAlignment.Left, VerticalAlignment.Bottom, new Thickness(8, 0, 0, 8)));
                area.Children.Add(OnPicture("\uE838", T("Show in folder"), Folder, System.Windows.HorizontalAlignment.Left, VerticalAlignment.Bottom, new Thickness(48, 0, 0, 8)));
            }
            inside.Children.Add(area);
        }
        inside.Children.Add(line);

        var card = new Border { CornerRadius = new CornerRadius(Look.SurfaceRadius), Child = inside };
        card.SetResourceReference(Border.BackgroundProperty, Look.PanelBrush);
        card.SetResourceReference(Border.BorderBrushProperty, "SurfaceStrokeColorFlyoutBrush");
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
            BeginAnimation(OpacityProperty, Motion.To(1, ComeTime, Motion.SmoothOut));
            Wait();
        };
        // It stays while the mouse is on it, and comes back when the mouse gets there in time.
        MouseEnter += (_, _) =>
        {
            if (_answered)
                return;
            ShowButtons(true);
            _time.Stop();
            _left -= _seen.Elapsed;
            _seen.Reset();
            if (_left < TimeSpan.FromSeconds(1))
                _left = TimeSpan.FromSeconds(1);
            if (!_leaves)
                return;
            _leaves = false;
            BeginAnimation(OpacityProperty, null);
            Opacity = 1;
            PutInCorner();
        };
        MouseLeave += (_, _) =>
        {
            ShowButtons(false);
            if (!_leaves && !_drags)
                Wait();
        };
        MouseLeftButtonDown += (_, e) =>
        {
            if (_answered || e.Handled)
                return;
            _pressedAt = e.GetPosition(this);
            CaptureMouse();
        };
        MouseMove += (_, e) => DragOut(e);
        MouseLeftButtonUp += (_, _) =>
        {
            if (!IsMouseCaptured)
                return;
            ReleaseMouseCapture();
            _clicked();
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

    /// <summary>A button of OddSnap's previews: only there while the mouse is on the picture.</summary>
    private ButtonBorder OnPicture(string glyph, string name, Action clicked, System.Windows.HorizontalAlignment x, VerticalAlignment y, Thickness margin)
    {
        var icon = new TextBlock { Text = glyph, FontFamily = new System.Windows.Media.FontFamily(Icons), FontSize = 16, HorizontalAlignment = System.Windows.HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center };
        var button = new ButtonBorder { Width = 32, Height = 32, CornerRadius = new CornerRadius(4), BorderThickness = Look.Outline, HorizontalAlignment = x, VerticalAlignment = y, Margin = margin, Opacity = 0, Child = icon, ToolTip = name };
        AutomationProperties.SetName(button, name);
        button.SetResourceReference(Border.BorderBrushProperty, "ControlStrokeColorDefaultBrush");
        void Paint(bool active) => button.SetResourceReference(Border.BackgroundProperty, active ? "SolidBackgroundFillColorTertiaryBrush" : "SolidBackgroundFillColorQuarternaryBrush");
        Paint(false);
        button.MouseEnter += (_, _) => Paint(true);
        button.MouseLeave += (_, _) => Paint(false);
        button.MouseLeftButtonDown += (_, e) =>
        {
            e.Handled = true;
            if (!_answered)
                clicked();
        };
        _onPicture.Add(button);
        return button;
    }

    internal void ShowButtons(bool there)
    {
        foreach (var button in _onPicture)
            button.BeginAnimation(OpacityProperty, Motion.To(there ? 1 : 0, 150, Motion.SmoothOut));
    }

    private void DragOut(System.Windows.Input.MouseEventArgs e)
    {
        if (_file is null || _drags || !IsMouseCaptured || e.LeftButton != MouseButtonState.Pressed)
            return;
        var way = e.GetPosition(this) - _pressedAt;
        if (Math.Abs(way.X) < 5 && Math.Abs(way.Y) < 5)
            return;
        _drags = true;
        try
        {
            var data = new System.Windows.DataObject();
            data.SetFileDropList([_file]);
            if (System.Windows.DragDrop.DoDragDrop(this, data, System.Windows.DragDropEffects.Copy) != System.Windows.DragDropEffects.None)
                Answered();
        }
        catch (Exception problem) when (problem is System.Runtime.InteropServices.ExternalException or IOException or InvalidOperationException)
        {
            Log.Write("WARN", "toast", "The file could not be dragged.", problem);
        }
        finally
        {
            _drags = false;
            ReleaseMouseCapture();
            if (!_leaves && !IsMouseOver)
                Wait();
        }
    }

    private System.Windows.Point Corner => WindowPlacement.WorkAreaOf(this) is var area ? new(area.Right - ActualWidth - 8, area.Bottom - ActualHeight - 8) : default;

    private void PutInCorner()
    {
        if (_leaves)
            return;
        BeginAnimation(LeftProperty, null);
        WindowPlacement.Put(this, Corner.X, Corner.Y);
    }

    private void Wait()
    {
        _seen.Restart();
        _time.Stop();
        _time.Interval = _left;
        _time.Start();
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

    /// <summary>To the right and off the screen. With another screen there it would slide across that, so it goes a little way and fades.</summary>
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
        double way = ActualWidth + 24;
        bool free = IsFree(way);
        BeginAnimation(LeftProperty, Away(Left, Left + (free ? way : ShortWay)));
        if (!free)
            BeginAnimation(OpacityProperty, Away(1, 0));
        _time.Interval = TimeSpan.FromMilliseconds(LeaveTime + 80);
        _time.Start();
    }

    private static DoubleAnimationUsingKeyFrames Away(double from, double to)
    {
        var time = TimeSpan.FromMilliseconds(LeaveTime);
        var away = new DoubleAnimationUsingKeyFrames { Duration = time, FillBehavior = FillBehavior.HoldEnd };
        away.KeyFrames.Add(new DiscreteDoubleKeyFrame(from, KeyTime.FromTimeSpan(TimeSpan.Zero)));
        // Things that leave speed up, but start moving right away.
        away.KeyFrames.Add(new SplineDoubleKeyFrame(to, KeyTime.FromTimeSpan(time), new KeySpline(0.4, 0.1, 1, 0.7)));
        PageTransition.UseScreenRefreshRate(away);
        return away;
    }

    private bool IsFree(double way)
    {
        if (!User32.GetWindowRect(new WindowInteropHelper(this).Handle, out var now))
            return true;
        var there = now.ToRectangle();
        there.Offset((int)(way * System.Windows.Media.VisualTreeHelper.GetDpi(this).DpiScaleX), 0);
        return !MonitorAreas.All().Any(monitor => monitor.Bounds.IntersectsWith(there));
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
