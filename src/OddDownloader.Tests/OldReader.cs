using System.Text.Json;
using OddDownloader.Engine.Media;

namespace OddDownloader.Tests;

/// <summary>
/// How answers of yt-dlp were read before that moved to Rust. It stays here so that both can be compared on the same
/// answers, and is not part of the app. A change to what is read has to be made in both.
/// </summary>
internal static class OldReader
{
    public static MediaInfo Parse(string json)
    {
        using var document = JsonDocument.Parse(json, new JsonDocumentOptions { MaxDepth = 256 });
        return Read(document.RootElement);
    }

    private static MediaInfo Read(JsonElement root)
    {
        if (root.ValueKind != JsonValueKind.Object) throw new JsonException("Not an object.");

        var type = Text(root, "_type");
        if (type is "playlist" or "multi_video")
        {
            var entries = new List<MediaEntry>();
            ReadEntries(root, entries, depth: 0);

            var title = FirstText(root, "title", "playlist_title", "id");
            return new MediaInfo
            {
                Id = Text(root, "id"),
                Title = title,
                ListTitle = title,
                Link = FirstText(root, "webpage_url", "original_url"),
                Site = SiteName(root),
                Uploader = FirstText(root, "uploader", "channel"),
                Picture = BestPicture(root),
                IsList = true,
                Entries = entries,
            };
        }

        var formats = new List<MediaFormat>();
        var sawProtected = false;
        if (root.TryGetProperty("formats", out var all) && all.ValueKind == JsonValueKind.Array)
        {
            foreach (var item in all.EnumerateArray())
            {
                if (item.ValueKind != JsonValueKind.Object) continue;
                if (Flag(item, "has_drm")) { sawProtected = true; continue; }
                var format = ReadFormat(item);
                if (format is not null) formats.Add(format);
            }
        }

        var chapters = new List<Chapter>();
        if (root.TryGetProperty("chapters", out var marks) && marks.ValueKind == JsonValueKind.Array)
        {
            foreach (var item in marks.EnumerateArray())
            {
                if (item.ValueKind != JsonValueKind.Object) continue;
                var start = Number(item, "start_time");
                var end = Number(item, "end_time");
                var name = Text(item, "title");
                if (start is null || end is null || end <= start || name.Length == 0) continue;
                chapters.Add(new Chapter(name, start.Value, end.Value));
            }
        }

        var languages = new List<string>();
        if (root.TryGetProperty("subtitles", out var subtitles) && subtitles.ValueKind == JsonValueKind.Object)
        {
            foreach (var language in subtitles.EnumerateObject())
                if (language.Name != "live_chat") languages.Add(language.Name);
        }

        return new MediaInfo
        {
            Id = Text(root, "id"),
            Title = FirstText(root, "title", "fulltitle", "id"),
            Link = FirstText(root, "webpage_url", "original_url"),
            Site = SiteName(root),
            Uploader = FirstText(root, "uploader", "channel", "creator"),
            Picture = BestPicture(root),
            Seconds = Number(root, "duration"),
            Live = ReadLive(root),
            Formats = formats,
            Chapters = chapters,
            SubtitleLanguages = languages,
            OnlyProtected = sawProtected && formats.Count == 0,
        };
    }

    /// <summary>
    /// A list holds links to videos, or whole videos (a post with several), or lists again (the tabs of a channel).
    /// </summary>
    private static void ReadEntries(JsonElement list, List<MediaEntry> entries, int depth)
    {
        if (!list.TryGetProperty("entries", out var items) || items.ValueKind != JsonValueKind.Array) return;
        var place = 0;
        foreach (var item in items.EnumerateArray())
        {
            place++;
            // yt-dlp leaves a null where a video of the list could not be read.
            if (item.ValueKind != JsonValueKind.Object) continue;
            var type = Text(item, "_type");
            if (type is "playlist" or "multi_video")
            {
                if (depth < 4) ReadEntries(item, entries, depth + 1);
                continue;
            }

            var isLink = type is "url" or "url_transparent";
            var link = isLink ? FirstText(item, "url", "webpage_url") : "";
            var hasLink = OddDownloader.Engine.Links.LinkReader.TryClean(link, out var clean);
            // A video without a link of its own can only be asked for by its place, and only in the list itself.
            if (!hasLink && depth > 0) continue;

            var key = FirstText(item, "ie_key", "extractor_key");
            entries.Add(new MediaEntry
            {
                Number = entries.Count + 1,
                ListItem = hasLink ? null : place,
                Id = Text(item, "id"),
                Title = FirstText(item, "title", "id"),
                Link = hasLink ? clean : "",
                IsList = isLink && (key.EndsWith("Tab", StringComparison.Ordinal) || key.EndsWith("Playlist", StringComparison.Ordinal)
                    || key.EndsWith("Channel", StringComparison.Ordinal) || key.EndsWith("User", StringComparison.Ordinal)),
                Seconds = Number(item, "duration"),
                Picture = BestPicture(item),
                Uploader = FirstText(item, "uploader", "channel"),
                Site = SiteName(item),
                Live = ReadLive(item),
            });
        }
    }

