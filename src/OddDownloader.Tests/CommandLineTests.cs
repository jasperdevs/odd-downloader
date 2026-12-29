using System.Runtime.CompilerServices;
using System.Text;
using System.Text.Json;
using Odd.Commands;
using OddDownloader.Cli;
using OddDownloader.Engine;
using OddDownloader.Engine.Media;
using OddDownloader.Engine.Queue;
using OddDownloader.Engine.YtDlp;
using OddDownloader.Services;

namespace OddDownloader.Tests;

/// <summary>Every command as somebody types it, with a yt-dlp that is played. One after the other, because they share a folder.</summary>
[CollectionDefinition(nameof(CommandLineTests), DisableParallelization = true)]
public sealed class OneByOne;

[Collection(nameof(CommandLineTests))]
public sealed class CommandLineTests : IDisposable
{
    private const string Film = "https://a.example/film", List = "https://a.example/list", Gone = "https://a.example/gone";
    private readonly string _out = Directory.CreateTempSubdirectory("odddownloader-test-").FullName;
    private IReadOnlyList<string> _args = [];

    /// <summary>Before anything asks where the data is: never that of whoever runs the tests.</summary>
    [ModuleInitializer]
    internal static void UseAFolderOfItsOwn() => Environment.SetEnvironmentVariable("ODDDOWNLOADER_DATA", Directory.CreateTempSubdirectory("odddownloader-data-").FullName);

    public CommandLineTests()
    {
        Assert.StartsWith("odddownloader-data-", Path.GetFileName(AppFolders.Data));
        foreach (var entry in Directory.GetDirectories(AppFolders.Data)) Directory.Delete(entry, true);
        foreach (var entry in Directory.GetFiles(AppFolders.Data)) File.Delete(entry);
        var end = OperatingSystem.IsWindows() ? ".exe" : "";
        foreach (var (tool, version, file) in new[] { ("ytdlp", "2026.12.12", OperatingSystem.IsWindows() ? "yt-dlp.exe" : OperatingSystem.IsMacOS() ? "yt-dlp_macos" : "yt-dlp_linux"), ("ffmpeg", "8.0.1", "ffmpeg" + end), ("deno", "2.6.1", "deno" + end) })
        {
            var folder = Directory.CreateDirectory(Path.Combine(AppFolders.Tools, tool, version)).FullName;
            File.WriteAllText(Path.Combine(folder, file), "");
            File.WriteAllText(Path.Combine(AppFolders.Tools, tool, "state.json"), JsonSerializer.Serialize(new { current = version, proven = true }));
        }
        Getting.Played = (new FakeWeb(), new FakeRunner(AnswerAsync));
        Preferences.Load(AppFolders.Data).Change(s => s.Folder = _out);
    }

    public void Dispose()
    {
        Getting.Played = null;
        Directory.Delete(_out, recursive: true);
    }

    private static string Json(string link) => link == List
        ? """{"_type":"playlist","id":"l","title":"Films","extractor_key":"T","webpage_url":"https://a.example/list","entries":[{"_type":"url","ie_key":"T","id":"1","url":"https://a.example/1","title":"One"},{"_type":"url","ie_key":"T","id":"2","url":"https://a.example/2","title":"Two"},{"_type":"url","ie_key":"T","id":"3","url":"https://a.example/3","title":"Three"}]}"""
        : $$"""{"_type":"video","id":"{{link[^1]}}","title":"Film {{link[(link.LastIndexOf('/') + 1)..]}}","duration":60,"extractor_key":"T","webpage_url":"{{link}}","chapters":[{"title":"End","start_time":50,"end_time":60}],"formats":[{"format_id":"1","ext":"mp4","height":720,"width":1280,"vcodec":"avc1.64","acodec":"mp4a.40.2","filesize":1000,"protocol":"https"}]}""";

    private async Task<RunResult> AnswerAsync(string program, IReadOnlyList<string> args, Action<string>? say, CancellationToken stop)
    {
        // It gets the link, or what it said about it a moment ago.
        var link = args[^2] == "--load-info-json" ? JsonDocument.Parse(File.ReadAllText(args[^1])).RootElement.GetProperty("webpage_url").GetString()! : args[^1];
        if (link == Gone) return FakeRunner.Bad("ERROR: [T] gone: Video unavailable. This video has been removed by the uploader");
        if (!args.Contains("--paths")) return FakeRunner.Good(Json(link));
        _args = args;
        if (link.EndsWith("slow", StringComparison.Ordinal)) await Task.Delay(Timeout.Infinite, stop);
        var path = Path.Combine(args[args.ToList().IndexOf("--paths") + 1], "00001-0-x" + (args.Contains("mp3") ? ".mp3" : ".mp4"));
        File.WriteAllText(path, "content of " + link);
        say?.Invoke($"ODD-FILE\t{JsonSerializer.Serialize(path)}\t\"T\"\tNA\tNA\tNA\t\"x\"\tNA");
        return FakeRunner.Good();
    }

