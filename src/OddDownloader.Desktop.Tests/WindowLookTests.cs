using OddDownloader.Looks;
using System.Windows;
using Xunit;

namespace OddDownloader.Desktop.Tests;

/// <summary>Every window opens in the look of both systems, dark and light.</summary>
public class WindowLookTests
{
    public static TheoryData<string, bool, bool> All()
    {
        var all = new TheoryData<string, bool, bool>();
        foreach (var name in Scenes.Names)
            foreach (var mac in (bool[])[true, false])
                foreach (var dark in (bool[])[true, false])
                    if (Scenes.IsWanted($"{(mac ? "mac" : "linux")}-{(dark ? "dark" : "light")}-{name}")) all.Add(name, mac, dark);
        return all;
    }

    [Theory]
    [MemberData(nameof(All))]
    public void Opens(string name, bool mac, bool dark) => AppThread.Run(() =>
    {
        AppThread.UseLook(mac, dark);
        using var scenes = new Scenes(AppThread.DataFolder, Path.Combine(AppContext.BaseDirectory, "Pictures"));
        var window = scenes.Open(name, Wait);
        Wait();
        AppThread.PutSidebarToTheEdges(window);
        Scenes.ShowTheirFolder(window);
        AppThread.Settle();
        AppThread.Save(window, $"{(mac ? "mac" : "linux")}-{(dark ? "dark" : "light")}-{name}");
        Assert.True(window.IsVisible);
        Assert.InRange(window.ActualWidth, 40, 1920);
        window.Close();
        AppThread.Settle();
    });

    /// <summary>It comes in, stays about four seconds and goes, all by itself.</summary>
    [Fact]
    public void AMessageComesAndGoes() => AppThread.Run(() =>
    {
        AppThread.UseLook(mac: false, dark: true);
        OddSnap.Toolkit.Desktop.Current = System.Reflection.DispatchProxy.Create<OddSnap.Toolkit.IDesktop, Moving>();
        try
        {
            MessageComesAndGoes();
        }
        finally
        {
            OddSnap.Toolkit.Desktop.Current = AppThread.Quiet;
        }
    });

    /// <summary>Everything else is tested without animations.</summary>
    public class Moving : System.Reflection.DispatchProxy
    {
        protected override object? Invoke(System.Reflection.MethodInfo? method, object?[]? args) =>
            method!.Name == "get_ReducesMotion" ? false : method.Invoke(AppThread.Quiet, args);
    }

    private static void MessageComesAndGoes()
    {
        using var scenes = new Scenes(AppThread.DataFolder, Path.Combine(AppContext.BaseDirectory, "Pictures"));
        var watch = System.Diagnostics.Stopwatch.StartNew();
        var window = scenes.Open("Toast", () => { });
        var seen = new List<(double Time, double Top, double Opacity)>();
        var closed = false;
        window.Closed += (_, _) => closed = true;
        while (!closed && watch.Elapsed.TotalSeconds < 15)
        {
            // Timers only run inside of a frame.
            var turn = new Avalonia.Threading.DispatcherFrame();
            using (new Timer(_ => Avalonia.Threading.Dispatcher.UIThread.Post(() => turn.Continue = false), null, 10, Timeout.Infinite))
                Avalonia.Threading.Dispatcher.UIThread.PushFrame(turn);
            AppThread.Settle();
            if (!closed) seen.Add((watch.Elapsed.TotalSeconds, window.Top, window.Opacity));
        }
        var stayed = watch.Elapsed.TotalSeconds;
        var said = $"{stayed:0.00} s, " + string.Join(" ", seen.Where(s => s.Opacity < 1).Select(s => $"{s.Time:0.00}:{s.Top:0}/{s.Opacity:0.00}"));
        TestContext.Current.SendDiagnosticMessage(said);
        if (Environment.GetEnvironmentVariable("ODDDOWNLOADER_TEST_PICTURES") is { Length: > 0 } folder)
            File.WriteAllText(Path.Combine(Directory.CreateDirectory(folder).FullName, "message.txt"), said);
        Assert.True(closed);
        // Only the ends: a slow computer leaves out what is between them.
        var there = seen.First(s => s.Opacity == 1);
        Assert.InRange(stayed - there.Time, 3, 9);
        Assert.True(seen[0].Opacity < 1);
        Assert.True(seen[^1].Opacity < 1);
        Assert.NotEqual(there.Top, seen[^1].Top);
    }

