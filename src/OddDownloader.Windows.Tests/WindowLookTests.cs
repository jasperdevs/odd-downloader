using System.IO;
using System.Runtime.ExceptionServices;
using System.Windows;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Windows.Threading;
using OddDownloader.Looks;
using OddSnap;
using OddSnap.Presentation;
using Xunit;
using Application = System.Windows.Application;
using Brush = System.Windows.Media.Brush;
using Point = System.Windows.Point;
using Size = System.Windows.Size;

namespace OddDownloader.Windows.Tests;

/// <summary>Every window opens, dark and light.</summary>
public class WindowLookTests
{
    private static readonly System.Collections.Concurrent.BlockingCollection<Action> Work = [];
    private static readonly string Data = Directory.CreateTempSubdirectory("odddownloader-look-").FullName;

    static WindowLookTests()
    {
        // Never the settings and the log of the person whose computer this is.
        Environment.SetEnvironmentVariable("ODDDOWNLOADER_DATA", Data);
        var thread = new Thread(() =>
        {
            SynchronizationContext.SetSynchronizationContext(new DispatcherSynchronizationContext(Dispatcher.CurrentDispatcher));
            var app = new App { OnlyHasResources = true, ShutdownMode = ShutdownMode.OnExplicitShutdown };
            app.InitializeComponent();
            foreach (var work in Work.GetConsumingEnumerable())
                work();
        }) { IsBackground = true };
        thread.SetApartmentState(ApartmentState.STA);
        thread.Start();
        AppDomain.CurrentDomain.ProcessExit += (_, _) =>
        {
            try { Directory.Delete(Data, true); }
            catch (Exception e) when (e is IOException or UnauthorizedAccessException) { }
        };
    }

    public static TheoryData<string, bool> All()
    {
        var all = new TheoryData<string, bool>();
        foreach (var name in Scenes.Names)
            foreach (var dark in (bool[])[true, false])
                if (Scenes.IsWanted($"windows-{(dark ? "dark" : "light")}-{name}")) all.Add(name, dark);
        return all;
    }

    [Theory]
    [MemberData(nameof(All))]
    public void Opens(string name, bool dark) => Run(() =>
    {
        OddSnap.UI.Motion.Disabled = true;
        UseLook(dark);
        using var scenes = new Scenes(Data, Path.Combine(AppContext.BaseDirectory, "Pictures"));
        var window = scenes.Open(name, Wait);
        // Before anything slow: a toast goes away by itself.
        Assert.True(window.IsVisible);
        Wait();
        Save(window, $"windows-{(dark ? "dark" : "light")}-{name}");
        Assert.InRange(window.ActualWidth, 40, 1920);
        window.Close();
        Wait();
    });

    /// <summary>It comes in, stays about four seconds and goes, all by itself.</summary>
    [Fact]
    public void AMessageComesAndGoes() => Run(() =>
    {
        OddSnap.UI.Motion.Disabled = false;
        if (OddSnap.UI.Motion.Disabled)
            return; // animations are off on this computer
        UseLook(true);
        using var scenes = new Scenes(Data, Path.Combine(AppContext.BaseDirectory, "Pictures"));
        var watch = System.Diagnostics.Stopwatch.StartNew();
        var window = scenes.Open("Toast", () => { });
        var seen = new List<(double Time, double Left, double Opacity)>();
        var closed = false;
        window.Closed += (_, _) => closed = true;
        EventHandler frame = (_, _) => seen.Add((watch.Elapsed.TotalSeconds, window.Left, window.Opacity));
        CompositionTarget.Rendering += frame;
        while (!closed && watch.Elapsed.TotalSeconds < 15)
        {
            Dispatcher.CurrentDispatcher.Invoke(() => { }, DispatcherPriority.ApplicationIdle);
            Thread.Sleep(2);
        }
        CompositionTarget.Rendering -= frame;
        var stayed = watch.Elapsed.TotalSeconds;
        OddSnap.UI.Motion.Disabled = true;
        var said = $"{stayed:0.00} s, " + string.Join(" ", seen.Where(s => s.Opacity < 1).Select(s => $"{s.Time:0.00}:{s.Left:0}/{s.Opacity:0.00}"));
        TestContext.Current.SendDiagnosticMessage(said);
        if (Environment.GetEnvironmentVariable("ODDDOWNLOADER_TEST_PICTURES") is { Length: > 0 } folder)
            File.WriteAllText(Path.Combine(Directory.CreateDirectory(folder).FullName, "message.txt"), said);
        Assert.True(closed);
        // Only the ends: a slow computer leaves out what is between them.
        var there = seen.First(s => s.Opacity == 1);
        Assert.InRange(stayed - there.Time, 3, 9);
        Assert.True(seen[0].Opacity < 1);

        Assert.True(seen[^1].Left > there.Left);
    });

