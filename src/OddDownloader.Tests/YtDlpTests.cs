using OddDownloader.Engine.Media;
using OddDownloader.Engine.YtDlp;

namespace OddDownloader.Tests;

public class YtDlpTests
{
    internal static MediaInfo Recorded(string name) => MediaInfo.Parse(File.ReadAllText(Path.Combine(AppContext.BaseDirectory, "Recorded", name + ".json")));

    private static List<string> Download(DownloadChoice choice, string link = "https://example.com/v") =>
        YtDlpArgs.Download(new DownloadRequest { Link = link, WorkFolder = "/work", Choice = choice }, new YtDlpSetup());

    private static string After(List<string> args, string option) => args[args.IndexOf(option) + 1];

    [Theory]
    [InlineData("https://example.com/?a=1&b=2\"%20--exec=calc")]
    [InlineData("https://example.com/$(id)`id`;id|id")]
    public void TheLinkIsTheLastArgumentAndCannotBeAnOption(string link)
    {
        foreach (var args in new[] { Download(new DownloadChoice(), link), YtDlpArgs.Probe(link, new YtDlpSetup(), true) })
        {
            Assert.Equal("--", args[^2]);
            Assert.StartsWith("https://example.com/", args[^1]);
            Assert.Equal(1, args.Count(a => a == "--"));
            Assert.Contains("--ignore-config", args);
        }
    }

    [Theory]
    [InlineData("--exec=calc")]
    [InlineData("ytsearch5:cats")]
    [InlineData("file:///etc/passwd")]
    public void AnythingButAWebAddressIsRefused(string link) => Assert.Throws<ArgumentException>(() => Download(new DownloadChoice(), link));

    [Fact]
    public void AsksForTheHeightAndForWhatPlaysEverywhere()
    {
        Assert.Equal("lang,res:720,fps,vcodec:h264,acodec:aac", After(Download(new DownloadChoice { MaxHeight = 720 }), "--format-sort"));
        Assert.Equal("lang,res,fps,vcodec:h264,acodec:aac", After(Download(new DownloadChoice()), "--format-sort"));
        // Without a size, H.264 first. With one, or when somebody wants the best, whatever is largest.
        Assert.Contains("h264", After(Download(new DownloadChoice()), "--format"));
        Assert.DoesNotContain("h264", After(Download(new DownloadChoice { AnyCodec = true }), "--format"));
        Assert.DoesNotContain("h264", After(Download(new DownloadChoice { MaxHeight = 2160 }), "--format"));
        Assert.Equal("mp3", After(Download(new DownloadChoice { AudioOnly = true, Audio = AudioKind.Mp3 }), "--audio-format"));
        Assert.DoesNotContain("--audio-format", Download(new DownloadChoice { AudioOnly = true, Audio = AudioKind.Original }));
    }

    [Fact]
    public void AnUprightVideoIsCalledByItsShorterSide()
    {
        var info = new MediaInfo { Id = "s", Title = "Short", Link = "https://a.example/s", Formats = [.. new[] { 360, 720, 1080 }.Select(w => new MediaFormat { Id = w + "", Width = w, Height = w * 16 / 9, VideoCodec = "avc1.64", AudioCodec = "mp4a.40.2", Extension = "mp4", Bytes = w * 1000 })] };
        var offers = ChoiceMaker.VideoOffers(info);
        Assert.Equal([1080, 720, 360], offers.Select(o => o.Height!.Value));
        Assert.Equal(720_000, ChoiceMaker.Expected(offers, new DownloadChoice { MaxHeight = 720 })!.Bytes);
    }

    [Fact]
    public void AsksForAPart()
    {
        var args = Download(new DownloadChoice { Part = new PartChoice { Start = 80, End = 3725.5 } });
        Assert.Equal("*0:01:20-1:02:05.5", After(args, "--download-sections"));
        Assert.Contains("--force-keyframes-at-cuts", args);
        Assert.Equal("*0:01:20-inf", After(Download(new DownloadChoice { Part = new PartChoice { Start = 80 } }), "--download-sections"));
        // A title is a title and not a pattern, and one that looks like a time range is still a title.
        Assert.Equal(@"^\*Part\ 1\ \(of\ 2\)\.\*$", After(Download(new DownloadChoice { Part = new PartChoice { Chapters = ["*Part 1 (of 2).*"] } }), "--download-sections"));
    }

