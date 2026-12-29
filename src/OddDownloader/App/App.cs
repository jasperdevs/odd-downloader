using System.Diagnostics;
using System.IO;
using System.Windows;
using System.Windows.Threading;
using OddDownloader.Engine;
using OddDownloader.Engine.Queue;
using OddDownloader.Services;
using OddDownloader.UI;
using OddSnap.Services;
using OddSnap.UI;
using Velopack;

namespace OddSnap;

/// <summary>
/// The app. It has OddSnap's name here because it is the class behind OddSnap's App.xaml, which holds the styles,
/// title bars and fonts that every window of the family uses. Everything of OddDownloader itself is in OddDownloader.*.
/// </summary>
public partial class App : Application
{
    /// <summary>Opens the window, says how long that took, and ends. For the Actions, which start every package once.</summary>
    private const string CheckStart = "--check-start";

    /// <summary>
    /// Looks for an update, installs it and ends. A process number after it is a program that has to end first, for
    /// "odddownloader update". For the Actions too.
    /// </summary>
    private const string CheckUpdate = "--check-update";

    /// <summary>Only says whether there is a newer version. For "odddownloader update --check".</summary>
    private const string LookForUpdate = "--look-for-update";

    private static string[] _arguments = [];
    private static OneApp? _one;
    private static Task<Downloader>? _loading;
    private Downloader? _host;
    private MainWindow? _window;
    private TrayIcon? _tray;
    private IDisposable? _awake;
    private bool _quitting;

    [STAThread]
    public static void Main(string[] args)
    {
        var velopack = VelopackApp.Build();
        if (OperatingSystem.IsWindows())
        {
            velopack.OnBeforeUninstallFastCallback(_ => RemoveHelpers());
            velopack.OnAfterInstallFastCallback(_ => TerminalCommand.SetUnlessOff(AppFolders.Data));
            velopack.OnAfterUpdateFastCallback(_ => TerminalCommand.SetUnlessOff(AppFolders.Data));
        }
        velopack.Run();
        RunWithoutWindow(args);
        if (args is [CheckUpdate or LookForUpdate, ..])
        {
            Environment.Exit(Updates.CheckFromTerminalAsync(install: args[0] == CheckUpdate, args.Length > 1 && uint.TryParse(args[1], out var first) ? first : null).GetAwaiter().GetResult());
            return;
        }

        _arguments = args;
        if (!args.Contains(CheckStart) && (_one = OneApp.Start(args)) is null)
            return;
        QuickenStart();
        _loading = Task.Run(Load);
        PrepareSystem();
        var app = new App();
        app.InitializeComponent();
        app.Run();
        _one?.Dispose();
    }

