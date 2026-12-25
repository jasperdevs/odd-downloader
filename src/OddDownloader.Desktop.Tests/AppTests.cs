using System.Text.Json;
using System.Text.RegularExpressions;
using OddDownloader.Engine.Media;
using OddDownloader.Services;
using OddDownloader.UI;
using Xunit;

namespace OddDownloader.Desktop.Tests;

/// <summary>What the app does behind its windows. Runs on every system.</summary>
public partial class AppTests
{
    private static string Fresh() => Directory.CreateDirectory(Path.Combine(AppThread.DataFolder, Guid.NewGuid().ToString("N"))).FullName;

    [Fact]
    public void SettingsComeBack()
    {
        var folder = Fresh();
        var settings = Preferences.Load(folder);
        Assert.True(settings.IsNewHere);
        settings.Change(s => (s.AtOnce, s.Audio, s.SignInBrowser, s.SpeedLimit) = (99, AudioKind.M4a, "firefox", -5));
        var again = Preferences.Load(folder);
        Assert.False(again.IsNewHere);
        Assert.Equal((10, AudioKind.M4a, "firefox", null), (again.AtOnce, again.Audio, again.SignInBrowser, again.SpeedLimit));
    }

    /// <summary>Once, for somebody who is new here. Not after an update, and still the next time when a link came first.</summary>
    [Fact]
    public void OnlyNewPeopleAreWelcomed()
    {
        var folder = Fresh();
        var settings = Preferences.Load(folder);
        Assert.False(settings.Welcomed);
        settings.Change(s => s.AtOnce = 3);
        Assert.False(Preferences.Load(folder).Welcomed);
        settings.Change(s => s.Welcomed = true);
        Assert.True(Preferences.Load(folder).Welcomed);
        File.WriteAllText(Path.Combine(folder, "settings.json"), "{}");
        Assert.True(Preferences.Load(folder).Welcomed);
    }

    /// <summary>A web that says nothing until it is let go, and then breaks off.</summary>
    private sealed class SilentWeb : OddDownloader.Engine.Tools.IWeb
    {
        public int Asked;
        public TaskCompletionSource Breaks { get; } = new(TaskCreationOptions.RunContinuationsAsynchronously);
        private async Task<T> Wait<T>(CancellationToken stop)
        {
            Interlocked.Increment(ref Asked);
            await Breaks.Task.WaitAsync(stop);
            throw new HttpRequestException("No network");
        }
        public Task<string> RedirectAsync(string address, CancellationToken stop) => Wait<string>(stop);
        public Task<byte[]> BytesAsync(string address, CancellationToken stop) => Wait<byte[]>(stop);
        public Task SaveAsync(string address, string path, Action<long, long?>? progress, CancellationToken stop) => Wait<bool>(stop);
    }

    [Fact]
    public async Task NothingIsLoadedBeforeSomebodySaysYes()
    {
        static async Task Until(Func<bool> so) { for (var i = 0; i < 400 && !so(); i++) await Task.Delay(10); Assert.True(so()); }
        var folder = Fresh();
        var web = new SilentWeb();
        using var host = new Downloader(folder, Preferences.Load(folder), web, new OddDownloader.Tests.FakeRunner((_, _, _, _) => throw new InvalidOperationException()));
        var stop = TestContext.Current.CancellationToken;
        host.Helpers.GoOn();
        var link = host.Fetcher.LookUpAsync("https://videos.example/one", false, host.Queue.Options, stop);
        await Until(() => host.Helpers.IsAsking);
        await Task.Delay(100, stop);
        Assert.Equal(0, web.Asked);
        Assert.False(link.IsCompleted);

        host.Helpers.Get();
        await Until(() => web.Asked == 1);
        Assert.True(host.Helpers.IsGetting);
        Assert.False(host.Helpers.IsAsking);
        Assert.True(Preferences.Load(folder).GetHelpers);

        // Canceled: the link waits for the next yes.
        host.Helpers.Cancel();
        await Until(() => host.Helpers.IsAsking);
        Assert.False(host.Helpers.DidNotWork);
        Assert.False(link.IsCompleted);
        Assert.False(Preferences.Load(folder).GetHelpers);

        // Without a connection the link says so, instead of waiting for ever.
        host.Helpers.Get();
        await Until(() => web.Asked == 2);
        web.Breaks.SetResult();
        Assert.IsNotType<TimeoutException>(await Assert.ThrowsAnyAsync<Exception>(() => link.WaitAsync(TimeSpan.FromSeconds(20), stop)));
        await Until(() => host.Helpers.DidNotWork);
        Assert.False(host.Helpers.IsAsking);
    }