    [Fact]
    public void ReadsSignInsOnlyFromAKnownBrowser()
    {
        Assert.DoesNotContain("--cookies-from-browser", YtDlpArgs.Probe("https://a.example/", new YtDlpSetup(), false));
        Assert.DoesNotContain("--cookies-from-browser", YtDlpArgs.Probe("https://a.example/", new YtDlpSetup { CookiesFromBrowser = "firefox:C:/other" }, false));
        Assert.Contains("firefox", YtDlpArgs.Probe("https://a.example/", new YtDlpSetup { CookiesFromBrowser = "firefox" }, false));
    }

    [Fact]
    public void SubtitleLanguagesCannotSmuggleAnythingIn()
    {
        var args = YtDlpArgs.Download(new DownloadRequest { Link = "https://a.example/", WorkFolder = "w", Choice = new(), EmbedSubtitles = true, SubtitleLanguages = ["en", "de-AT", "--exec", ".*", "x y"] }, new YtDlpSetup());
        Assert.Equal("en,en-.*,de-AT,de-AT-.*", After(args, "--sub-langs"));
    }

    [Fact]
    public void RecordedYouTube()
    {
        var info = Recorded("youtube");
        Assert.Equal("Big Buck Bunny", info.Title);
        Assert.Equal("Youtube", info.Site);
        Assert.False(info.IsList);
        var offers = ChoiceMaker.VideoOffers(info);
        // 1080 is only there as a picture the site made bigger itself.
        Assert.Equal([720, 480, 360, 240, 144], offers.Select(o => o.Height!.Value));
        Assert.All(offers, o => Assert.True(o.PlaysEverywhere));
        Assert.All(offers, o => Assert.True(o.Bytes > 0));
        Assert.Equal(720, ChoiceMaker.Suggested(offers, null)!.Height);
        Assert.Equal(480, ChoiceMaker.Suggested(offers, 500)!.Height);
        Assert.Equal(6, ChoiceMaker.AudioOffers(info).Count);
    }

    [Fact]
    public void RecordedSiteThatSaysNothing()
    {
        var offer = Assert.Single(ChoiceMaker.VideoOffers(Recorded("direct")));
        Assert.Null(offer.Height);
        Assert.Null(offer.Bytes);
        Assert.True(offer.PlaysEverywhere);
    }

    [Fact]
    public void RecordedStreamHasAllHeights()
    {
        var offers = ChoiceMaker.VideoOffers(Recorded("hls"));
        Assert.Equal([1080, 720, 480, 288, 184], offers.Select(o => o.Height!.Value));
        Assert.InRange(offers[0].Bytes!.Value, 480_000_000, 500_000_000);
        Assert.All(offers, o => Assert.True(o.SizeIsGuess));
    }

    [Fact]
    public void RecordedCommonsLeavesOutWhatHasNoSoundOrNoSize()
    {
        var offers = ChoiceMaker.VideoOffers(Recorded("commons"));
        Assert.Equal([2250, 1080, 480, 240], offers.Select(o => o.Height!.Value));
        Assert.All(offers, o => Assert.False(o.PlaysEverywhere));
        Assert.All(offers, o => Assert.True(o.Bytes > 0));
    }

    [Fact]
    public void RecordedPostWithSeveralVideosAsksForThemByPlace()
    {
        var info = Recorded("archive");
        Assert.True(info.IsList);
        Assert.Equal([1, 2], info.Entries.Select(e => e.ListItem!.Value));
        Assert.All(info.Entries, e => Assert.Equal("", e.Link));
    }

    [Fact]
    public void ReadsAChannelWithTabsAndHoles()
    {
        var info = MediaInfo.Parse("""
            {"_type":"playlist","id":"c","title":"Somebody","entries":[null,
              {"_type":"url","url":"https://www.youtube.com/@x/videos","ie_key":"YoutubeTab","title":"Videos"},
              {"_type":"playlist","title":"Shorts","entries":[{"_type":"url","url":"https://a.example/1","ie_key":"A","id":"1","title":null,"duration":3}]},
              {"_type":"url","url":"--exec=calc","ie_key":"A","id":"bad"}]}
            """);
        Assert.Equal(3, info.Entries.Count);
        Assert.True(info.Entries[0].IsList);
        Assert.Equal("1", info.Entries[1].Title);
        // Not a link, so it is asked for by its place in the list.
        Assert.Equal("", info.Entries[2].Link);
        Assert.Equal(4, info.Entries[2].ListItem);
    }