    /// <summary>In a pipe, or with <paramref name="answers"/> in a terminal.</summary>
    private static async Task<(int Code, string Out, string Error)> Do(string[] typed, string? answers = null, string? input = null, Stream? result = null, CancellationToken stop = default)
    {
        var (output, error) = (new StringWriter { NewLine = "\n" }, new StringWriter { NewLine = "\n" });
        using var terminal = new Terminal(output, error, answers, input is null ? null : new MemoryStream(Encoding.UTF8.GetBytes(input)), result);
        using var limit = CancellationTokenSource.CreateLinkedTokenSource(stop, TestContext.Current.CancellationToken);
        var code = await Runner.RunAsync(typed, terminal, limit.Token).WaitAsync(TimeSpan.FromSeconds(30), TestContext.Current.CancellationToken);
        return (code, output.ToString(), error.ToString());
    }

    private static JsonElement[] Lines(string text) => [.. text.Split('\n', StringSplitOptions.RemoveEmptyEntries).Select(l => JsonDocument.Parse(l).RootElement)];

    [Fact]
    public async Task ALinkIsEnough()
    {
        var file = Path.Combine(_out, "Film film.mp4");
        Assert.Equal((0, file + "\n", ""), await Do([Film]));
        // The second time it is there, and in another folder it is not.
        Assert.Equal((0, file + "\n", "Already there:\n"), await Do(["get", Film]));
        Assert.Equal(Path.Combine(_out, "other", "Film film.mp4") + "\n", (await Do([Film, "-o", Path.Combine(_out, "other")])).Out);
        Assert.Equal(Path.Combine(_out, "Film film (2).mp4") + "\n", (await Do([Film, "--again"])).Out);
        Assert.Empty(Directory.GetDirectories(Path.Combine(AppFolders.Data, "work")));
    }

    [Theory]
    [InlineData("\"not\" is not a link, and no command.", "not", "a", "link")]
    [InlineData("There is no option --exec.", Film, "--exec", "x")]
    [InlineData("--quality can be a height such as 720, or best, not \"big\".", Film, "--quality", "big")]
    [InlineData("--quality is for a video, and this is only the sound.", Film, "--quality", "720", "--audio", "mp3")]
    [InlineData("--audio can be mp3, m4a, opus, flac, wav or original, not \"ogg\".", Film, "--audio", "ogg")]
    [InlineData("--format is for a video, and this is only the sound. Use --audio.", Film, "--format", "mkv", "--audio", "mp3")]
    [InlineData("--format mkv does not make a .webm file.", Film, "--format", "mkv", "-o", "a.webm")]
    [InlineData("--audio-quality is for --audio mp3, m4a, or opus.", Film, "--audio", "flac", "--audio-quality", "192")]
    [InlineData("--at needs a time of the day such as 23:30, not \"25:00\".", Film, "--at", "25:00")]
    [InlineData("--audio-language needs a short code such as es, not \"!!\".", Film, "--audio-language", "!!")]
    [InlineData("--only-subtitles is for the whole video", Film, "--only-subtitles", "--audio", "mp3")]
    [InlineData("--names: There is no {artist}.", Film, "--names", "{artist}")]
    [InlineData("There are no presets yet.", Film, "--preset", "Podcast")]
    [InlineData("There is no preset \"x\".", "presets", "x")]
    [InlineData("--to is missing: mp4,", "convert", "a.mkv")]
    [InlineData("--audio-quality is for mp3, m4a, and opus.", "convert", "a.mkv", "--to", "wav", "--audio-quality", "128")]
    [InlineData("--audio m4a does not make a .mp3 file.", Film, "--audio", "m4a", "-o", "a.mp3")]
    [InlineData("A file can end in .mp4, .mkv, .webm, .mp3, .m4a, .opus, .flac, or .wav, not in .avi.", Film, "-o", "a.avi")]
    [InlineData("--to has to be later than --from.", Film, "--from", "2:00", "--to", "1:00")]
    [InlineData("--from needs a time such as 1:20, not \"early\".", Film, "--from", "early")]
    [InlineData("Use either times or chapters, not both.", Film, "--from", "0:01", "--chapter", "End")]
    [InlineData("\"5-2\" is not a list of numbers such as 1-5,8.", Film, "--items", "5-2")]
    [InlineData("--sign-in can be brave,", Film, "--sign-in", "netscape")]
    [InlineData("--at-once needs a number from 1 to 10, not \"99\".", Film, "--at-once", "99")]
    [InlineData("--exec can't be passed on to yt-dlp.", Film, "--", "--exec", "calc")]
    [InlineData("--cookies can't be passed on to yt-dlp.", Film, "--", "--cookies=a.txt")]
    [InlineData("--proxy can't be passed on to yt-dlp.", Film, "--", "--sponsorblock-remove", "sponsor", "--proxy", "x")]
    [InlineData("--format needs something after it.", Film, "--", "-f")]
    [InlineData("One name is for one video, and these are 2 links. Use a folder.", Film, "https://a.example/2", "--name", "x")]
    [InlineData("Use either -o - or --json. Both write to the same place.", Film, "-o", "-", "--json")]
    [InlineData("There is no setting \"colour\".", "settings", "colour")]
    [InlineData("at-once can be a number from 1 to 10, not \"many\".", "settings", "at-once", "many")]
    [InlineData("There is no helper \"vlc\". There are yt-dlp, ffmpeg, and deno.", "go-back", "vlc")]
    [InlineData("The list of the window needs a folder, not a file.", "add", Film, "-o", "a.mp4")]
    public async Task AMistakeSaysWhatToChange(string message, params string[] typed)
    {
        var (code, text, error) = await Do(typed);
        Assert.Equal((2, ""), (code, text));
        Assert.StartsWith("odddownloader: " + message, error);
        Assert.Empty(Directory.GetFiles(_out));
    }

