using OddDownloader.Engine.Media;
using OddDownloader.Engine.Queue;
using OddDownloader.Engine.Tools;
using OddDownloader.Engine.YtDlp;
using System.Runtime.InteropServices;
using System.Text.Json;

namespace OddDownloader.Tests;

/// <summary>The whole way of a download, with a yt-dlp that is played by the test.</summary>
public sealed class QueueTests : IDisposable
{
    private readonly string _folder = Directory.CreateTempSubdirectory("odd-downloader-test-").FullName;
    private string Data => Path.Combine(_folder, "data");
    private string Out => Path.Combine(_folder, "out");
    private int _active, _most, _calls;
    private readonly SemaphoreSlim _gate = new(0);

    public void Dispose() { try { Directory.Delete(_folder, recursive: true); } catch (IOException) { } }

    /// <summary>The helpers as if they had been installed long ago.</summary>
    private ToolStore Tools(IProgramRunner runner, bool proven = true, string? previous = null)
    {
        void Put(string tool, string version, string file)
        {
            Directory.CreateDirectory(Path.Combine(Data, "tools", tool, version));
            File.WriteAllText(Path.Combine(Data, "tools", tool, version, file), "");
        }
        Put("ytdlp", "2026.12.12", "yt-dlp_linux"); Put("ffmpeg", "1", "ffmpeg"); Put("deno", "2.0.0", "deno");
        if (previous is not null) Put("ytdlp", previous, "yt-dlp_linux");
        File.WriteAllText(Path.Combine(Data, "tools", "ytdlp", "state.json"), JsonSerializer.Serialize(new { current = "2026.12.12", previous, proven }));
        File.WriteAllText(Path.Combine(Data, "tools", "ffmpeg", "state.json"), """{"current":"1"}""");
        File.WriteAllText(Path.Combine(Data, "tools", "deno", "state.json"), """{"current":"2.0.0"}""");
        var web = new FakeWeb();
        return new ToolStore(Path.Combine(Data, "tools"), new ToolSources(web, OSPlatform.Linux, Architecture.X64, false), web, runner, new QuickClock());
    }

    private DownloadQueue Queue(IProgramRunner runner, int atOnce = 2, ToolStore? tools = null) =>
        new(new Fetcher(tools ?? Tools(runner), runner, Data, new QuickClock()), Data, new EngineOptions { Folder = Out, AtOnce = atOnce }, new QuickClock());

    private static string Work(IReadOnlyList<string> args) => args[args.ToList().IndexOf("--paths") + 1];

    private static RunResult Deliver(IReadOnlyList<string> args, Action<string>? say, string content = "video", string title = "T")
    {
        var path = Path.Combine(Work(args), "00001-0-x.mp4");
        File.WriteAllText(path, content);
        say?.Invoke("ODD-LOAD\tdownloading\t50\t100\tNA\t10\t5\tNA\tNA");
        say?.Invoke($"ODD-FILE\t{JsonSerializer.Serialize(path)}\t{JsonSerializer.Serialize(title)}\tNA\tNA\tNA\t\"x\"\tNA");
        return FakeRunner.Good();
    }

    private static MediaInfo Video(int number = 1) => new() { Id = "v" + number, Site = "Test", Title = "Film " + number, Link = "https://a.example/" + number };

    private static async Task<List<Job>> UntilEnded(DownloadQueue queue, int count, Action start)
    {
        var ended = new List<Job>();
        var done = new TaskCompletionSource();
        queue.Ended += job => { lock (ended) { ended.Add(job); if (ended.Count == count) done.TrySetResult(); } };
        start();
        await done.Task.WaitAsync(TimeSpan.FromSeconds(20), TestContext.Current.CancellationToken);
        return ended;
    }

    private static async Task Until(Func<bool> condition)
    {
        for (var i = 0; i < 1000 && !condition(); i++) await Task.Delay(10, TestContext.Current.CancellationToken);
        Assert.True(condition());
    }

