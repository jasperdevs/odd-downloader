using System.Text;
using System.Text.Json;
using OddDownloader.Engine.Media;

namespace OddDownloader.Tests;

/// <summary>The reader in Rust gives what the one in C# gave before, on real answers and on thousands of odd ones.</summary>
public sealed class SameAnswersTests
{
    private static string Say(string json, Func<string, MediaInfo> read)
    {
        // As JSON, because records with lists in them don't compare what is in the lists.
        try { return JsonSerializer.Serialize(read(json)); }
        catch (JsonException) { return "not readable"; }
    }

    private static void Same(string json) => Assert.Equal(Say(json, OldReader.Parse), Say(json, MediaInfo.Parse));

    [Theory]
    [InlineData("youtube.json")]
    [InlineData("commons.json")]
    [InlineData("archive.json")]
    [InlineData("hls.json")]
    [InlineData("direct.json")]
    public void OnRecordedAnswers(string file) => Same(File.ReadAllText(Path.Combine(AppContext.BaseDirectory, "Recorded", file)));

    /// <summary>Every field of every kind, and of the wrong kind, put together by chance. The same ones every time.</summary>
    [Fact]
    public void OnOddAnswers()
    {
        var read = 0;
        for (var seed = 0; seed < 4000; seed++)
        {
            var json = new Odd(new Random(seed)).Media(0);
            Same(json);
            if (MediaInfo.Parse(json) is { Entries.Count: > 0 } or { Formats.Count: > 0 }) read++;
        }
        // Otherwise this would compare nothing with nothing.
        Assert.InRange(read, 1000, 4000);
    }

    [Fact]
    public void OnNonsense()
    {
        foreach (var json in new[] { "", " ", "{", "[]", "1", "null", "\"x\"", "{}", "{\"a\":NaN}", "{\"title\":\"x\"", "{\"title\":\"x\"} y", "{\"title\":'x'}" }) Same(json);
    }

    [Fact]
    public void HalfAnEmojiNoLongerSpoilsTheAnswer() => Assert.StartsWith("Cut \uFFFD", MediaInfo.Parse("{\"title\":\"Cut \\ud83d\"}").Title);

    private sealed class Odd(Random chance)
    {
        private static readonly string[] Texts = ["", "x", "None", "none", "avc1.64", "mp4a.40.2", "vp9", "mp3", "MP4", "mhtml", "storyboard (low)", "248-sr", "SDR", "HDR10", "is_live", "is_upcoming", "post_live", "not_live",
            "https://a.example/v?a=1&b=2", "HTTP://b.example/ü", "ftp://c.example/", "ytsearch:x", "Generic", "YoutubeTab", "YoutubePlaylist", "Vimeo", "Zoë \"日本\" \\ \n 🙂", "url", "url_transparent", "playlist", "multi_video", "video"];
        private static readonly string[] Numbers = ["0", "-1", "1", "0.1", "29.97", "59.94005994005994", "320", "720", "1280", "1281", "99999", "100000", "1080.7", "123456789012", "1e3", "2.5E-3", "9007199254740993", "-1e18"];
        private readonly StringBuilder _to = new();

        private string One(string[] of) => of[chance.Next(of.Length)];
        private bool Rarely(int of = 12) => chance.Next(of) == 0;

        private void Wrong() => _to.Append(One(["null", "true", "false", "7", "\"text\"", "[]", "{}", "[1,null,\"x\"]", "{\"a\":{\"b\":[1]}}"]));
        private void Text(params string[] of) { if (Rarely()) Wrong(); else _to.Append(JsonSerializer.Serialize(One(of.Length > 0 && !Rarely(4) ? of : Texts))); }
        private void Number() { if (Rarely()) Wrong(); else _to.Append(One(Numbers)); }
        private void Flag() { if (Rarely(4)) Wrong(); else _to.Append(Rarely(3) ? "true" : "false"); }
        private void List(int most, Action one)
        {
            if (Rarely()) { Wrong(); return; }
            _to.Append('[');
            for (int i = 0, n = chance.Next(most + 1); i < n; i++) { if (i > 0) _to.Append(", "); if (Rarely()) Wrong(); else one(); }
            _to.Append(']');
        }
        private void Object(params (string Name, Action Value)[] fields)
        {
            _to.Append('{');
            var first = true;
            foreach (var (name, value) in fields.OrderBy(_ => chance.Next()))
            {
                if (Rarely(3)) continue;
                if (!first) _to.Append(',');
                first = false;
                _to.Append($"\"{name}\" : ");
                value();
            }
            _to.Append('}');
        }

        public string Media(int depth)
        {
            var before = _to.Length;
            Object([
                ("_type", () => Text(depth == 0 ? ["video", "playlist"] : ["url", "url", "video", "playlist"])), ("id", () => Text()), ("title", () => Text()), ("fulltitle", () => Text()), ("playlist_title", () => Text()),
                ("webpage_url", () => Text()), ("original_url", () => Text()), ("url", () => Text()), ("extractor_key", () => Text()), ("ie_key", () => Text()), ("extractor", () => Text()),
                ("uploader", () => Text()), ("channel", () => Text()), ("creator", () => Text()), ("thumbnail", () => Text()), ("duration", Number), ("live_status", () => Text()), ("is_live", Flag), ("description", () => Text()),
                ("thumbnails", () => List(4, () => Object(("url", () => Text("https://a.example/1.jpg", "https://a.example/2.jpg")), ("width", Number), ("height", Number)))),
                ("chapters", () => List(3, () => Object(("title", () => Text()), ("start_time", Number), ("end_time", Number)))),
                ("subtitles", () => { if (Rarely()) Wrong(); else _to.Append("{\"en\":[{\"url\":\"x\"}],\"live_chat\":[],\"zh-Hans\":null}"); }),
                ("formats", () => List(5, () => Object(("format_id", () => Text()), ("format_note", () => Text()), ("ext", () => Text()), ("vcodec", () => Text()), ("acodec", () => Text()), ("height", Number), ("width", Number), ("fps", Number), ("tbr", Number), ("vbr", Number), ("abr", Number),
                    ("filesize", Number), ("filesize_approx", Number), ("language_preference", Number), ("dynamic_range", () => Text()), ("has_drm", Flag), ("url", () => Text())))),
                ("entries", () => { if (depth > 5) _to.Append("[]"); else List(depth == 0 ? 6 : 2, () => Media(depth + 1)); }),
            ]);
            return _to.ToString(before, _to.Length - before);
        }
    }
}