    [Fact]
    public async Task OptionsReachYtDlp()
    {
        await Do([Film, "--quality", "720p", "--from", "0:10", "--to", "20", "--speed", "2MB", "--", "-N", "8", "--sponsorblock-remove=sponsor"]);
        var args = string.Join(' ', _args);
        Assert.Contains("res:720", args);
        Assert.Contains("*0:00:10-0:00:20", args);
        Assert.Contains("--limit-rate 2000000", args);
        Assert.Contains("--concurrent-fragments 8 --sponsorblock-remove sponsor --load-info-json ", args);
        await Do([Film, "--again", "--subtitles", "en,de", "--sponsors", "remove", "--format", "mkv"]);
        args = string.Join(' ', _args);
        Assert.Contains("--embed-subs --sub-langs en,en-.*,de,de-.*", args);
        Assert.Contains("--sponsorblock-remove sponsor", args);
        await Do([Film, "--audio", "opus", "--audio-quality", "128"]);
        Assert.Contains("--audio-format opus", string.Join(' ', _args));
        await Do([Film, "--plain", "--chapter", "End"]);
        args = string.Join(' ', _args);
        Assert.DoesNotContain("--embed", args);
        Assert.Contains("^End$", args);
    }

    [Fact]
    public async Task TheEndOfTheNameSaysWhatItIs()
    {
        var song = Path.Combine(_out, "My song.mp3");
        Assert.Equal((0, song + "\n", ""), await Do([Film, "-o", song]));
        Assert.Contains("--audio-format mp3", string.Join(' ', _args));

        // The same again is there. Another one asks first, and in a script changes nothing.
        Assert.Equal((0, song + "\n", "Already there:\n"), await Do([Film, "-o", song]));
        var (code, text, error) = await Do(["https://a.example/2", "-o", song]);
        Assert.Equal((3, "", $"odddownloader: Replace {song}? Add --yes if you want that. Nothing was changed.\n"), (code, text, error));
        Assert.Equal("content of " + Film, File.ReadAllText(song));
        Assert.Equal(3, (await Do(["https://a.example/2", "-o", song], answers: "\n")).Code);
        Assert.Equal((0, song + "\n"), (await Do(["https://a.example/2", "-o", song, "--yes"])) is var (c, t, _) ? (c, t) : default);
        Assert.Equal("content of https://a.example/2", File.ReadAllText(song));
        Assert.Single(Directory.GetFiles(_out));
    }