    [Fact]
    public async Task ALinkHearsOfItHoweverQuicklyTheHelpersDidNotWork()
    {
        var stop = TestContext.Current.CancellationToken;
        for (var round = 0; round < 40; round++)
        {
            var folder = Fresh();
            var web = new SilentWeb();
            web.Breaks.SetResult();
            using var host = new Downloader(folder, Preferences.Load(folder), web, new OddDownloader.Tests.FakeRunner((_, _, _, _) => throw new InvalidOperationException()));
            var links = Enumerable.Range(0, 8).Select(i => host.Fetcher.LookUpAsync($"https://videos.example/{i}", false, host.Queue.Options, stop)).ToList();
            for (var i = 0; i < 400 && !host.Helpers.IsAsking; i++) await Task.Delay(5, stop);
            host.Helpers.Get();
            foreach (var link in links)
                Assert.IsNotType<TimeoutException>(await Assert.ThrowsAnyAsync<Exception>(() => link.WaitAsync(TimeSpan.FromSeconds(5), stop)));
        }
    }

    [Fact]
    public void TheCommandIsAScriptThatCanBeTakenAway()
    {
        var (program, folder, profile) = (TerminalCommand.Program, TerminalCommand.Folder, TerminalCommand.Profile);
        try
        {
            var own = Path.Combine(Fresh(), "bin");
            (TerminalCommand.Program, TerminalCommand.Folder, TerminalCommand.Profile) = ("/home/a b/Odd's.AppImage", own, Path.Combine(Fresh(), ".zprofile"));
            TerminalCommand.Set(true);
            Assert.True(TerminalCommand.IsOn);
            Assert.EndsWith("exec '/home/a b/Odd'\\''s.AppImage' cli \"$@\"\n", File.ReadAllText(Path.Combine(own, "odddownloader")));

            // The line in the profile comes once, and only it goes again.
            File.WriteAllText(TerminalCommand.Profile, "export EDITOR=vi");
            TerminalCommand.AddToProfile();
            TerminalCommand.AddToProfile();
            Assert.Equal(2, File.ReadAllLines(TerminalCommand.Profile).Length);
            TerminalCommand.Set(false);
            Assert.Empty(Directory.GetFiles(own));
            Assert.Equal("export EDITOR=vi\n", File.ReadAllText(TerminalCommand.Profile));

            // Somebody else's program with this name stays.
            File.WriteAllText(Path.Combine(own, "odddownloader"), "#!/bin/sh\necho mine\n");
            Assert.Throws<IOException>(() => TerminalCommand.Set(true));
            TerminalCommand.Set(false);
            Assert.Contains("mine", File.ReadAllText(Path.Combine(own, "odddownloader")));
        }
        finally { (TerminalCommand.Program, TerminalCommand.Folder, TerminalCommand.Profile) = (program, folder, profile); }
    }

    [Fact]
    public void WhoTurnedTheCommandOffKeepsItOff()
    {
        var (program, folder) = (TerminalCommand.Program, TerminalCommand.Folder);
        try
        {
            var (data, own) = (Fresh(), Path.Combine(Fresh(), "bin"));
            (TerminalCommand.Program, TerminalCommand.Folder) = ("/app", own);
            Preferences.Load(data).Change(s => s.Terminal = false);
            TerminalCommand.SetUnlessOff(data);
            Assert.False(TerminalCommand.IsOn);
            TerminalCommand.SetUnlessOff(Fresh());
            Assert.True(TerminalCommand.IsOn);
        }
        finally { (TerminalCommand.Program, TerminalCommand.Folder) = (program, folder); }
    }