    [Fact]
    public async Task DownloadsRemembersAndCleansUp()
    {
        var queue = Queue(new FakeRunner((_, args, say, _) => Task.FromResult(Deliver(args, say))));
        var job = queue.MakeJob(Video(), new DownloadChoice(), 100);
        Assert.Null(queue.AlreadyThere(job.Key));
        var ended = Assert.Single(await UntilEnded(queue, 1, () => queue.Add([job])));
        Assert.Equal(JobState.Done, ended.State);
        Assert.Equal(Path.Combine(Out, "Film 1.mp4"), Assert.Single(ended.Files));
        Assert.Empty(Directory.GetDirectories(Path.Combine(Data, "work")));
        await queue.CloseAsync();

        var later = Queue(new FakeRunner((_, _, _, _) => throw new InvalidOperationException()));
        Assert.Equal(ended.Files[0], later.AlreadyThere(job.Key));
        Assert.Equal(JobState.Done, Assert.Single(later.Jobs).State);
        File.Delete(ended.Files[0]);
        Assert.Null(later.AlreadyThere(job.Key));
    }

    /// <summary>What the site said is used for the download, once more asked when it is no good, and never with a sign-in.</summary>
    [Theory]
    [InlineData(true, null, "answer")]
    [InlineData(false, null, "answer link")]
    [InlineData(true, "firefox", "link")]
    public async Task ADownloadDoesNotAskTheSiteAgain(bool isGood, string? browser, string expected)
    {
        const string json = """{"id":"v1","title":"Film","extractor_key":"Test","webpage_url":"https://a.example/1","formats":[{"format_id":"1","ext":"mp4","height":720,"vcodec":"avc1","acodec":"mp4a","url":"https://b.example/?until=soon"}]}""";
        var asked = new List<string>();
        var runner = new FakeRunner((_, args, say, _) =>
        {
            if (args.Contains("--dump-single-json")) return Task.FromResult(FakeRunner.Good(json));
            var isAnswer = args[^2] == "--load-info-json";
            asked.Add(isAnswer ? "answer" : "link");
            if (isAnswer) Assert.Equal(json, File.ReadAllText(args[^1]));
            Assert.Equal(!isAnswer, args.Contains("https://a.example/1"));
            return Task.FromResult(isAnswer && !isGood ? FakeRunner.Bad("ERROR: unable to download video data: HTTP Error 403: Forbidden") : Deliver(args, say));
        });
        var fetcher = new Fetcher(Tools(runner), runner, Data, new QuickClock());
        var options = new EngineOptions { Folder = Out, SignInBrowser = browser };
        var queue = new DownloadQueue(fetcher, Data, options, new QuickClock());
        var info = await fetcher.LookUpAsync("https://a.example/1", false, options, TestContext.Current.CancellationToken);
        var ended = Assert.Single(await UntilEnded(queue, 1, () => queue.Add([queue.MakeJob(info, new DownloadChoice(), null)])));
        Assert.Equal((JobState.Done, expected), (ended.State, string.Join(' ', asked)));
        Assert.Empty(Directory.GetFiles(Data, "answer.json", SearchOption.AllDirectories));
    }

    [Fact]
    public void AnswersAreForgottenSoon()
    {
        var clock = new SetClock();
        var answers = new Answers(clock);
        answers.Keep("a", "1"); answers.Keep("a", "2");
        Assert.Equal("2", answers.Find("a"));
        answers.Keep("b", new string('x', 7_999_999));
        Assert.Equal(("2", 7_999_999), (answers.Find("a"), answers.Find("b")!.Length));
        answers.Keep("c", "3");
        Assert.Null(answers.Find("a"));
        answers.Forget("b");
        Assert.Null(answers.Find("b"));
        clock.Now += Answers.Longest + TimeSpan.FromSeconds(1);
        Assert.Null(answers.Find("c"));
    }

    private sealed class SetClock : TimeProvider
    {
        public DateTimeOffset Now = DateTimeOffset.UnixEpoch.AddYears(60);
        public override DateTimeOffset GetUtcNow() => Now;
    }

    [Fact]
    public async Task GoesOnAsLongAsEveryTryComesFurther()
    {
        var queue = Queue(new FakeRunner((_, args, say, _) =>
        {
            if (++_calls == 9) return Task.FromResult(Deliver(args, say));
            say?.Invoke($"ODD-LOAD\tdownloading\t{_calls * 1_000_000}\t9000000\tNA\t10\t5\tNA\tNA");
            return Task.FromResult(FakeRunner.Bad("ERROR: [download] Got error: 300000 bytes read, 1458069 more expected. Giving up after 10 retries"));
        }));
        Assert.Equal(JobState.Done, Assert.Single(await UntilEnded(queue, 1, () => queue.Add([queue.MakeJob(Video(), new DownloadChoice(), null)]))).State);

        _calls = 100;
        var stuck = Queue(new FakeRunner((_, _, _, _) => { _calls++; return Task.FromResult(FakeRunner.Bad("ERROR: [download] Got error: 0 bytes read, 1458069 more expected. Giving up after 10 retries")); }));
        Assert.Equal(JobState.Failed, Assert.Single(await UntilEnded(stuck, 1, () => stuck.Add([stuck.MakeJob(Video(2), new DownloadChoice(), null)]))).State);
        Assert.Equal(104, _calls);
    }