    private static LiveState ReadLive(JsonElement root) => Text(root, "live_status") switch
    {
        "is_live" => LiveState.LiveNow,
        "is_upcoming" => LiveState.NotStarted,
        "post_live" => LiveState.JustEnded,
        _ => Flag(root, "is_live") ? LiveState.LiveNow : LiveState.No,
    };

    private static string SiteName(JsonElement root)
    {
        var name = FirstText(root, "extractor_key", "ie_key", "extractor");
        return name is "Generic" or "generic" ? "" : name;
    }

    private static string? BestPicture(JsonElement root)
    {
        var single = Text(root, "thumbnail");
        if (IsWebPicture(single)) return single;

        if (!root.TryGetProperty("thumbnails", out var list) || list.ValueKind != JsonValueKind.Array) return null;
        string? best = null;
        double bestWidth = -1;
        foreach (var item in list.EnumerateArray())
        {
            if (item.ValueKind != JsonValueKind.Object) continue;
            var url = Text(item, "url");
            if (!IsWebPicture(url)) continue;
            var width = Number(item, "width") ?? 0;
            // Big enough to look sharp in the list, not so big that it takes long to load.
            var score = width is >= 320 and <= 1280 ? width + 10000 : width;
            if (score >= bestWidth) { bestWidth = score; best = url; }
        }
        return best;
    }

    private static bool IsWebPicture(string url) =>
        url.StartsWith("https://", StringComparison.OrdinalIgnoreCase) || url.StartsWith("http://", StringComparison.OrdinalIgnoreCase);

    internal static string Text(JsonElement item, string name) =>
        item.TryGetProperty(name, out var value) && value.ValueKind == JsonValueKind.String ? value.GetString() ?? "" : "";

    internal static string FirstText(JsonElement item, params string[] names)
    {
        foreach (var name in names)
        {
            var text = Text(item, name);
            if (text.Length > 0) return text;
        }
        return "";
    }

    internal static double? Number(JsonElement item, string name) =>
        item.TryGetProperty(name, out var value) && value.ValueKind == JsonValueKind.Number && value.TryGetDouble(out var number)
            && double.IsFinite(number) ? number : null;

    internal static bool Flag(JsonElement item, string name) =>
        item.TryGetProperty(name, out var value) && value.ValueKind == JsonValueKind.True;

    private static MediaFormat? ReadFormat(JsonElement item)
    {
        var video = Text(item, "vcodec");
        var audio = Text(item, "acodec");
        var extension = Text(item, "ext").ToLowerInvariant();
        var note = Text(item, "format_note");
        var id = Text(item, "format_id");

        // Preview pictures and tables of contents are listed as formats too.
        if (extension is "mhtml" or "mpd" or "m3u8" || note.Contains("storyboard", StringComparison.OrdinalIgnoreCase)) return null;
        // Made bigger by the site itself: there is nothing in it that the smaller one does not have.
        if (id.EndsWith("-sr", StringComparison.Ordinal)) return null;

        var height = Whole(item, "height");

        // "none" means that there is none. Nothing at all means that yt-dlp does not know.
        if (video.Length == 0) video = extension is "mp3" or "m4a" or "aac" or "ogg" or "oga" or "opus" or "flac" or "wav" or "weba" ? "none" : "unknown";
        if (audio.Length == 0) audio = "unknown";
        if (video == "none") video = "";
        if (audio == "none") audio = "";
        if (video.Length == 0 && audio.Length == 0) return null;

        var exact = Number(item, "filesize");
        var guess = Number(item, "filesize_approx");
        var range = Text(item, "dynamic_range");

        return new MediaFormat
        {
            Id = id,
            Extension = extension,
            VideoCodec = video,
            AudioCodec = audio,
            Height = height,
            Width = Whole(item, "width"),
            FramesPerSecond = Number(item, "fps"),
            Bitrate = Positive(Number(item, "tbr")) ?? Sum(Number(item, "vbr"), Number(item, "abr")),
            Bytes = exact is > 0 ? (long)exact.Value : guess is > 0 ? (long)guess.Value : null,
            SizeIsGuess = exact is not > 0,
            Language = (int)Math.Clamp(Number(item, "language_preference") ?? -1, -1000, 1000),
            Hdr = range.Length > 0 && !range.Equals("SDR", StringComparison.OrdinalIgnoreCase),
        };
    }

    private static int? Whole(JsonElement item, string name) =>
        Number(item, name) is { } number and > 0 and < 100000 ? (int)number : null;

    private static double? Positive(double? value) => value is > 0 ? value : null;

    private static double? Sum(double? a, double? b) => a is null && b is null ? null : (a ?? 0) + (b ?? 0);
}