    /// <summary>The answer is there at once here, as it is for a link that was pasted a moment before.</summary>
    [Fact]
    public void ACardGoesWhenItsVideoIsInTheList() => AppThread.Run(() =>
    {
        AppThread.UseLook(mac: true, dark: true);
        using var scenes = new Scenes(AppThread.DataFolder, Path.Combine(AppContext.BaseDirectory, "Pictures"));
        var window = (OddDownloader.UI.MainWindow)scenes.Open("Empty", Wait);
        window.AddText(Scenes.Elephants, typed: false);
        Wait();
        Assert.Single(scenes.Host.Queue.Jobs);
        Assert.Empty(Scenes.Find<OddDownloader.UI.LinkCard>(window));
        window.AddText(string.Join('\n', Enumerable.Range(1, 9).Select(n => "https://videos.example/" + n)), typed: false);
        Wait();
        Assert.Empty(Scenes.Find<OddDownloader.UI.LinkCard>(window));
        window.Close();
        AppThread.Settle();
    });

    /// <summary>Who closes the window too early finds the link again, with what was chosen for it.</summary>
    [Fact]
    public void ALinkIsNotLostWhenTheWindowCloses() => AppThread.Run(() =>
    {
        AppThread.UseLook(mac: true, dark: true);
        using var scenes = new Scenes(AppThread.DataFolder, Path.Combine(AppContext.BaseDirectory, "Pictures"));
        scenes.Slow = new();
        var window = (OddDownloader.UI.MainWindow)scenes.Open("Empty", Wait);
        window.BringBackLinks();
        scenes.Host.Settings.Change(s => s.AudioOnly = true);
        window.AddText(Scenes.Elephants, typed: false);
        // The same one again is not a second one, but another kind of file is.
        window.AddText(Scenes.Elephants, typed: false);
        scenes.Host.Settings.Change(s => s.Audio = OddDownloader.Engine.Media.AudioKind.Flac);
        window.AddText(Scenes.Elephants, typed: false);
        window.AddText(string.Join('\n', Enumerable.Range(1, 9).Select(n => "https://videos.example/" + n)), typed: false);
        Wait();
        Assert.True(window.IsLooking);
        Assert.Empty(scenes.Host.Queue.Jobs);
        window.Close();
        Wait();
        Assert.Equal(11, scenes.Host.OpenLinks.Load().Count);

        // What the page says by then is for other links.
        scenes.Host.Settings.Change(s => s.AudioOnly = false);
        window = new OddDownloader.UI.MainWindow(scenes.Host) { ShowActivated = false };
        window.Show();
        window.BringBackLinks();
        scenes.Slow.SetResult();
        for (var i = 0; i < 20 && window.IsLooking; i++) Wait();
        Wait();
        Assert.Equal(11, scenes.Host.Queue.Jobs.Count);
        Assert.All(scenes.Host.Queue.Jobs, j => Assert.True(j.Choice.AudioOnly));
        Assert.Contains(scenes.Host.Queue.Jobs, j => j.Choice.Audio == OddDownloader.Engine.Media.AudioKind.Mp3);
        Assert.Empty(scenes.Host.OpenLinks.Load());

        // Neither are those that were only typed.
        Scenes.Find<Wpf.Ui.Controls.TextBox>(window).Single(b => System.Windows.Automation.AutomationProperties.GetName(b) == "Links").Text = "https://videos.example/typed\nhalf a wor";
        Assert.True(Assert.Single(scenes.Host.OpenLinks.Load()).Draft);
        window.Close();
        Wait();
        window = new OddDownloader.UI.MainWindow(scenes.Host) { ShowActivated = false };
        window.Show();
        window.BringBackLinks();
        var many = Scenes.Find<Wpf.Ui.Controls.TextBox>(window).Single(b => System.Windows.Automation.AutomationProperties.GetName(b) == "Links");
        Assert.Equal("https://videos.example/typed", many.Text.Trim());
        many.Text = "";
        Assert.Empty(scenes.Host.OpenLinks.Load());

        // One that did not work stays until somebody takes it away.
        window.AddText(Scenes.Gone, typed: false);
        Wait();
        Assert.Equal(OddDownloader.Engine.YtDlp.FailureKind.Removed, Assert.Single(scenes.Host.OpenLinks.Load()).Problem?.Kind);
        window.Close();
        AppThread.Settle();
    });