    [Fact]
    public async Task RunsOnlyAsManyAsAllowed()
    {
        var queue = Queue(new FakeRunner(async (_, args, say, stop) =>
        {
            var now = Interlocked.Increment(ref _active);
            lock (_gate) _most = Math.Max(_most, now);
            await Task.Delay(20, stop);
            Interlocked.Decrement(ref _active);
            return Deliver(args, say);
        }), atOnce: 3);
        var ended = await UntilEnded(queue, 12, () => queue.Add(Enumerable.Range(1, 12).Select(i => queue.MakeJob(Video(i), new DownloadChoice(), null))));
        Assert.All(ended, j => Assert.Equal(JobState.Done, j.State));
        Assert.Equal(3, _most);
        Assert.Equal(12, Directory.GetFiles(Out).Length);
    }

    [Fact]
    public async Task PausesKeepsTheHalfFileAndGoesOn()
    {
        var second = false;
        var queue = Queue(new FakeRunner(async (_, args, say, stop) =>
        {
            var part = Path.Combine(Work(args), "x.part");
            if (second) { Assert.True(File.Exists(part)); return Deliver(args, say); }
            File.WriteAllText(part, "half");
            say?.Invoke("ODD-LOAD\tdownloading\t50\t100\tNA\t10\t5\tNA\tNA");
            _gate.Release();
            await Task.Delay(Timeout.Infinite, stop);
            throw new InvalidOperationException();
        }));
        var job = queue.MakeJob(Video(), new DownloadChoice(), null);
        queue.Add([job]);
        await _gate.WaitAsync(TestContext.Current.CancellationToken);
        queue.Pause(job.Id);
        await Until(() => queue.Jobs[0].State == JobState.Paused);
        // How far it was can still be seen.
        Assert.InRange(queue.Progress(job.Id)?.Share ?? 0, 0.1, 0.9);
        second = true;
        Assert.Equal(JobState.Done, (await UntilEnded(queue, 1, () => queue.Resume(job.Id)))[0].State);
    }

    [Fact]
    public async Task PausedAndSetGoingAtOnceRunsOnlyOnce()
    {
        var slow = new TaskCompletionSource();
        var queue = Queue(new FakeRunner(async (_, args, say, stop) =>
        {
            var many = Interlocked.Increment(ref _active);
            _most = Math.Max(_most, many);
            try
            {
                if (Interlocked.Increment(ref _calls) > 1) return Deliver(args, say);
                _gate.Release();
                try { await Task.Delay(Timeout.Infinite, stop); } catch (OperationCanceledException) { }
                await slow.Task; // A program that takes its time to end.
                throw new OperationCanceledException(stop);
            }
            finally { Interlocked.Decrement(ref _active); }
        }));
        var job = queue.MakeJob(Video(), new DownloadChoice(), null);
        queue.Add([job]);
        await _gate.WaitAsync(TestContext.Current.CancellationToken);
        var ended = await UntilEnded(queue, 1, () => { queue.Pause(job.Id); queue.Resume(job.Id); slow.SetResult(); });
        Assert.Equal(JobState.Done, ended[0].State);
        Assert.Equal((1, 2), (_most, _calls));
    }

    [Fact]
    public async Task ForgetsWhatWasDownloadedAndKeepsTheFile()
    {
        var queue = Queue(new FakeRunner((_, args, say, _) => Task.FromResult(Deliver(args, say))));
        var job = queue.MakeJob(Video(), new DownloadChoice(), null);
        await UntilEnded(queue, 1, () => queue.Add([job]));
        var file = queue.AlreadyThere(job.Key);
        Assert.NotNull(file);
        queue.ForgetDone();
        Assert.Null(queue.AlreadyThere(job.Key));
        Assert.True(File.Exists(file));
        Assert.DoesNotContain("done\":[{", File.ReadAllText(Path.Combine(Data, "queue.json")));
    }

