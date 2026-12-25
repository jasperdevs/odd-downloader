using System.Text.Json;
using Odd.Core;
using Core = Odd.Core.Engine;

namespace OddDownloader.Engine.Media;

/// <summary>What a link leads to, as yt-dlp describes it with <c>--dump-single-json</c>.</summary>
public sealed record MediaInfo
{
    public string Id { get; init; } = "";
    public string Title { get; init; } = "";
    public string Link { get; init; } = "";
    public string Site { get; init; } = "";
    public string Uploader { get; init; } = "";
    public string? Picture { get; init; }
    public double? Seconds { get; init; }
    public LiveState Live { get; init; }
    public bool IsList { get; init; }
    public string ListTitle { get; init; } = "";
    public IReadOnlyList<MediaEntry> Entries { get; init; } = [];
    public IReadOnlyList<MediaFormat> Formats { get; init; } = [];
    public IReadOnlyList<Chapter> Chapters { get; init; } = [];
    public IReadOnlyList<string> SubtitleLanguages { get; init; } = [];

    /// <summary>True when every format is protected. OddDownloader does not get around that.</summary>
    public bool OnlyProtected { get; init; }

    /// <summary>
    /// Reads what yt-dlp says about a link. That happens in Rust (core/engine/src/media.rs): the answers are up to several
    /// MB, and a list of 5,000 videos is there three times as fast. It writes the fields in the order in which they are read here.
    /// </summary>
    /// <exception cref="JsonException">It is not what yt-dlp writes.</exception>
    public static MediaInfo Parse(string json)
    {
        try { return Core.Run("read_media", new Ask().Text(json), Read); }
        catch (EngineException e) { throw new JsonException(e.Message, e); }
    }

    private static MediaInfo Read(ref Answer answer)
    {
        if (answer.Yes())
        {
            var list = new MediaInfo { IsList = true, Id = answer.Text(), Link = answer.Text(), Site = answer.Text(), Title = answer.Text(), Uploader = answer.Text(), Picture = MaybeText(ref answer) };
            var entries = new List<MediaEntry>();
            answer.List((ref Answer a) => ReadEntry(ref a, entries));
            return list with { ListTitle = list.Title, Entries = entries };
        }
        return new MediaInfo
        {
            Id = answer.Text(), Link = answer.Text(), Site = answer.Text(), Title = answer.Text(), Uploader = answer.Text(), Picture = MaybeText(ref answer),
            Seconds = Maybe(ref answer),
            Live = (LiveState)answer.Number(),
            OnlyProtected = answer.Yes(),
            Formats = answer.List(MediaFormat.Read),
            Chapters = answer.List((ref Answer a) => new Chapter(a.Text(), a.Decimal(), a.Decimal())),
            SubtitleLanguages = answer.List((ref Answer a) => a.Text()),
        };
    }

    private static bool ReadEntry(ref Answer answer, List<MediaEntry> entries)
    {
        var (place, depth) = ((int)answer.Number(), answer.Number());
        var entry = new MediaEntry
        {
            Id = answer.Text(), Title = answer.Text(), Link = answer.Text(), IsList = answer.Yes(), Picture = MaybeText(ref answer), Uploader = answer.Text(), Site = answer.Text(),
            Live = (LiveState)answer.Number(),
            Seconds = Maybe(ref answer),
        };
        var hasLink = Links.LinkReader.TryClean(entry.Link, out var clean);
        // A video without a link of its own can only be asked for by its place, and only in the list itself.
        if (hasLink || depth == 0) entries.Add(entry with { Number = entries.Count + 1, ListItem = hasLink ? null : place, Link = clean });
        return hasLink;
    }

    private static string? MaybeText(ref Answer answer) => answer.Text() is { Length: > 0 } text ? text : null;

    internal static double? Maybe(ref Answer answer) => answer.Yes() ? answer.Decimal() : null;
}

public enum LiveState { No, LiveNow, NotStarted, JustEnded }

public sealed record Chapter(string Title, double Start, double End);

/// <summary>One video of a playlist, channel, thread or post.</summary>
public sealed record MediaEntry
{
    public int Number { get; init; }

    /// <summary>Its place in the list, for a video that has no link of its own: one of several in a post.</summary>
    public int? ListItem { get; init; }

    /// <summary>True for a list inside a list, such as the Shorts of a channel.</summary>
    public bool IsList { get; init; }

    public string Id { get; init; } = "";
    public string Title { get; init; } = "";
    public string Link { get; init; } = "";
    public string Site { get; init; } = "";
    public string Uploader { get; init; } = "";
    public string? Picture { get; init; }
    public double? Seconds { get; init; }
    public LiveState Live { get; init; }
}

/// <summary>One of the files a site offers for a video.</summary>
public sealed record MediaFormat
{
    public string Id { get; init; } = "";
    public string Extension { get; init; } = "";
    public string VideoCodec { get; init; } = "";
    public string AudioCodec { get; init; } = "";
    public int? Height { get; init; }
    public int? Width { get; init; }

    /// <summary>The shorter side, which is what "1080p" means, also for a video that stands upright.</summary>
    public int? Size => Width is > 0 && Height is > 0 ? Math.Min(Width.Value, Height.Value) : Height;
    public double? FramesPerSecond { get; init; }
    public double? Bitrate { get; init; }
    public long? Bytes { get; init; }
    public bool SizeIsGuess { get; init; }
    public bool Hdr { get; init; }

    /// <summary>How much yt-dlp prefers this language: the original one before a dubbed one.</summary>
    public int Language { get; init; } = -1;

    public bool HasVideo => VideoCodec.Length > 0;
    public bool HasAudio => AudioCodec.Length > 0;

    /// <summary>H.264 plays on every phone, television and editor of the last fifteen years.</summary>
    public bool PlaysEverywhere => VideoCodec.StartsWith("avc", StringComparison.OrdinalIgnoreCase)
        || VideoCodec.StartsWith("h264", StringComparison.OrdinalIgnoreCase);

    public string VideoCodecName => VideoCodec.ToLowerInvariant() switch
    {
        var c when c.StartsWith("avc") || c.StartsWith("h264") => "H.264",
        var c when c.StartsWith("av01") || c.StartsWith("av1") => "AV1",
        var c when c.StartsWith("vp09") || c.StartsWith("vp9") => "VP9",
        var c when c.StartsWith("hev") || c.StartsWith("hvc") || c.StartsWith("h265") => "H.265",
        var c when c.StartsWith("vp8") => "VP8",
        _ => "",
    };

    internal static MediaFormat Read(ref Answer answer) => new()
    {
        Id = answer.Text(), Extension = answer.Text(), VideoCodec = answer.Text(), AudioCodec = answer.Text(),
        Height = (int?)MediaInfo.Maybe(ref answer),
        Width = (int?)MediaInfo.Maybe(ref answer),
        FramesPerSecond = MediaInfo.Maybe(ref answer),
        Bitrate = MediaInfo.Maybe(ref answer),
        Bytes = (long?)MediaInfo.Maybe(ref answer),
        SizeIsGuess = answer.Yes(),
        Hdr = answer.Yes(),
        Language = (int)answer.Number(),
    };
}
