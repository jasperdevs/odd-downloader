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
                all.Add(name, dark);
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