    [Fact]
    public void TheNameOfAFileIsNotEnoughToKnowIt()
    {
        var choice = new DownloadChoice();
        Assert.NotEqual(Job.MakeKey("", "master", "https://a.example/1/master.m3u8", null, choice), Job.MakeKey("", "master", "https://a.example/2/master.m3u8", null, choice));
        Assert.Equal(Job.MakeKey("Vimeo", "1", "https://vimeo.com/1", null, choice), Job.MakeKey("Vimeo", "1", "https://player.vimeo.com/1", null, choice));
    }

    [Fact]
    public async Task GoesOnAfterARestart()
    {
        var first = Queue(new FakeRunner(async (_, _, _, stop) => { _gate.Release(); await Task.Delay(Timeout.Infinite, stop); throw new InvalidOperationException(); }));
        first.Add([first.MakeJob(Video(), new DownloadChoice { AudioOnly = true, Part = new PartChoice { Start = 3 } }, null)]);
        await _gate.WaitAsync(TestContext.Current.CancellationToken);
        await first.CloseAsync();

        var next = Queue(new FakeRunner((_, args, say, _) => { Assert.Contains("--extract-audio", args); return Task.FromResult(Deliver(args, say)); }));
        Assert.Equal(JobState.Waiting, Assert.Single(next.Jobs).State);
        Assert.Equal(JobState.Done, (await UntilEnded(next, 1, next.Pump))[0].State);
    }

    [Fact]
    public async Task RemovingARunningOneStopsItAndLeavesNothing()
    {
        var queue = Queue(new FakeRunner(async (_, args, _, stop) => { File.WriteAllText(Path.Combine(Work(args), "x.part"), ""); _gate.Release(); await Task.Delay(Timeout.Infinite, stop); throw new InvalidOperationException(); }));
        var job = queue.MakeJob(Video(), new DownloadChoice(), null);
        queue.Add([job]);
        await _gate.WaitAsync(TestContext.Current.CancellationToken);
        queue.Remove(job.Id);
        await Until(() => !Directory.Exists(Path.Combine(Data, "work", job.Id)));
        Assert.Empty(queue.Jobs);
    }

    [Fact]
    public async Task TriesAgainWithoutANetworkButNotForeverAndNotWhenPrivate()
    {
        var queue = Queue(new FakeRunner((_, args, _, _) =>
        {
            Interlocked.Increment(ref _calls);
            return Task.FromResult(FakeRunner.Bad(args[^1].EndsWith('1') ? "ERROR: [x] a: Unable to download webpage: getaddrinfo failed" : "ERROR: [x] a: Private video"));
        }), atOnce: 1);
        var ended = await UntilEnded(queue, 2, () => queue.Add([queue.MakeJob(Video(1), new DownloadChoice(), null), queue.MakeJob(Video(2), new DownloadChoice(), null)]));
        Assert.Equal([FailureKind.NoNetwork, FailureKind.Private], ended.Select(j => j.Failure!.Value));
        Assert.Equal(4 + 1, _calls);
    }

    [Fact]
    public async Task ANewYtDlpThatFailsIsReplacedByTheOneBefore()
    {
        var runner = new FakeRunner((program, args, say, _) => Task.FromResult(program.Contains("2026.12.12") ? FakeRunner.Bad("ERROR: [x] a: Unable to extract title") : Deliver(args, say)));
        var tools = Tools(runner, proven: false, previous: "2026.11.01");
        var queue = Queue(runner, tools: tools);
        var ended = Assert.Single(await UntilEnded(queue, 1, () => queue.Add([queue.MakeJob(Video(), new DownloadChoice(), null)])));
        Assert.True(ended.State == JobState.Done, ended.Failure + " " + ended.FailureDetail);
        Assert.Equal("2026.11.01", tools.State(Tool.YtDlp).Current);
        Assert.Contains("2026.12.12", tools.State(Tool.YtDlp).Bad);
    }

    [Fact]
    public async Task ARunThatEndsWellWithoutAFileIsALiveStream()
    {
        var queue = Queue(new FakeRunner((_, _, _, _) => Task.FromResult(FakeRunner.Good())));
        Assert.Equal(FailureKind.LiveNow, (await UntilEnded(queue, 1, () => queue.Add([queue.MakeJob(Video(), new DownloadChoice(), null)])))[0].Failure);
    }