    [Fact]
    public void AMenuBelowAnIconHasLetters() => Run(() =>
    {
        UseLook(true);
        using var scenes = new Scenes(Data, Path.Combine(AppContext.BaseDirectory, "Pictures"));
        var window = scenes.Open("Downloads", Wait);
        var icon = OddDownloader.UI.Parts.Icon("\uE712", "More", () => { });
        ((System.Windows.Controls.Panel)window.FindName("PageHost")).Children.Add(icon);
        var line = OddDownloader.UI.Parts.MenuLine("Open the page", () => { });
        var menu = OddDownloader.UI.Parts.ShowMenu(icon, [line]);
        Wait();
        Assert.DoesNotContain("Icons", line.FontFamily.Source);
        Assert.InRange(line.FontSize, 12, 15);
        menu.IsOpen = false;
        window.Close();
        Wait();
    });

    /// <summary>
    /// How long a click takes until the page behind it is laid out and drawn, also the first time. The numbers go into
    /// docs-internal/SPEED.md. The limit here has room for a slow machine that does something else as well.
    /// </summary>
    [Fact]
    public void AClickAnswersAtOnce() => Run(() =>
    {
        UseLook(true);
        using var scenes = new Scenes(Data, Path.Combine(AppContext.BaseDirectory, "Pictures"));
        var window = scenes.Open("Downloads", Wait);
        var pages = new[] { "GeneralTab", "AboutTab", "DownloadsTab" };
        var rounds = new List<double[]>();
        for (var round = 0; round < 6; round++)
        {
            rounds.Add([.. pages.Select(name =>
            {
                var page = (System.Windows.Controls.RadioButton)window.FindName(name);
                var watch = System.Diagnostics.Stopwatch.StartNew();
                page.IsChecked = true;
                // Everything up to drawing comes before this.
                Dispatcher.CurrentDispatcher.Invoke(() => { }, DispatcherPriority.Loaded);
                var time = watch.Elapsed.TotalMilliseconds;
                Wait();
                return time;
            })]);
        }
        window.Close();
        Wait();
        foreach (var round in rounds) TestContext.Current.SendDiagnosticMessage(string.Join(", ", round.Select(t => t.ToString("0"))) + " ms");
        if (Environment.GetEnvironmentVariable("ODDDOWNLOADER_TEST_PICTURES") is { Length: > 0 } folder)
            File.WriteAllLines(Path.Combine(Directory.CreateDirectory(folder).FullName, "clicks.txt"), rounds.Select(round => string.Join(", ", round.Select(t => t.ToString("0", System.Globalization.CultureInfo.InvariantCulture)))));
        Assert.InRange(rounds.SelectMany(r => r).Order().ElementAt(9), 0, 400);
    });

    /// <summary>
    /// How long the settings and a list of 2,000 take to be there, and the page to be filled with them. The first round is
    /// the one of a start. The numbers go into start.txt.
    /// </summary>
    [Fact]
    public void ALongListIsThereAtOnce() => Run(() =>
    {
        UseLook(true);
        var folder = Directory.CreateDirectory(Path.Combine(Data, "long-list")).FullName;
        File.WriteAllText(Path.Combine(folder, "settings.json"), """{"folder":"C:\\Videos","maxHeight":1080}""");
        File.WriteAllText(Path.Combine(folder, "queue.json"), System.Text.Json.JsonSerializer.Serialize(new
        {
            jobs = Enumerable.Range(0, 2000).Select(n => new
            {
                id = "job" + n, link = "https://videos.example/watch?v=" + n, mediaId = "v" + n, site = "Example", title = $"The film with the number {n} \u00e4", seconds = 61.5 + n,
                choice = new { maxHeight = 1080, audio = "Mp3", video = "Mp4", sponsors = "Keep", more = Array.Empty<string>() }, height = 1080, folder = @"C:\Videos", state = n % 20 == 0 ? "Paused" : n % 9 == 0 ? "Failed" : "Done",
                failure = n % 20 != 0 && n % 9 == 0 ? "NoNetwork" : null, files = new[] { $@"C:\Videos\The film with the number {n}.mp4" }, addedAt = "2026-12-24T10:00:00+00:00", endedAt = "2026-12-24T11:00:00+00:00",
            }),
            done = Array.Empty<object>(),
        }));
        var rounds = new List<double[]>();
        for (var round = 0; round < 8; round++)
        {
            var watch = System.Diagnostics.Stopwatch.StartNew();
            using var host = new OddDownloader.Services.Downloader(folder, OddDownloader.Services.Preferences.Load(folder));
            Assert.Equal(2000, host.Queue.Jobs.Count);
            var loaded = watch.Elapsed.TotalMilliseconds;
            watch.Restart();
            var window = new OddDownloader.UI.MainWindow(host) { ShowActivated = false };
            window.Show();
            Dispatcher.CurrentDispatcher.Invoke(() => { }, DispatcherPriority.Loaded);
            rounds.Add([loaded, watch.Elapsed.TotalMilliseconds]);
            Wait();
            window.Close();
            Wait();
        }
        var said = rounds.Select(round => string.Join(", ", round.Select(t => t.ToString("0.0", System.Globalization.CultureInfo.InvariantCulture)))).ToList();
        foreach (var line in said) TestContext.Current.SendDiagnosticMessage(line + " ms");
        if (Environment.GetEnvironmentVariable("ODDDOWNLOADER_TEST_PICTURES") is { Length: > 0 } folderOf)
            File.WriteAllLines(Path.Combine(Directory.CreateDirectory(folderOf).FullName, "start.txt"), said);
        Assert.InRange(rounds.Select(r => r[0]).Order().ElementAt(4), 0, 200);
    });