    /// <summary>The question on the button is about what was found. With other words, or none, it is taken back.</summary>
    [Fact]
    public void ClearTakesOnlyWhatItAskedAbout() => AppThread.Run(() =>
    {
        AppThread.UseLook(mac: false, dark: true);
        using var scenes = new Scenes(AppThread.DataFolder, Path.Combine(AppContext.BaseDirectory, "Pictures"));
        var window = (OddDownloader.UI.MainWindow)scenes.Open("Downloads", Wait);
        var search = (System.Windows.Controls.TextBox)window.FindName("SearchBox");
        int Done() => scenes.Host.Queue.Jobs.Count(j => j.State == OddDownloader.Engine.Queue.JobState.Done);
        var clear = Scenes.Find<Wpf.Ui.Controls.Button>(window).Single(b => b.Content as string == "Clear the list");
        var before = Done();
        Assert.True(before > 0);
        search.Text = "llama drama";
        Wait();
        Scenes.Press(clear);
        Assert.Equal("Clear these 1?", clear.Content);
        search.Text = "";
        Wait();
        Assert.Equal("Clear the list", clear.Content);
        // A double click only asks.
        Scenes.Press(clear);
        Scenes.Press(clear);
        Wait();
        Assert.Equal(before, Done());

        search.Text = "llama drama";
        Wait();
        Scenes.Press(clear);
        Thread.Sleep(OddDownloader.UI.Parts.DoubleClick + 50);
        Scenes.Press(clear);
        Wait();
        Assert.Equal(before - 1, Done());
        Assert.Equal("No downloads match your search", Scenes.Find<System.Windows.Controls.TextBlock>(window).Single(t => t.IsVisible && t.Text.StartsWith("No downloads", StringComparison.Ordinal)).Text);
        window.Close();
        AppThread.Settle();
    });

    /// <summary>A list that is followed is on its page of the settings at once, and can be stopped there.</summary>
    [Fact]
    public void AFollowedListIsOnThePageAtOnce() => AppThread.Run(() =>
    {
        AppThread.UseLook(mac: false, dark: true);
        using var scenes = new Scenes(AppThread.DataFolder, Path.Combine(AppContext.BaseDirectory, "Pictures"));
        var window = (OddDownloader.UI.MainWindow)scenes.Open("Downloading", Wait);
        bool Offered() => Scenes.Find<Wpf.Ui.Controls.Button>(window).Single(b => b.Content as string == "Look now").IsEnabled;
        Assert.False(Offered());
        var list = scenes.Host.Fetcher.LookUpAsync(Scenes.Films, true, scenes.Host.Queue.Options, CancellationToken.None).GetAwaiter().GetResult();
        scenes.Host.Following.Add(list, new(), scenes.Host.Settings.RealFolder);
        Wait();
        Assert.True(Offered());
        scenes.Host.Following.Remove(scenes.Host.Following.All[0].Id);
        Wait();
        Assert.False(Offered());
        window.Close();
        AppThread.Settle();
    });

    /// <summary>What is looked up comes from another thread.</summary>
    private static void Wait()
    {
        for (int i = 0; i < 12; i++)
        {
            AppThread.Settle();
            Thread.Sleep(20);
        }
    }
}