    [Fact]
    public async Task NoSpaceIsSaidBeforeItStarts()
    {
        var queue = Queue(new FakeRunner((_, _, _, _) => throw new InvalidOperationException("must not start")));
        Assert.Equal(FailureKind.DiskFull, (await UntilEnded(queue, 1, () => queue.Add([queue.MakeJob(Video(), new DownloadChoice(), long.MaxValue / 4)])))[0].Failure);
    }

    [Fact]
    public async Task AListGetsItsFolderAndNumbers()
    {
        var queue = Queue(new FakeRunner((_, args, say, _) => Task.FromResult(Deliver(args, say))));
        var list = new MediaInfo
        {
            IsList = true, Title = "My: list", ListTitle = "My: list", Link = "https://a.example/list", Site = "Test",
            Entries = [.. Enumerable.Range(1, 12).Select(i => new MediaEntry { Number = i, Id = "e" + i, Title = "Film", Link = i == 3 ? "" : "https://a.example/" + i, ListItem = i == 3 ? 3 : null })],
        };
        var jobs = queue.MakeJobs(list, [list.Entries[1], list.Entries[2]], new DownloadChoice());
        Assert.Equal("https://a.example/list", jobs[1].Link);
        var ended = await UntilEnded(queue, 2, () => queue.Add(jobs));
        Assert.Equal([Path.Combine(Out, "My - list", "02 Film.mp4"), Path.Combine(Out, "My - list", "03 Film.mp4")], ended.SelectMany(j => j.Files).Order());
    }

    [Fact]
    public void AFileOfAnOlderVersionGetsTheDefaults()
    {
        Directory.CreateDirectory(Data);
        File.WriteAllText(Path.Combine(Data, "queue.json"), """{"jobs":[{"id":"1","link":"https://a.example/","folder":"x","choice":{"part":{"start":2}}}],"new":1}""");
        var job = Assert.Single(Queue(new FakeRunner((_, _, _, _) => throw new InvalidOperationException())).Jobs);
        Assert.NotNull(job.Title);
        Assert.NotNull(job.Files);
        Assert.NotNull(job.Choice.Part!.Chapters);
        Assert.NotEmpty(job.Key);
    }

    [Fact]
    public void ABrokenQueueFileIsKeptAside()
    {
        Directory.CreateDirectory(Data);
        File.WriteAllText(Path.Combine(Data, "queue.json"), "{ \"jobs\": [ {");
        Assert.Empty(Queue(new FakeRunner((_, _, _, _) => throw new InvalidOperationException())).Jobs);
        Assert.True(File.Exists(Path.Combine(Data, "queue.json.broken")));
    }

    /// <summary>A list as yt-dlp prints it.</summary>
    private static RunResult AList(params string[] ids) => FakeRunner.Good(JsonSerializer.Serialize(new
    {
        _type = "playlist", id = "L", title = "My list", webpage_url = "https://a.example/list", extractor_key = "Test",
        entries = ids.Select(id => new { _type = "url", id, title = "Film " + id, url = "https://a.example/" + id, ie_key = "Test" }),
    }));

    [Fact]
    public async Task AFollowedListBringsOnlyWhatIsNew()
    {
        string[] there = ["a", "b"];
        var broken = false;
        var runner = new FakeRunner((_, args, say, _) => Task.FromResult(broken ? FakeRunner.Bad("ERROR: Unable to download webpage: <urlopen error [Errno 11001] getaddrinfo failed>") : args.Contains("--paths") ? Deliver(args, say) : AList(there)));
        var fetcher = new Fetcher(Tools(runner), runner, Data, new QuickClock());
        var queue = Queue(runner);
        var following = new Following(Data, new QuickClock());
        var stop = TestContext.Current.CancellationToken;
        following.Add(await fetcher.LookUpAsync("https://a.example/list", true, queue.Options, stop), new DownloadChoice { AudioOnly = true }, Out);
        Assert.Empty(await following.LookAsync(fetcher, queue, all: true, stop));
        there = ["c", "a", "b"];
        // Its time has not come.
        Assert.Empty(await following.LookAsync(fetcher, queue, all: false, stop));
        broken = true;
        Assert.Empty(await following.LookAsync(fetcher, queue, all: true, stop));
        Assert.NotNull(following.All[0].Problem);
        broken = false;
        var job = Assert.Single(await following.LookAsync(fetcher, queue, all: true, stop));
        Assert.Equal(("https://a.example/c", Out, true), (job.Link, job.Folder, job.Choice.AudioOnly));
        // Another program that reads the same file knows it too.
        var other = new Following(Data, new QuickClock());
        Assert.Empty(await other.LookAsync(fetcher, queue, all: true, stop));
        Assert.Null(other.All[0].Problem);
        other.Remove(other.All[0].Id);
        Assert.Empty(following.All);
    }