    [Fact]
    public void ProtectedVideosAreNotOffered()
    {
        var info = MediaInfo.Parse("""{"id":"1","title":"x","formats":[{"format_id":"1","ext":"mp4","height":720,"has_drm":true}]}""");
        Assert.True(info.OnlyProtected);
        Assert.Empty(ChoiceMaker.VideoOffers(info));
    }

    [Theory]
    [InlineData("""{"id":"1","title":"x","live_status":"is_live"}""", LiveState.LiveNow)]
    [InlineData("""{"id":"1","title":"x","is_live":true}""", LiveState.LiveNow)]
    [InlineData("""{"id":"1","title":"x","live_status":"is_upcoming"}""", LiveState.NotStarted)]
    [InlineData("""{"id":"1","title":"x","live_status":"was_live"}""", LiveState.No)]
    public void KnowsWhatIsLive(string json, LiveState expected) => Assert.Equal(expected, MediaInfo.Parse(json).Live);

    [Theory]
    [InlineData(@"Cut \ud83d", "Cut \uFFFD")]
    [InlineData(@"\ude42 \ud83d\ude42 \ud83d\n!", "\uFFFD \ud83d\ude42 \uFFFD\n!")]
    [InlineData(@"\\ud83d \ud83d\ud83d\ude42", "\\ud83d \uFFFD\ud83d\ude42")]
    public void HalfAnEmojiDoesNotSpoilTheAnswer(string written, string title) =>
        Assert.Equal(title, MediaInfo.Parse($$"""{"id":"1","title":"{{written}}"}""").Title);

    [Fact]
    public void ReadsWhatIsDone()
    {
        Assert.True(OutputReader.TryFile("ODD-FILE\t\"C:\\\\w\\\\00001-0-x.mp4\"\t\"Tab\\tand \\ud83c\\udfac\"\tNA\tNA\tNA\t\"x\"\tNA", out var file));
        Assert.Equal(@"C:\w\00001-0-x.mp4", file!.Path);
        Assert.Equal("Tab\tand 🎬", file.Title);
        Assert.Null(file.SectionStart);
        Assert.True(OutputReader.TryLoad("ODD-LOAD\tdownloading\t1024\tNA\t4096.5\t512.25\t6\t1\t4", out var load));
        Assert.Equal(new LoadLine(false, 1024, 4096, 512.25, 6, 1, 4), load);
        Assert.False(OutputReader.TryLoad("[download] 10 %", out _));
        Assert.True(OutputReader.TryStep("ODD-STEP\tMerger\tstarted", out var step, out var started));
        Assert.Equal((Step.Joining, true), (step, started));
    }

    [Fact]
    public void ProgressOnlyMovesForward()
    {
        var meter = new ProgressMeter(1000);
        double last = 0;
        void Add(bool finished, long bytes, long total)
        {
            meter.Add(new LoadLine(finished, bytes, total, 100, 1, null, null));
            Assert.True(meter.Share >= last);
            last = meter.Share!.Value;
        }
        Add(false, 100, 800); Add(false, 800, 800); Add(true, 800, 800);
        Assert.Equal(0.8, last, 3);
        Add(false, 0, 200); Add(false, 100, 200); Add(true, 200, 200);
        Assert.Equal(0.99, last);
        Assert.Equal(1000, meter.Bytes);
    }
}

public class ProgramRunnerTests
{
    /// <summary>Without them FFmpeg can't open a link when only a part is wanted.</summary>
    [Fact]
    public async Task ProgramsAreToldWhereTheCertificatesAre()
    {
        if (OperatingSystem.IsWindows()) return;
        Assert.NotNull(ProgramRunner.Certificates);
        var result = await new ProgramRunner().RunAsync("/usr/bin/env", [], null, TestContext.Current.CancellationToken);
        Assert.Contains(result.Output, line => line.StartsWith("SSL_CERT_FILE=/etc/", StringComparison.Ordinal));
    }
}
