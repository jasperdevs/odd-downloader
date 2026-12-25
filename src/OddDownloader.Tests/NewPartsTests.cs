using System.Text.Json;
using OddDownloader.Engine.Files;
using OddDownloader.Engine.Media;
using OddDownloader.Engine.Queue;
using OddDownloader.Engine.YtDlp;
using OddDownloader.Services;
using Xunit;

namespace OddDownloader.Tests;

/// <summary>Names by a pattern, sizes as people call them, converting, and times.</summary>
public class NewPartsTests
{
    private static readonly NameParts Parts = new() { Title = "Elephants Dream", Author = "Blender: Studio", Date = "20060324", Site = "YouTube", Id = "x1", Quality = "1080p" };

    [Theory]
    [InlineData("{title}", "Elephants Dream")]
    [InlineData("{author} - {title}", "Blender - Studio - Elephants Dream|Blender Studio - Elephants Dream|Blender_ Studio - Elephants Dream|Blender： Studio - Elephants Dream")]
    [InlineData("{number} - {title}", "Elephants Dream")]
    [InlineData("{title} ({playlist})", "Elephants Dream")]
    [InlineData("{title} [{id}]", "Elephants Dream [x1]")]
    [InlineData("{date} {title}", "2006-03-24 Elephants Dream")]
    [InlineData("nothing", "Elephants Dream")]
    public void ANameIsMadeOfItsParts(string pattern, string expected) => Assert.Contains(NamePattern.Make(pattern, Parts).Name, expected.Split('|'));

    [Theory]
    [InlineData("../../{title}")]
    [InlineData("C:\\Windows\\{title}")]
    [InlineData("/etc/{title}")]
    [InlineData("{author}/../{title}")]
    public void APatternStaysInItsFolder(string pattern)
    {
        var (folders, name) = NamePattern.Make(pattern, Parts with { Author = "..", Title = "..\\..\\a" });
        Assert.All(folders.Append(name), part =>
        {
            Assert.DoesNotContain(part, new[] { "", ".", ".." });
            Assert.Equal(-1, part.IndexOfAny(['/', '\\', ':']));
        });
    }

    [Theory]
    [InlineData("", false)]
    [InlineData("{titel}", false)]
    [InlineData("{author}", false)]
    [InlineData("{title", false)]
    [InlineData("{Title}", true)]
    public void AWrongPatternSaysWhy(string pattern, bool good) => Assert.Equal(good, NamePattern.Check(pattern) is null);

    [Theory]
    [InlineData(1920, 1080, 1080)]
    [InlineData(1920, 800, 1080)]
    [InlineData(1280, 536, 720)]
    [InlineData(1080, 1920, 1080)]
    [InlineData(1440, 1080, 1080)]
    [InlineData(854, 480, 480)]
    [InlineData(500, 500, 500)]
    public void ASizeIsCalledAsPeopleCallIt(int width, int height, int name) => Assert.Equal(name, ChoiceMaker.NameOf(width, height));

    [Fact]
    public void AWideFilmIsTakenInTheSizeThatWasAskedFor()
    {
        var info = new MediaInfo { Id = "w", Title = "Wide", Link = "https://a.example/w", Formats = [.. new[] { (2560, 1066), (1920, 800), (1280, 534) }.Select(s => new MediaFormat { Id = s.Item1 + "", Width = s.Item1, Height = s.Item2, VideoCodec = "avc1.64", AudioCodec = "mp4a.40.2", Extension = "mp4" })] };
        Assert.Equal(800, ChoiceMaker.Expected(ChoiceMaker.VideoOffers(info), new DownloadChoice { MaxHeight = 1080 })!.Height);
    }

    private const string Probe = """{"streams":[{"index":0,"codec_type":"video","codec_name":"VP","width":1920,"height":1080,"pix_fmt":"yuv420p","disposition":{"attached_pic":0}},{"index":1,"codec_type":"audio","codec_name":"AU","disposition":{"attached_pic":0}}],"format":{"duration":"12.5"}}""";