    [Fact]
    public async Task ASiteThatSaysLittleIsNotGuessedAt()
    {
        const string small = """{"streams":[{"codec_type":"video","codec_name":"h264","width":854,"height":480}]}""";
        var runner = new FakeRunner((program, args, say, _) => Task.FromResult(program.Contains("ffprobe") ? FakeRunner.Good(small) : Deliver(args, say))) { SeesProbes = true };
        var queue = Queue(runner);
        queue.Options = queue.Options with { Names = "{date} {title}" };
        var ended = Assert.Single(await UntilEnded(queue, 1, () => queue.Add([queue.MakeJob(Video(), new DownloadChoice { MaxHeight = 720 }, null)])));
        Assert.Equal((JobState.Done, 480), (ended.State, ended.Height));
        Assert.Contains("no date", ended.Note);
        Assert.Equal("Film 1.mp4", Path.GetFileName(ended.Files[0]));
    }

    [Fact]
    public void LinksThatWereNotLookedAtYetAreKept()
    {
        var links = new OpenLinks(Data);
        Assert.Empty(links.Load());
        links.Save([new OpenLink { Link = "https://a.example/1", Choice = new DownloadChoice { AudioOnly = true, Audio = AudioKind.Flac } }, new OpenLink { Link = "https://a.example/2", Problem = new Failure(FailureKind.Removed, Remedy.None, "gone") }]);
        var back = new OpenLinks(Data).Load();
        Assert.Equal((AudioKind.Flac, null, FailureKind.Removed), (back[0].Choice!.Audio, back[0].Problem, back[1].Problem!.Kind));
        File.WriteAllText(Path.Combine(Data, "links.json"), "{ half");
        Assert.Empty(new OpenLinks(Data).Load());
    }

    [Fact]
    public async Task AllThatWaitCanStartNow()
    {
        var queue = Queue(new FakeRunner((_, args, say, _) => Task.FromResult(Deliver(args, say))));
        var at = DateTimeOffset.UtcNow.AddHours(3);
        queue.Add([queue.MakeJob(Video(1), new DownloadChoice(), null) with { StartAt = at }, queue.MakeJob(Video(2), new DownloadChoice(), null) with { StartAt = at }]);
        Assert.All(queue.Jobs, j => Assert.True(queue.IsLater(j)));
        Assert.Equal(2, (await UntilEnded(queue, 2, queue.StartAllNow)).Count);
    }

    [Fact]
    public async Task WhatStartsLaterWaitsAndCanStartNow()
    {
        var queue = Queue(new FakeRunner((_, args, say, _) => Task.FromResult(Deliver(args, say))));
        var later = queue.MakeJob(Video(1), new DownloadChoice(), null) with { StartAt = DateTimeOffset.UtcNow.AddHours(3) };
        var soon = queue.MakeJob(Video(2), new DownloadChoice(), null) with { StartAt = DateTimeOffset.UtcNow.AddSeconds(1) };
        var ended = await UntilEnded(queue, 2, () => queue.Add([later, soon, queue.MakeJob(Video(3), new DownloadChoice(), null)]));
        Assert.DoesNotContain(ended, j => j.Link == later.Link);
        var waiting = Assert.Single(queue.Jobs, j => j.State == JobState.Waiting);
        Assert.Equal(later.StartAt, QueueControl.Do(queue, new QueueRequest(QueueControl.Show, [])).Rows.Single(r => r.Id == waiting.Id).StartsAt);
        await UntilEnded(queue, 1, () => queue.MoveToFront(waiting.Id));
        Assert.All(queue.Jobs, j => Assert.Equal(JobState.Done, j.State));
    }