    [Theory]
    [InlineData("")]
    [InlineData("{")]
    [InlineData("null")]
    [InlineData("""{"atOnce":"many"}""")]
    [InlineData("""{"folder":"not/a/full/path","signInBrowser":"--exec","uiScale":1e300,"audio":"Mp3","subtitleLanguages":null}""")]
    public void ABrokenFileOfSettingsDoesNotStopTheApp(string content)
    {
        var folder = Fresh();
        File.WriteAllText(Path.Combine(folder, "settings.json"), content);
        var settings = Preferences.Load(folder);
        Assert.Null(settings.SignInBrowser);
        Assert.Equal("", settings.Folder);
        Assert.InRange(settings.UiScale, 0.8, 1.4);
        Assert.NotEmpty(settings.ToOptions().SubtitleLanguages);
    }

    [Theory]
    [InlineData("en, de;pt-BR", "en|de|pt-BR")]
    [InlineData("--exec=x, ../a, en", "en")]
    [InlineData("", "en")]
    public void OnlyLanguagesAreLanguages(string text, string expected) => Assert.Equal(expected, string.Join('|', Preferences.Languages(text)));

    [Fact]
    public void NewsAreReadFromARelease()
    {
        var news = News.Read("Hello\n\n## What's new\n\n### Fixed\n\n- **Long titles:** they [work](https://a.example).\n\n## Downloads\n\n- a.exe");
        Assert.Equal(2, news.Count);
        Assert.Equal(("Fixed", true), (news[0].Text, news[0].IsHeading));
        Assert.Equal(("Long titles:", "they work."), (news[1].Label, news[1].Text));
        Assert.Empty(News.Read("Nothing"));
    }

    [Theory]
    [InlineData("https://i.ytimg.com/vi_webp/abc/maxresdefault.webp", "https://i.ytimg.com/vi/abc/maxresdefault.jpg")]
    [InlineData("https://a.example/x.webp", "https://a.example/x.webp")]
    public void PicturesAreAskedForInAFormThatShows(string from, string to) => Assert.Equal(to, Pictures.AsJpeg(from));

    /// <summary>A sign that the font of the other systems does not have would be an empty box.</summary>
    [Fact]
    public void EveryIconIsInTheFont()
    {
        var root = Root();
        var known = Hex().Matches(File.ReadAllText(Path.Combine(root, "external/odd-snap/src/OddSnap.Toolkit/Fonts/build-icons.py"))).Select(m => m.Groups[1].Value).ToHashSet();
        var used = Directory.GetFiles(Path.Combine(root, "src/OddDownloader/UI")).SelectMany(f => Icon().Matches(File.ReadAllText(f))).Select(m => m.Groups[1].Value).Distinct().ToList();
        Assert.True(used.Count > 20);
        Assert.Empty(used.Where(icon => !known.Contains(icon)));
    }

    /// <summary>A translation keeps the places for numbers and names.</summary>
    [Fact]
    public void TranslationsFit()
    {
        foreach (var file in Directory.GetFiles(Path.Combine(Root(), "src/OddDownloader/Localization"), "*.json"))
            foreach (var (from, to) in JsonSerializer.Deserialize<Dictionary<string, string>>(File.ReadAllText(file))!)
                Assert.Equal(Places().Matches(from).Select(m => m.Value).Order(), Places().Matches(to).Select(m => m.Value).Order());
    }

    private static string Root()
    {
        var folder = AppContext.BaseDirectory;
        while (!File.Exists(Path.Combine(folder, "Directory.Build.props")))
            folder = Path.GetDirectoryName(folder.TrimEnd(Path.DirectorySeparatorChar))!;
        return folder;
    }

    [GeneratedRegex("0x([0-9A-F]{4})")] private static partial Regex Hex();
    [GeneratedRegex(@"(?:\\u|&#x)([EF][0-9A-F]{3})")] private static partial Regex Icon();
    [GeneratedRegex(@"\{\d\}")] private static partial Regex Places();
}