    [Theory]
    [InlineData("h264", "aac", "a.mkv", ".mp4", false)]
    [InlineData("vp9", "opus", "a.webm", ".mp4", true)]
    [InlineData("vp9", "opus", "a.mkv", ".webm", false)]
    [InlineData("h264", "aac", "a.mp4", ".webm", true)]
    [InlineData("vp9", "opus", "a.webm", ".mkv", false)]
    public void WhatFitsIsCopied(string video, string audio, string from, string to, bool slow)
    {
        var parts = FileParts.Parse(Probe.Replace("VP", video).Replace("AU", audio));
        Assert.Equal(12.5, parts.Seconds);
        var args = Converter.Arguments(from, "b" + to, parts, new DownloadChoice { Video = Enum.Parse<VideoKind>(to[1..], true) }, everywhere: true);
        Assert.Equal(slow, Converter.IsSlow(args));
        // Windows on ARM has no VP9 to write.
        Assert.DoesNotContain(Converter.HasVp9 ? "libsvtav1" : "libvpx-vp9", args);
        Assert.Equal("b" + to, args[^1]);
    }

    [Theory]
    [InlineData("-N 8 --retries 20", "--concurrent-fragments|8|--retries|20")]
    [InlineData("--format \"b[height<=720] / b\"", "--format|b[height<=720] / b")]
    [InlineData("  ", "")]
    [InlineData("--exec calc", null)]
    [InlineData("--format \"b", null)]
    public void OptionsAreReadAsInATerminal(string typed, string? expected)
    {
        Assert.Equal(expected is not null, PassedOn.TryRead(typed, out var options, out var problem));
        if (expected is null) Assert.NotEmpty(problem);
        else Assert.Equal(expected, string.Join('|', options));
    }

    [Theory]
    [InlineData("23:30", 23, 30, 0)]
    [InlineData("7", 7, 0, 1)]
    [InlineData("7:05 pm", 19, 5, 0)]
    [InlineData("12 am", 0, 0, 1)]
    [InlineData("12:00", 12, 0, 1)]
    [InlineData("2130", 21, 30, 0)]
    [InlineData("930 pm", 21, 30, 0)]
    public void ATimeIsTheNextOne(string typed, int hour, int minute, int days)
    {
        var now = new DateTimeOffset(new DateTime(2026, 12, 25, 12, 0, 0, DateTimeKind.Local));
        Assert.Equal(new DateTime(2026, 12, 25).AddDays(days).AddHours(hour).AddMinutes(minute), Clock.Next(typed, now)!.Value.LocalDateTime);
    }

    [Theory]
    [InlineData("24:00")]
    [InlineData("7:5")]
    [InlineData("13 pm")]
    [InlineData("soon")]
    [InlineData("2460")]
    [InlineData("20261")]
    [InlineData("")]
    public void WhatIsNoTimeIsNone(string typed) => Assert.Null(Clock.Next(typed));

    [Theory]
    [InlineData("english", "en")]
    [InlineData("en, German, pt-BR", "en,de,pt-BR")]
    [InlineData("Français zh-Hans", "fr,zh-Hans")]
    [InlineData("klingon, 12,", null)]
    [InlineData("en, nonsense", null)]
    [InlineData("--exec", null)]
    [InlineData("", null)]
    public void LanguagesAreCodesOrNames(string typed, string? codes) => Assert.Equal(codes, SettingNames.Codes(typed));

    [Fact]
    public void APresetTakesAllOfItsChoices()
    {
        var folder = Directory.CreateTempSubdirectory("odddownloader-test-").FullName;
        try
        {
            var settings = Preferences.Load(folder);
            Assert.Equal("", settings.ToOptions().SoundLanguage);
            settings.Change(s => (s.AudioOnly, s.Audio, s.AudioRate) = (true, AudioKind.Opus, 96));
            settings.SavePreset("Podcast");
            settings.Change(s => (s.AudioOnly, s.MaxHeight) = (false, 720));
            settings.SavePreset("podcast");
            var again = Preferences.Load(folder);
            Assert.Equal(720, Assert.Single(again.Presets).MaxHeight);
            again.Change(s => s.MaxHeight = null);
            Preset.Do(again, Preset.Use, "PODCAST");
            Assert.Equal((720, false), (again.MaxHeight, again.AudioOnly));
            // One for sound leaves the choices for videos alone, and the other way round.
            again.Change(s => (s.AudioOnly, s.Audio) = (true, AudioKind.Flac));
            again.SavePreset("Music");
            again.Change(s => (s.AudioOnly, s.MaxHeight, s.Video) = (false, 1440, VideoKind.Mkv));
            Preset.Do(again, Preset.Use, "Music");
            Assert.Equal((true, 1440, VideoKind.Mkv), (again.AudioOnly, again.MaxHeight, again.Video));
            Assert.Equal(again.FindPreset("Music"), Preset.Of(again, "Music"));
            Preset.Do(again, Preset.Use, "Podcast");
            Assert.Equal((false, 720, AudioKind.Flac), (again.AudioOnly, again.MaxHeight, again.Audio));
        }
        finally { Directory.Delete(folder, recursive: true); }
    }