    [Fact]
    public async Task PipesGiveLinksAndTakeTheFile()
    {
        var (code, text, _) = await Do(["-", "--json"], input: $"{Film}\r\nsome text\n\n{Gone}\nhttps://a.example/2\n");
        Assert.Equal(1, code);
        var rows = Lines(text);
        Assert.Equal(3, rows.Length);
        Assert.Equal("removed", rows.Single(r => r.TryGetProperty("error", out var e) && e.GetString() is not null).GetProperty("error").GetString());
        Assert.All(rows.Where(r => r.TryGetProperty("output", out var o)), r => Assert.True(File.Exists(r.GetProperty("output").GetString())));

        var list = Path.Combine(_out, "links.txt");
        File.WriteAllText(list, Film);
        Assert.Equal(0, (await Do(["--files-from", list, "--quiet"])).Code);
        Assert.Equal(2, (await Do(["-"], input: "nothing")).Code);

        using var result = new MemoryStream();
        Assert.Equal((0, "", ""), await Do([Film, "-o", "-"], result: result));
        Assert.Equal("content of " + Film, Encoding.UTF8.GetString(result.ToArray()));
        Assert.Empty(Directory.GetDirectories(Path.Combine(AppFolders.Data, "work")));
        // Into a terminal it would be noise.
        Assert.Equal(2, (await Do([Film, "-o", "-"], answers: "")).Code);
    }

    [Fact]
    public async Task PlaylistsComeWholeOrInPart()
    {
        var (code, text, _) = await Do([List, "--items", "1,3"]);
        Assert.Equal(0, code);
        Assert.Equal(["1 One.mp4", "3 Three.mp4"], text.Trim().Split('\n').Select(l => Path.GetFileName(l)).Order());
        Assert.Equal("Films", Path.GetFileName(Path.GetDirectoryName(text.Split('\n')[0])));
        Assert.Contains("There is no video 9 in this list. It has 3.", (await Do([List, "--items", "9"])).Error);
        Assert.Contains("There is no chapter \"Start\". There are: End.", (await Do([Film, "--chapter", "Start"])).Error);
    }

    [Fact]
    public async Task ADryRunDownloadsNothing()
    {
        var (code, text, _) = await Do([Film, "--dry-run", "--json"]);
        Assert.Equal((0, "Film film", 1000), (code, Lines(text)[0].GetProperty("title").GetString(), Lines(text)[0].GetProperty("bytes").GetInt32()));
        Assert.StartsWith("Would get: Film film, plays everywhere, about", (await Do([Film, "--dry-run"])).Out);
        Assert.Empty(Directory.GetFiles(_out));
        Assert.Empty(_args);
    }

    [Fact]
    public async Task StoppingLeavesNothingHalfMade()
    {
        using var stop = new CancellationTokenSource();
        var going = Do(["https://a.example/slow"], stop: stop.Token);
        while (_args.Count == 0 && !going.IsCompleted) await Task.Delay(10, TestContext.Current.CancellationToken);
        stop.Cancel();
        Assert.Equal((130, "", "odddownloader: Stopped.\n"), await going);
        Assert.Empty(Directory.GetFiles(_out));
        Assert.Empty(Directory.GetDirectories(Path.Combine(AppFolders.Data, "work")));
    }

    [Fact]
    public async Task InfoShowsWhatThereIs()
    {
        var (code, text, _) = await Do(["info", Film, List, Gone, "--json"]);
        var rows = Lines(text);
        Assert.Equal((1, 3), (code, rows.Length));
        Assert.Equal(720, rows[0].GetProperty("qualities")[0].GetProperty("height").GetInt32());
        Assert.Equal("Two", rows[1].GetProperty("videos")[1].GetProperty("title").GetString());
        Assert.Equal("removed", rows[2].GetProperty("error").GetString());
        Assert.Contains("720p", (await Do(["info", Film])).Out);
    }