    [Fact]
    public async Task ClearingLeavesWhatDidNotWork()
    {
        var queue = Queue(new FakeRunner((_, args, say, _) => Task.FromResult(args.Contains("https://a.example/1") ? FakeRunner.Bad("ERROR: [Test] v1: Video unavailable") : Deliver(args, say))));
        await UntilEnded(queue, 2, () => queue.Add([queue.MakeJob(Video(1), new DownloadChoice(), null), queue.MakeJob(Video(2), new DownloadChoice(), null)]));
        Assert.Single(QueueControl.Do(queue, new QueueRequest(QueueControl.Clear, [])).Rows);
        Assert.Equal(JobState.Failed, Assert.Single(queue.Jobs).State);
        Assert.Single(QueueControl.Do(queue, new QueueRequest(QueueControl.ClearFailed, [])).Rows);
        Assert.Empty(queue.Jobs);
    }

    /// <summary>yt-dlp and FFmpeg for a stream that never ends. FFmpeg gives back what it gets, with its kind in front.</summary>
    private static FakeRunner Stream(Action? asked = null, bool breaks = false) => new(async (program, args, _, stop) =>
    {
        if (Path.GetFileName(program).StartsWith("ffprobe", StringComparison.Ordinal))
            return File.ReadAllText(args[^1]).StartsWith("stream", StringComparison.Ordinal) ? FakeRunner.Good("""{"streams":[{"codec_type":"video","codec_name":"h264","width":1280,"height":720},{"codec_type":"audio","codec_name":"aac"}]}""") : FakeRunner.Bad("Invalid data");
        if (Path.GetFileName(program).StartsWith("ffmpeg", StringComparison.Ordinal))
        {
            File.WriteAllText(args[^1], Path.GetExtension(args[^1]) + " of " + File.ReadAllText(args[args.ToList().IndexOf("-i") + 1]));
            return FakeRunner.Good();
        }
        asked?.Invoke();
        Assert.DoesNotContain("!is_live", args);
        File.WriteAllText(Path.Combine(Work(args), "00001-0-x.mp4.part"), "stream");
        if (breaks) return FakeRunner.Bad("ERROR: unable to download video data: HTTP Error 404: Not Found");
        await Task.Delay(Timeout.Infinite, stop);
        return FakeRunner.Good();
    }) { SeesProbes = true };

    private static MediaInfo Live => Video() with { Live = LiveState.LiveNow };

    [Theory]
    [InlineData(false, ".mp4")]
    [InlineData(true, ".mp3")]
    public async Task ARecordingThatIsEndedIsKept(bool audio, string kind)
    {
        var (asked, queue) = (0, (DownloadQueue?)null);
        queue = Queue(Stream(() => asked++), atOnce: 1);
        var job = queue.MakeJob(Live, new DownloadChoice { AudioOnly = audio }, null);
        var ended = await UntilEnded(queue, 1, () =>
        {
            queue.Add([job]);
            Until(() => asked == 1 && Directory.Exists(Path.Combine(Data, "work", job.Id)) && Directory.GetFiles(Path.Combine(Data, "work", job.Id), "*.part").Length == 1).GetAwaiter().GetResult();
            // Others can be paused, and what is live can't.
            Assert.Null(queue.CanPauseAll);
            queue.PauseAll();
            Assert.Equal(JobState.Running, queue.Jobs[0].State);
            queue.Pause(job.Id);
        });
        Assert.Equal(1, asked);
        var file = Assert.Single(ended[0].Files);
        Assert.Equal(Path.Combine(Out, "Film 1" + kind), file);
        Assert.Equal(kind + " of stream", File.ReadAllText(file));
        Assert.False(Directory.Exists(Path.Combine(Data, "work", job.Id)));
        // An hour later it is another one.
        Assert.Null(queue.AlreadyThere(job.Key));
    }

    [Fact]
    public async Task ARecordingSurvivesTheEndOfTheApp()
    {
        var asked = 0;
        var queue = Queue(Stream(() => asked++));
        var job = queue.MakeJob(Live, new DownloadChoice(), null);
        queue.Add([job]);
        await Until(() => asked == 1 && Directory.GetFiles(Path.Combine(Data, "work", job.Id), "*.part").Length == 1);
        await queue.CloseAsync();
        queue.Dispose();
        var next = Queue(Stream(() => asked++));
        var ended = Assert.Single(await UntilEnded(next, 1, next.Pump));
        Assert.Equal((JobState.Done, 1), (ended.State, asked));
        Assert.Equal(".mp4 of stream", File.ReadAllText(Assert.Single(ended.Files)));
    }