    /// <summary>.NET notes what a start needs, and has it ready on another processor the next time.</summary>
    private static void QuickenStart()
    {
        try
        {
            System.Runtime.ProfileOptimization.SetProfileRoot(Directory.CreateDirectory(Path.Combine(AppFolders.Data, "start")).FullName);
            System.Runtime.ProfileOptimization.StartProfile("start");
        }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException) { }
    }

    /// <summary>What the first window needs from the disk, read while the styles are made.</summary>
    private static Downloader Load()
    {
        _ = LocalizationService.Translate(LocalizationService.ResolveLanguageCode("auto"), "Downloads");
        return new Downloader(AppFolders.Data, Preferences.Load(AppFolders.Data));
    }

    static partial void PrepareSystem();

    /// <summary>The command line, on the systems where a program with a window has one. Does not come back from it.</summary>
    static partial void RunWithoutWindow(string[] args);

    /// <summary>When someone clicks the app where the system keeps it, and it has no window.</summary>
    partial void ListenForReopen();

    /// <summary>When the system switches between light and dark, or to another accent.</summary>
    partial void FollowLook();

    /// <summary>
    /// With the app go the programs it fetched, which are large, and the small pictures. The settings stay, as in OddSnap,
    /// and the downloads are the person's.
    /// </summary>
    private static void RemoveHelpers()
    {
        try { TerminalCommand.Set(false); } catch (Exception e) when (e is IOException or UnauthorizedAccessException or System.Security.SecurityException) { }
        foreach (var folder in (string[])["tools", "pictures", "work", "start"])
        {
            try
            {
                if (Directory.Exists(Path.Combine(AppFolders.Data, folder)))
                    Directory.Delete(Path.Combine(AppFolders.Data, folder), recursive: true);
            }
            catch (Exception e) when (e is IOException or UnauthorizedAccessException) { }
        }
    }

    /// <summary>For tests, which only need its styles.</summary>
    internal bool OnlyHasResources { get; init; }

    protected override void OnStartup(StartupEventArgs e)
    {
        base.OnStartup(e);
        if (OnlyHasResources)
            return;
        ShutdownMode = ShutdownMode.OnExplicitShutdown;
        DispatcherUnhandledException += (_, problem) =>
        {
            Log.Write("ERROR", "window", "Something unexpected happened.", problem.Exception);
            problem.Handled = !_arguments.Contains(CheckStart);
        };

        _host = (_loading ?? Task.Run(Load)).GetAwaiter().GetResult();
        var settings = _host.Settings;
        Motion.Disabled = settings.NoAnimations;
        Theme.Refresh();
        LocalizationService.ApplyCurrentCulture("auto");
        ApplyFluentControlTheme();
        Theme.Changed += ApplyFluentControlTheme;
        UiScale.Set(settings.UiScale);
        Sounds.Use(settings.Sounds);
        settings.Changed += () => Sounds.Use(settings.Sounds);
        _host.Added += Sounds.Started;

        _host.Queue.Changed += () => Dispatcher.BeginInvoke(QueueChanged);
        _host.Queue.Ended += job => Dispatcher.BeginInvoke(() => JobEnded(job));
        _one?.Listen(text => Dispatcher.BeginInvoke(() =>
        {
            // A link comes first, and the first start waits for the next time.
            if (text.Length > 0) _start?.Postpone();
            ShowWindow();
            if (text.Length > 0)
                _window!.AddText(text, typed: false);
        }));

        _one?.Answer(Answer);

        ListenForReopen();
        // Nobody switches in the first moment, and the window should be there sooner.
        Dispatcher.BeginInvoke(DispatcherPriority.ApplicationIdle, FollowLook);
        if (_arguments.Contains(CheckStart))
        {
            ShowWindow();
            _window!.ContentRendered += (_, _) => Dispatcher.BeginInvoke(DispatcherPriority.ApplicationIdle, () => _ = SayStartedAsync());
            return;
        }

        Begin();
    }

    private async Task SayStartedAsync()
    {
        using var me = Process.GetCurrentProcess();
        double seconds = (DateTime.Now - me.StartTime).TotalSeconds;
        await Task.Delay(3000);
        GC.Collect();
        me.Refresh();
        Console.WriteLine($"OddDownloader {Updates.Version} started in {seconds:0.00} s, {me.WorkingSet64 / 1e6:0} MB in use, {me.PrivateMemorySize64 / 1e6:0} MB its own");
        Quit();
    }

    /// <summary>What the command line wants from the window that is open.</summary>
    private QueueAnswer Answer(QueueRequest request)
    {
        if (request is { What: SettingNames.SetInWindow, Names: [var name, var value] } && SettingNames.Find(name) is { } setting)
        {
            Dispatcher.Invoke(() =>
            {
                _host!.Settings.Change(s => setting.Put(s, value));
                Motion.Disabled = _host.Settings.NoAnimations;
                UiScale.Set(_host.Settings.UiScale);
                _window?.SettingsChanged();
            });
            return new QueueAnswer([], []);
        }
        if (request is { What: Preset.Save or Preset.Remove or Preset.Use, Names: [var preset] })
        {
            Dispatcher.Invoke(() => { Preset.Do(_host!.Settings, request.What, preset); _window?.SettingsChanged(); });
            return new QueueAnswer([], []);
        }
        if (request.What == QueueControl.Forget)
            _host!.ForgetDone();
        return QueueControl.Do(_host!.Queue, request);
    }

    private void Begin()
    {
        if (_host!.Settings.Welcomed || _arguments.Length > 0)
        {
            Go();
            return;
        }

        _start = new StartWindow(_host);
        _start.Closed += (_, _) =>
        {
            var postponed = _start.IsPostponed;
            _start = null;
            if (_quitting) return;
            if (!postponed) _host.Settings.Change(s => s.Welcomed = true);
            // One after the other, never two windows.
            if (postponed) Go();
            else Dispatcher.BeginInvoke(Go);
        };
        _start.Show();
    }

    /// <summary>The first start, while it is open. The main window comes after it.</summary>
    private StartWindow? _start;

    private void Go()
    {
        ShowWindow();
        _window!.BringBackLinks();
        // On Windows setup does this. The others have no setup.
        if (!OperatingSystem.IsWindows() && !TerminalCommand.IsOn)
            TerminalCommand.SetUnlessOff(AppFolders.Data);
        var links = string.Join('\n', _arguments);
        if (links.Length > 0)
            _window!.AddText(links, typed: false);
        _host!.Helpers.GoOn();
        _host.Queue.Pump();
        // When everything is there and quiet.
        Dispatcher.BeginInvoke(DispatcherPriority.ApplicationIdle, async () =>
        {
            await Task.Delay(3000);
            _host.Pictures.CleanUp();
            if (NewsWindow.IsDue(_host.Settings, Updates.Version))
                await ShowNewsAsync();
            if (_host.Settings.CheckForUpdates && _window is not null)
                await _window.LookForUpdateAsync();
            await Task.Run(() => _host.RefreshHelpersAsync());
            // Not all apps at the moment they start, and then every half hour a look at what is due.
            await Task.Delay(TimeSpan.FromMinutes(1));
            while (!_quitting)
            {
                if (_host.Following.All.Count > 0) await Task.Run(() => _host.LookAtFollowedAsync(all: false));
                await Task.Delay(TimeSpan.FromMinutes(30));
            }
        });
    }

    private async Task ShowNewsAsync()
    {
        try
        {
            var news = await News.LoadAsync(Updates.Version);
            _host!.Settings.Change(s => s.LastNewsSeen = Updates.Version);
            if (news.Count > 0)
                new NewsWindow(news, _host.Settings).Show();
        }
        // It comes at the next start then.
        catch (Exception e) { Log.Write("INFO", "news", "Could not be had.", e); }
    }

    private void ShowWindow()
    {
        if (_start is not null)
        {
            _start.Activate();
            return;
        }
        if (_window is null)
        {
            _window = new MainWindow(_host!);
            _window.Closing += (_, e) =>
            {
                if (_quitting || !_host!.Settings.KeepRunning || !_host.Queue.IsBusy && !_window.IsLooking)
                    return;
                e.Cancel = true;
                _window.Hide();
                _tray ??= new TrayIcon
                {
                    Show = ShowWindow, Quit = Quit, CanPause = () => _host.Queue.CanPauseAll,
                    Pause = () => { if (_host.Queue.CanPauseAll == true) _host.Queue.PauseAll(); else _host.Queue.ResumeAll(); },
                };
                if (_host.Queue.Jobs.FirstOrDefault(j => j is { Live: true, Stopped: false, State: JobState.Running }) is { } live) DoneToast.TellRecording(_host, live, ShowWindow);
            };
            _window.Looked += QuitWhenOver;
            _window.Closed += (_, _) =>
            {
                _window = null;
                if (!_quitting)
                    Quit();
            };
            MainWindow = _window;
        }

        _tray?.Dispose();
        _tray = null;
        _window.ComeToFront();
    }

    private void QueueChanged()
    {
        bool runs = _host!.Queue.Jobs.Any(j => j.State == JobState.Running);
        if (runs)
            _awake ??= AppSystem.KeepAwake();
        else
        {
            _awake?.Dispose();
            _awake = null;
        }
    }

    private async void JobEnded(Job job)
    {
        if (_quitting || job.Failure == OddDownloader.Engine.YtDlp.FailureKind.Stopped)
            return;
        Sounds.Ended(job);
        bool hidden = _window is not { IsVisible: true };
        if (_host!.Settings.TellWhenDone && (hidden || _window is { IsActive: false }))
            DoneToast.Tell(_host, job, ShowWindow);
        QuitWhenOver();
    }

    private async void QuitWhenOver()
    {
        if (_quitting || _tray is null || _host!.Queue.IsBusy)
            return;
        // Nobody sees it, and there is nothing left to do. The message can still be clicked for a while.
        await Task.Delay(TimeSpan.FromSeconds(12));
        if (_window is { IsVisible: false, IsLooking: false } && !_host.Queue.IsBusy && _host.Queue.Jobs.All(j => j.State != JobState.Paused))
            Quit();
    }

    

    private async void Quit()
    {
        if (_quitting)
            return;
        _quitting = true;
        _tray?.Dispose();
        _window?.Hide();
        if (_host is not null)
            await _host.Queue.CloseAsync();
        _awake?.Dispose();
        _host?.Dispose();
        Sounds.Close();
        Shutdown();
    }
}