    [Fact]
    public async Task TheListOfTheWindowCanBeChangedWithoutIt()
    {
        Assert.Contains("The list is empty.", (await Do(["queue"])).Error);
        Assert.Equal(0, (await Do(["add", List, "--audio", "mp3"])).Code);
        Assert.Contains("--again adds it anyway", (await Do(["add", List, "--audio", "mp3"])).Error);
        var rows = Lines((await Do(["queue", "--json"])).Out);
        Assert.Equal(["waiting", "waiting", "waiting"], rows.Select(r => r.GetProperty("state").GetString()));

        Assert.Contains("paused    Two", (await Do(["pause", "2"])).Out);
        Assert.Contains("  1  waiting   Three", (await Do(["first", "3"])).Out);
        var (code, _, error) = await Do(["pause", "9", "1"]);
        Assert.Equal((1, "odddownloader: 9: That is not in the list. \"odddownloader queue\" shows it.\n"), (code, error));
        Assert.Equal(2, (await Do(["resume"])).Out.Count(c => c == '\n'));

        Assert.Equal(3, (await Do(["remove", "1"])).Code);
        Assert.Contains("Three", (await Do(["remove", "1", "--dry-run"])).Out);
        Assert.Equal(0, (await Do(["remove", rows[0].GetProperty("id").GetString()!, "3", "--yes"])).Code);
        Assert.Single(Lines((await Do(["queue", "--json"])).Out));
        Assert.Contains("nothing to change", (await Do(["clear"])).Error);
        // Nothing of that has downloaded anything.
        Assert.Empty(_args);
    }

    [Fact]
    public async Task AnOpenWindowChangesItsListItself()
    {
        var fetcher = new Fetcher(new Engine.Tools.ToolStore(AppFolders.Tools, new Engine.Tools.ToolSources(new FakeWeb()), new FakeWeb(), new FakeRunner(AnswerAsync)), new FakeRunner(AnswerAsync), AppFolders.Data);
        using var window = new DownloadQueue(fetcher, AppFolders.Data, new EngineOptions { Folder = _out }, onlyList: true);
        using var stop = new CancellationTokenSource();
        using (var mutex = new Mutex(false, WindowLine.MutexName))
        {
            var listening = WindowLine.ListenAsync(request => QueueControl.Do(window, request), stop.Token);
            Assert.Equal(0, (await Do(["add", List])).Code);
            Assert.Equal(3, window.Jobs.Count);
            Assert.Equal(0, (await Do(["pause"])).Code);
            Assert.All(window.Jobs, j => Assert.Equal(JobState.Paused, j.State));
            Assert.Equal(3, Lines((await Do(["queue", "--json"])).Out).Length);
            // One right after the other, as a script does it.
            for (var n = 0; n < 200; n++)
            {
                var (code, _, error) = await Do(["queue"]);
                Assert.True(code == 0, $"Number {n}: {error}");
            }
            stop.Cancel();
            await listening;
        }
    }

    [Fact]
    public async Task AnUpdaterThatGoesOnDoesNotHoldUpTheCommand()
    {
        // It says its line, starts something that keeps the output open for 20 seconds, and ends.
        var start = OperatingSystem.IsWindows()
            ? new System.Diagnostics.ProcessStartInfo("cmd.exe", "/d /c \"echo Installed: 0.0.1& echo Installing: 0.1.0& start /b ping -n 21 127.0.0.1\"")
            : new System.Diagnostics.ProcessStartInfo("/bin/sh", ["-c", "echo Installed: 0.0.1; echo Installing: 0.1.0; sleep 20 &"]);
        (start.UseShellExecute, start.CreateNoWindow, start.RedirectStandardOutput, start.RedirectStandardError) = (false, true, true, true);
        using var app = System.Diagnostics.Process.Start(start)!;
        var lines = await TheApp.AnswerAsync(app, TestContext.Current.CancellationToken).WaitAsync(TimeSpan.FromSeconds(10), TestContext.Current.CancellationToken);
        Assert.Equal(["Installed: 0.0.1", "Installing: 0.1.0"], lines);
    }

    [Fact]
    public async Task ForgettingMakesItComeAgain()
    {
        await Do([Film]);
        Assert.Equal((0, "", "Forgotten. The files are still there.\n"), await Do(["forget"]));
        Assert.EndsWith("Film film (2).mp4\n", (await Do([Film])).Out);
    }

