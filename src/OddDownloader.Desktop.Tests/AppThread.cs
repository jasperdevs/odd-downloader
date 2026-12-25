using System.Runtime.ExceptionServices;
using Avalonia.Headless;
using Avalonia.Threading;
using OddSnap;
using OddSnap.Desktop.Tests;
using OddSnap.Services;
using OddSnap.Toolkit;
using SkiaSharp;
using System.Windows;

namespace OddDownloader.Desktop.Tests;

/// <summary>The one thread that all windows of a program live on. They are only in memory. After OddSnap's AppThread.</summary>
internal static class AppThread
{
    private static readonly System.Collections.Concurrent.BlockingCollection<Action> Work = [];

    public static QuietDesktop Quiet { get; } = new();

    public static string DataFolder { get; } = Directory.CreateTempSubdirectory("odddownloader-look-").FullName;

    static AppThread()
    {
        // Never the settings and the log of the person whose computer this is.
        Environment.SetEnvironmentVariable("ODDDOWNLOADER_DATA", DataFolder);
        var thread = new Thread(() =>
        {
            HostApp.Platform = builder => builder.UseHeadless(new AvaloniaHeadlessPlatformOptions { UseHeadlessDrawing = false });
            OddSnap.Toolkit.Desktop.Current = Quiet;
            HostApp.PopupsStayInside = true;
            HostApp.Start();
            foreach (var work in Work.GetConsumingEnumerable())
                work();
        })
        { IsBackground = true, Name = "Windows" };
        thread.Start();
        AppDomain.CurrentDomain.ProcessExit += (_, _) =>
        {
            try { Directory.Delete(DataFolder, true); }
            catch (IOException) { }
        };
    }

    public static void Run(Action test)
    {
        Exception? problem = null;
        using var done = new ManualResetEventSlim();
        Work.Add(() =>
        {
            try { test(); }
            catch (Exception ex) { problem = ex; }
            done.Set();
        });
        if (!done.Wait(TimeSpan.FromMinutes(3)))
            throw new TimeoutException("The window did not finish.");
        if (problem is not null)
            ExceptionDispatchInfo.Throw(problem);
    }

    public static void Settle()
    {
        for (int i = 0; i < 6; i++)
        {
            Dispatcher.UIThread.RunJobs();
            AvaloniaHeadlessPlatform.ForceRenderTimerTick();
        }
    }

    /// <summary>The app with its resources, in the look of one of the systems.</summary>
    public static void UseLook(bool mac, bool dark)
    {
        bool isNew = System.Windows.Application.Current is null || SystemLook.IsMac != mac;
        SystemLook.IsMac = OddSnap.Helpers.HotkeyFormatter.IsMacStyle = mac;
        // As on macOS 26 and later. Nothing is behind the window here, so its glass is drawn in one plain grey.
        Quiet.Glass = mac ? GlassKind.Liquid : GlassKind.None;
        LocalizationService.ForgetLanguages();
        Quiet.IsDark = dark;
        Quiet.Accent = mac ? System.Drawing.Color.FromArgb(0, 122, 255) : System.Drawing.Color.FromArgb(0x35, 0x84, 0xE4);
        if (isNew)
        {
            var app = new App { OnlyHasResources = true };
            OddSnap.Presentation.Theme.OnSystemThemeChanged();
            App.ApplyFluentControlTheme();
            app.InitializeComponent();
        }

        OddSnap.Presentation.Theme.OnSystemThemeChanged();
        App.ApplyFluentControlTheme();
        Settle();
    }

    /// <summary>The sidebar as macOS 27 has it, up to the edges, wherever the picture is made. All pictures of the family are like that.</summary>
    public static void PutSidebarToTheEdges(Window window)
    {
        if (!SystemLook.IsMac || window.FindName("SidebarPane") is not System.Windows.Controls.Border pane) return;
        bool narrow = window.FindName("TitleText") is FrameworkElement { Visibility: Visibility.Visible };
        (pane.Margin, pane.CornerRadius, pane.Padding) = (default, default, new Thickness(10, narrow ? 10 : 52, 10, 0));
        // There the menu is the system's own, and the chosen page has its blue.
        pane.Resources["NavSelectedBrush"] = new System.Windows.Media.SolidColorBrush(System.Windows.Media.Color.FromRgb(0, 122, 255));
        pane.Resources["NavSelectedTextBrush"] = System.Windows.Media.Brushes.White;
        pane.Resources["NavSelectedWeight"] = FontWeights.Normal;
        Settle();
    }

    /// <summary>What a window looks like now, in this many pixels per unit.</summary>
    public static void Save(Window window, string name, double scale = 1.5, string? folder = null)
    {
        Settle();
        folder ??= Environment.GetEnvironmentVariable("ODDDOWNLOADER_TEST_PICTURES");
        if (string.IsNullOrEmpty(folder))
            return;
        Directory.CreateDirectory(folder);
        Save(window.Surface!, Path.Combine(folder, name + ".png"), scale);
    }

    internal static void Save(Surface surface, string path, double scale)
    {
        var size = surface.Root.RenderSize;
        using var picture = new SKBitmap((int)Math.Ceiling(size.Width * scale), (int)Math.Ceiling(size.Height * scale), SKColorType.Bgra8888, SKAlphaType.Premul);
        using (var canvas = new SKCanvas(picture))
        {
            canvas.Clear(SKColors.Transparent);
            canvas.Scale((float)(scale / surface.Scale));
            surface.Draw(canvas);
        }

        using var file = File.Create(path);
        picture.Encode(file, SKEncodedImageFormat.Png, 100);
    }
}