    [Fact]
    public async Task AStreamThatBreaksOffIsKept()
    {
        var asked = 0;
        var queue = Queue(Stream(() => asked++, breaks: true));
        var ended = Assert.Single(await UntilEnded(queue, 1, () => queue.Add([queue.MakeJob(Live, new DownloadChoice(), null)])));
        Assert.Equal((JobState.Done, 1, 720), (ended.State, asked, ended.Height));
    }

    [Fact]
    public async Task APausedOneKnowsHowFarItCameAfterARestart()
    {
        var came = new TaskCompletionSource();
        var queue = Queue(new FakeRunner(async (_, _, say, stop) => { say?.Invoke("ODD-LOAD\tdownloading\t30\t100\tNA\t10\t5\tNA\tNA"); came.TrySetResult(); await Task.Delay(Timeout.Infinite, stop); return FakeRunner.Good(); }));
        var job = queue.MakeJob(Video(), new DownloadChoice(), 100);
        queue.Add([job]);
        await came.Task;
        await Until(() => queue.Progress(job.Id)?.Share > 0);
        queue.Pause(job.Id);
        await queue.CloseAsync();
        queue.Dispose();
        Assert.Equal(0.3, Assert.Single(Queue(new FakeRunner((_, _, _, _) => throw new InvalidOperationException())).Jobs).Came!.Value, 2);
    }

    [Fact]
    public async Task OnlyThoseThatAreSeenAreCleared()
    {
        var queue = Queue(new FakeRunner((_, args, say, _) => Task.FromResult(Deliver(args, say))));
        var ended = await UntilEnded(queue, 2, () => queue.Add([queue.MakeJob(Video(1), new DownloadChoice(), null), queue.MakeJob(Video(2), new DownloadChoice(), null)]));
        queue.ClearEnded(only: new HashSet<string> { ended[0].Id });
        Assert.Equal(ended[1].Id, Assert.Single(queue.Jobs).Id);
    }

    [Fact]
    public async Task OnlyTheSubtitles()
    {
        var there = true;
        var queue = Queue(new FakeRunner((_, args, say, _) =>
        {
            Assert.Contains("--skip-download", args);
            Assert.DoesNotContain("--format", args);
            say?.Invoke("ODD-FILE\t\"subtitles\"\t\"Film 1\"\tNA\tNA\tNA\t\"x\"\tNA\tNA\tNA\tNA\tNA\tNA");
            if (there) foreach (var code in (string[])["en", "de"]) File.WriteAllText(Path.Combine(Work(args), $"00001-0-x.{code}.srt"), "1");
            return Task.FromResult(FakeRunner.Good());
        }));
        var job = queue.MakeJob(Video(), new DownloadChoice { OnlySubtitles = true }, null);
        Assert.NotEqual(queue.MakeJob(Video(), new DownloadChoice(), null).Key, job.Key);
        Assert.Equal([Path.Combine(Out, "Film 1.de.srt"), Path.Combine(Out, "Film 1.en.srt")], (await UntilEnded(queue, 1, () => queue.Add([job])))[0].Files);
        there = false;
        var none = (await UntilEnded(queue, 1, () => queue.Add([queue.MakeJob(Video(2), new DownloadChoice { OnlySubtitles = true }, null)])))[0];
        Assert.Equal((FailureKind.NoSubtitles, "Looked for: en."), (none.Failure, none.FailureDetail));
    }

    [Fact]
    public async Task SubtitlesBesideTheVideoNeedNoOtherSwitch()
    {
        var runner = new FakeRunner((_, args, say, _) => { File.WriteAllText(Path.Combine(Work(args), "00001-0-x.en.srt"), "1"); return Task.FromResult(Deliver(args, say)); });
        var queue = new DownloadQueue(new Fetcher(Tools(runner), runner, Data, new QuickClock()), Data, new EngineOptions { Folder = Out, SubtitleFiles = true }, new QuickClock());
        await UntilEnded(queue, 1, () => queue.Add([queue.MakeJob(Video(), new DownloadChoice(), null)]));
        Assert.True(File.Exists(Path.Combine(Out, "Film 1.en.srt")));
    }
}