    /// <summary>With the colors of a Windows contrast theme ("Aquatic"), and with everything as large as it gets.</summary>
    [Theory]
    [InlineData("Downloads")]
    [InlineData("List")]
    [InlineData("Failed")]
    [InlineData("General")]
    [InlineData("Start")]
    public void OpensForPeopleWhoSeeLess(string name) => Run(() =>
    {
        OddSnap.UI.Motion.Disabled = true;
        static System.Windows.Media.Color Hex(string text) => (System.Windows.Media.Color)System.Windows.Media.ColorConverter.ConvertFromString(text);
        var contrast = typeof(Theme).GetProperty("Contrast", System.Reflection.BindingFlags.Static | System.Reflection.BindingFlags.NonPublic)!;
        contrast.SetValue(null, new ContrastPalette(Hex("#202020"), Hex("#FFFFFF"), Hex("#8EE3F0"), Hex("#263B50"), Hex("#75E9FC"), Hex("#A6A6A6"), Hex("#202020"), Hex("#FFFFFF")));
        try
        {
            UseLook(true);
            using var scenes = new Scenes(Data, Path.Combine(AppContext.BaseDirectory, "Pictures"));
            OddSnap.UI.UiScale.Set(1.4);
            var window = scenes.Open(name, Wait);
            Wait();
            Assert.True(window.IsVisible);
            Save(window, "windows-contrast-" + name, 1);
            window.Close();
            Wait();
        }
        finally
        {
            contrast.SetValue(null, null);
            OddSnap.UI.UiScale.Set(1);
        }
    });

    /// <summary>Dark or light, whatever this computer is set to.</summary>
    private static void UseLook(bool dark)
    {
        const System.Reflection.BindingFlags any = System.Reflection.BindingFlags.Static | System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Public;
        typeof(Theme).GetProperty(nameof(Theme.IsDark), any)!.SetValue(null, dark);
        typeof(App).GetMethod("ApplyFluentControlTheme", any)!.Invoke(null, null);
        Theme.ApplyTo(Application.Current.Resources);
    }

    private static void Run(Action test)
    {
        Exception? problem = null;
        using var done = new ManualResetEventSlim();
        Work.Add(() =>
        {
            try { test(); }
            catch (Exception e) { problem = e; }
            done.Set();
        });
        if (!done.Wait(TimeSpan.FromMinutes(1)))
            throw new TimeoutException("The window did not finish.");
        if (problem is not null)
            ExceptionDispatchInfo.Throw(problem);
    }

    /// <summary>What is looked up comes from another thread.</summary>
    private static void Wait()
    {
        for (int i = 0; i < 12; i++)
        {
            var frame = new DispatcherFrame();
            Dispatcher.CurrentDispatcher.BeginInvoke(DispatcherPriority.ApplicationIdle, () => frame.Continue = false);
            Dispatcher.PushFrame(frame);
            Thread.Sleep(20);
        }
    }

    private static void Save(Window window, string name, double scale = 1.5)
    {
        if (Environment.GetEnvironmentVariable("ODDDOWNLOADER_TEST_PICTURES") is not { Length: > 0 } folder)
            return;
        Directory.CreateDirectory(folder);
        var content = (FrameworkElement)VisualTreeHelper.GetChild(window, 0);
        var size = new Size(window.ActualWidth, window.ActualHeight);
        var drawing = new DrawingVisual();
        using (var context = drawing.RenderOpen())
        {
            // What the window itself draws behind its content.
            context.DrawRectangle(window.Background is SolidColorBrush { Color.A: > 0 } own ? own : (Brush)Application.Current.Resources["SolidBackgroundFillColorBaseBrush"], null, new Rect(size));
            context.DrawRectangle(new VisualBrush(content) { ViewboxUnits = BrushMappingMode.Absolute, Viewbox = new Rect(new Point(), size), Stretch = Stretch.Fill }, null, new Rect(size));
        }

        var picture = new RenderTargetBitmap((int)Math.Ceiling(size.Width * scale), (int)Math.Ceiling(size.Height * scale), 96 * scale, 96 * scale, PixelFormats.Pbgra32);
        picture.Render(drawing);
        var encoder = new PngBitmapEncoder();
        encoder.Frames.Add(BitmapFrame.Create(picture));
        using var file = File.Create(Path.Combine(folder, name + ".png"));
        encoder.Save(file);
    }
}