    [Fact]
    public async Task EverySettingCanBeReadAndChanged()
    {
        var all = Lines((await Do(["settings", "--json"])).Out);
        Assert.Equal(SettingNames.All.Select(s => s.Name), all.Select(r => r.GetProperty("name").GetString()));
        var folder = Path.Combine(_out, "new");
        var others = new Dictionary<string, string>
        {
            ["folder"] = folder, ["at-once"] = "4", ["speed-limit"] = "2000000", ["subtitle-languages"] = "de,pt-BR", ["sign-in"] = "firefox", ["scale"] = "110",
            ["kind"] = "audio", ["quality"] = "720", ["format"] = "webm", ["audio-quality"] = "192", ["audio-format"] = "flac", ["search-site"] = "soundcloud", ["file-names"] = "{author} - {title}",
            ["sponsor-parts"] = "more", ["sound-language"] = "es", ["yt-dlp-options"] = "-N 8", ["sounds"] = "chime",
        };
        foreach (var setting in SettingNames.All.Where(s => s.Name != SettingNames.Terminal))
        {
            var before = (await Do(["settings", setting.Name])).Out.Trim();
            var wanted = others.GetValueOrDefault(setting.Name) ?? (before == "on" ? "off" : "on");
            Assert.NotEqual(before, wanted);
            Assert.Equal((0, wanted + "\n"), (await Do(["settings", setting.Name, wanted, "--yes"])) is var (code, text, _) ? (code, text) : default);
            Assert.Equal(wanted + "\n", (await Do(["settings", setting.Name])).Out);
        }
        Assert.Equal("off\n", (await Do(["settings", "speed-limit", "off"])).Out);
        // What it means is said before it is on, and in a script nobody would read that.
        await Do(["settings", "sign-in", "off"]);
        var (refused, _, why) = await Do(["settings", "sign-in", "firefox"]);
        Assert.Equal(3, refused);
        Assert.Contains("Some sites close accounts", why);
        Assert.Null(Preferences.Load(AppFolders.Data).SignInBrowser);
    }

    [Fact]
    public async Task TheRestAnswersToo()
    {
        Assert.Equal((0, "yt-dlp  2026.12.12\nFFmpeg  8.0.1\nDeno    2.6.1\n", ""), await Do(["helpers"]));
        Assert.Contains("There is no earlier version", (await Do(["go-back"])).Error);
        Assert.Equal(0, (await Do(["log"])).Code);
        Assert.Matches(@"^odddownloader \d+\.\d+\.\d+\n$", (await Do(["--version"])).Out);
        foreach (var shell in new[] { "powershell", "bash", "zsh", "fish" }) Assert.Contains("audio", (await Do(["completions", shell])).Out);
        foreach (var command in Runner.Commands().Commands)
        {
            var help = (await Do(["help", command.Name])).Out;
            // The example for bash comes from the shared kit, and this name is too long for it.
            if (command.Name != "completions") Assert.All(help.Split('\n'), line => Assert.True(line.Length <= 80, line));
            Assert.Equal(help, (await Do([command.Name, "--help"])).Out);
        }
    }

    [Fact]
    public void ACopiedCommandGetsTheSameAgain()
    {
        var job = new Job { Id = "x", Link = "https://a.example/watch?v=1&t=2", Folder = "/my films", Choice = new DownloadChoice { MaxHeight = 720, Part = new PartChoice { Start = 80, End = 125.5 } }, ListItem = 3 };
        Assert.Equal(["https://a.example/watch?v=1&t=2", "--items", "3", "--quality", "720", "--from", "1:20", "--to", "125.5", "--output", "/my films"], AsCommand.Words(job, "/"));
        Assert.Equal("odddownloader 'https://a.example/watch?v=1&t=2' --items 3 --quality 720 --from 1:20 --to 125.5", AsCommand.Line(job, "/my films"));
        var song = job with { ListItem = null, Choice = new DownloadChoice { AudioOnly = true, Audio = AudioKind.M4a, Part = new PartChoice { Chapters = ["It's over"] } } };
        Assert.Equal(["https://a.example/watch?v=1&t=2", "--audio", "m4a", "--chapter", "It's over"], AsCommand.Words(song, "/my films"));
    }

    [Fact]
    public void TwoAtOnceDoNotShareAFolder()
    {
        string first;
        using (var one = CommandLineRun.Start(_out))
        using (var two = CommandLineRun.Start(_out)) { first = one.Folder; Assert.NotEqual(one.Folder, two.Folder); }
        using var again = CommandLineRun.Start(_out);
        Assert.Equal(first, again.Folder);
    }

    [Theory]
    [InlineData("90", 90d)]
    [InlineData("1:30.5", 90.5)]
    [InlineData("1:02:03", 3723d)]
    [InlineData("1:60", null)]
    [InlineData("-5", null)]
    [InlineData("abc", null)]
    [InlineData("1:2:3:4", null)]
    public void ReadsTimes(string text, double? seconds) => Assert.Equal(seconds, Times.Read(text));
}