    [Fact]
    public void ACopiedCommandHasTheNewChoicesToo()
    {
        var job = new Job { Id = "x", Link = "https://a.example/1", Folder = "/f", Choice = new DownloadChoice { AnyCodec = true, Video = VideoKind.Mkv, Sponsors = SponsorParts.Remove, More = ["--retries", "20"] } };
        Assert.Equal(["https://a.example/1", "--quality", "best", "--format", "mkv", "--sponsors", "remove", "--", "--retries", "20"], AsCommand.Words(job, "/f"));
        Assert.Equal(["convert", "/f/a.mkv", "--to", "opus", "--audio-quality", "96"], AsCommand.Words(job with { Source = "/f/a.mkv", Choice = new DownloadChoice { AudioOnly = true, Audio = AudioKind.Opus, AudioRate = 96 } }, "/f"));
    }

    [Fact]
    public void ALanguageComesBeforeTheOriginal()
    {
        List<string> Args(DownloadChoice choice) => YtDlpArgs.Download(new DownloadRequest { Link = "https://a.example/1", WorkFolder = "/w", Choice = choice }, new YtDlpSetup());
        string Format(DownloadChoice choice) { var args = Args(choice); return args[args.IndexOf("--format") + 1]; }
        Assert.StartsWith("bv*[format_id!$=-sr]+ba[language^=es]/b[format_id!$=-sr][language^=es]/", Format(new DownloadChoice { MaxHeight = 720, SoundLanguage = "es" }));
        Assert.EndsWith("/bv*+ba/b", Format(new DownloadChoice { MaxHeight = 720, SoundLanguage = "es" }));
        Assert.Equal("ba[language^=pt-BR]/b[language^=pt-BR]/ba/b", Format(new DownloadChoice { AudioOnly = true, SoundLanguage = "pt-BR" }));
        Assert.Equal("ba/b", Format(new DownloadChoice { AudioOnly = true, SoundLanguage = "es]/worst" }));
        Assert.Contains("sponsor,selfpromo,interaction,intro,outro", Args(new DownloadChoice { Sponsors = SponsorParts.More }));
    }

    /// <summary>With a real yt-dlp in ODDDOWNLOADER_YTDLP, which reads all options before it says that there is no link.</summary>
    [Fact]
    public async Task TheRealYtDlpKnowsAllOurOptions()
    {
        var program = Environment.GetEnvironmentVariable("ODDDOWNLOADER_YTDLP") ?? "";
        if (program.Length == 0) Assert.Skip("Only with a real yt-dlp.");
        var choices = Enum.GetValues<VideoKind>().Select(k => new DownloadChoice { Video = k, Sponsors = SponsorParts.More, SoundLanguage = "es" })
            .Concat(Enum.GetValues<AudioKind>().Select(k => new DownloadChoice { AudioOnly = true, Audio = k, AudioRate = 128, Sponsors = SponsorParts.Mark, Part = new PartChoice { Start = 1, End = 2 } }))
            .Append(new DownloadChoice { OnlySubtitles = true }).Append(new DownloadChoice { MaxHeight = 720, Part = new PartChoice { Chapters = ["A (b)"] }, More = ["--retries", "20"] });
        await Parallel.ForEachAsync(choices, new ParallelOptions { MaxDegreeOfParallelism = 3, CancellationToken = TestContext.Current.CancellationToken }, async (choice, stop) =>
        {
            var args = YtDlpArgs.Download(new DownloadRequest { Link = "https://a.example/1", WorkFolder = ".", Choice = choice, EmbedSubtitles = true, SubtitleFiles = true, AutoSubtitles = true, SubtitleLanguages = ["en"], SpeedLimit = 1000000 }, new YtDlpSetup());
            var result = await new ProgramRunner().RunAsync(program, args[..^2], null, stop);
            Assert.True(result.Errors.Any(l => l.Contains("You must provide at least one URL")), choice + ": " + string.Join(" ", result.Errors));
        });
    }
}
