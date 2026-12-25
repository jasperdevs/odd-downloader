namespace OddDownloader.Engine.Media;

public enum AudioKind { Mp3, M4a, Original }

/// <summary>What to get from a link. Saved with a download, so that it can go on after a restart.</summary>
public sealed record DownloadChoice
{
    public bool AudioOnly { get; set; }

    /// <summary>The largest picture wanted, as its shorter side, or null for the best there is.</summary>
    public int? MaxHeight { get; set; }

    /// <summary>Without a <see cref="MaxHeight"/>: the largest picture, also when only newer devices can play it.</summary>
    public bool AnyCodec { get; set; }

    public AudioKind Audio { get; set; } = AudioKind.Mp3;

    /// <summary>Only this part, or null for all of it.</summary>
    public PartChoice? Part { get; set; }
}

/// <summary>A part of a video: from one time to another, or whole chapters.</summary>
public sealed record PartChoice
{
    public double? Start { get; set; }
    public double? End { get; set; }
    public IReadOnlyList<string> Chapters { get; set; } = [];

    public bool IsEmpty => Start is null && End is null && Chapters.Count == 0;
}

/// <summary>One line of the quality list: a choice, and what is known about the file it gives.</summary>
public sealed record Offer
{
    public required DownloadChoice Choice { get; init; }
    public int? Height { get; init; }
    public int? FramesPerSecond { get; init; }
    public string Codec { get; init; } = "";
    public long? Bytes { get; init; }
    public bool SizeIsGuess { get; init; }

    /// <summary>False when the file may not play on older phones, televisions and editors.</summary>
    public bool PlaysEverywhere { get; init; } = true;

    public bool Hdr { get; init; }
}

public static class ChoiceMaker
{
    /// <summary>For a list, where nobody knows yet what each video offers.</summary>
    public static readonly int[] UsualHeights = [2160, 1440, 1080, 720, 480, 360];

    /// <summary>The picture sizes that really exist for this video, tallest first.</summary>
    public static IReadOnlyList<Offer> VideoOffers(MediaInfo info)
    {
        var offers = new List<Offer>();
        if (info.IsList || info.Formats.Count == 0) return offers;

        var audio = BestAudio(info.Formats, preferAac: true);
        // Without sound on its own, a silent picture cannot be given any: yt-dlp takes a file that has both.
        var formats = info.Formats.Any(f => f.HasAudio && !f.HasVideo) || !info.Formats.Any(f => f.HasAudio && f.HasVideo)
            ? info.Formats : [.. info.Formats.Where(f => f.HasAudio)];
        var heights = formats.Where(f => f.HasVideo && f.Size is > 0).Select(f => f.Size!.Value).Distinct().OrderDescending();

        foreach (var height in heights)
        {
            var video = PickVideo(formats, height);
            if (video is null) continue;

            long? bytes = SizeOf(video, info.Seconds);
            var guess = video.SizeIsGuess;
            if (bytes is not null && !video.HasAudio && audio is not null)
            {
                var more = SizeOf(audio, info.Seconds);
                if (more is null) bytes = null;
                else { bytes += more; guess |= audio.SizeIsGuess; }
            }

            offers.Add(new Offer
            {
                Choice = new DownloadChoice { MaxHeight = height },
                Height = height,
                FramesPerSecond = video.FramesPerSecond is > 0 ? (int)Math.Round(video.FramesPerSecond.Value) : null,
                Codec = video.VideoCodecName,
                Bytes = bytes,
                SizeIsGuess = guess || bytes is null,
                PlaysEverywhere = PlaysEverywhere(video),
                Hdr = video.Hdr,
            });
        }

        // A site with one file and no word about its size still has a video to offer.
        if (offers.Count == 0 && info.Formats.Any(f => f.HasVideo))
        {
            var only = info.Formats.Where(f => f.HasVideo).OrderByDescending(f => f.Bitrate ?? 0).First();
            offers.Add(new Offer
            {
                Choice = new DownloadChoice(),
                Codec = only.VideoCodecName,
                Bytes = SizeOf(only, info.Seconds),
                SizeIsGuess = true,
                PlaysEverywhere = PlaysEverywhere(only),
            });
        }

        return offers;
    }

    /// <summary>MP3, M4A and the sound as the site has it.</summary>
    public static IReadOnlyList<Offer> AudioOffers(MediaInfo info)
    {
        var offers = new List<Offer>();
        if (info.IsList)
        {
            foreach (var kind in new[] { AudioKind.Mp3, AudioKind.M4a, AudioKind.Original })
                offers.Add(new Offer { Choice = new DownloadChoice { AudioOnly = true, Audio = kind }, SizeIsGuess = true });
            return offers;
        }

        var hasSound = info.Formats.Any(f => f.HasAudio);
        if (!hasSound && info.Formats.Count > 0) return offers;

        var best = BestAudio(info.Formats, preferAac: false);
        var aac = BestAudio(info.Formats, preferAac: true);

        // MP3 is made here at the best quality setting, which comes to about 230 kbit/s for music.
        long? mp3 = info.Seconds is > 0 ? (long)(info.Seconds.Value * 230_000 / 8) : null;
        offers.Add(new Offer { Choice = new DownloadChoice { AudioOnly = true, Audio = AudioKind.Mp3 }, Codec = "MP3", Bytes = mp3, SizeIsGuess = true });
        offers.Add(new Offer
        {
            Choice = new DownloadChoice { AudioOnly = true, Audio = AudioKind.M4a },
            Codec = "M4A",
            Bytes = aac is { HasVideo: false } ? SizeOf(aac, info.Seconds) : null,
            SizeIsGuess = aac is null || aac.SizeIsGuess || aac.HasVideo || !IsAac(aac),
        });
        offers.Add(new Offer
        {
            Choice = new DownloadChoice { AudioOnly = true, Audio = AudioKind.Original },
            Codec = best is null ? "" : AudioName(best),
            Bytes = best is { HasVideo: false } ? SizeOf(best, info.Seconds) : null,
            SizeIsGuess = best is null || best.SizeIsGuess || best.HasVideo,
        });
        return offers;
    }

    /// <summary>The offer to show first: the tallest one that plays everywhere, up to the height asked for.</summary>
    public static Offer? Suggested(IReadOnlyList<Offer> offers, int? wantedHeight, bool anyCodec = false)
    {
        if (offers.Count == 0) return null;
        if (anyCodec && wantedHeight is null) return offers[0];
        var limit = wantedHeight ?? int.MaxValue;
        return offers.FirstOrDefault(o => (o.Height ?? 0) <= limit && o.PlaysEverywhere)
            ?? offers.FirstOrDefault(o => (o.Height ?? 0) <= limit)
            ?? offers[^1];
    }

    /// <summary>What <see cref="YtDlp.YtDlpArgs"/> makes yt-dlp take for this choice, for the size to expect.</summary>
    public static Offer? Expected(IReadOnlyList<Offer> offers, DownloadChoice choice) =>
        choice.MaxHeight is { } most ? offers.FirstOrDefault(o => o.Height is null || o.Height <= most)
        : (choice.AnyCodec ? null : offers.FirstOrDefault(o => o.PlaysEverywhere && o.Height >= LeastGood)) ?? offers.FirstOrDefault();

    /// <summary>A picture that plays everywhere has to be this large to be taken instead of a larger one that does not.</summary>
    public const int LeastGood = 700;

    /// <summary>How much of the file a part is, for the size shown next to it.</summary>
    public static double PartShare(MediaInfo info, PartChoice? part)
    {
        if (part is null || part.IsEmpty || info.Seconds is not > 0) return 1;
        var total = info.Seconds.Value;
        double wanted;
        if (part.Chapters.Count > 0)
            wanted = info.Chapters.Where(c => part.Chapters.Contains(c.Title)).Sum(c => c.End - c.Start);
        else
            wanted = Math.Min(part.End ?? total, total) - Math.Max(part.Start ?? 0, 0);
        return wanted <= 0 ? 1 : Math.Clamp(wanted / total, 0, 1);
    }

    /// <summary>
    /// The file yt-dlp takes for this height with the sorting OddDownloader asks for:
    /// most frames first, then H.264 before the newer codecs, then the bigger file.
    /// </summary>
    private static MediaFormat? PickVideo(IReadOnlyList<MediaFormat> formats, int height) => formats
        .Where(f => f.HasVideo && f.Size == height)
        .OrderByDescending(f => Math.Round(f.FramesPerSecond ?? 0))
        .ThenByDescending(f => f.PlaysEverywhere)
        .ThenByDescending(f => f.Bytes ?? 0)
        .ThenByDescending(f => f.Bitrate ?? 0)
        .FirstOrDefault();

    private static MediaFormat? BestAudio(IReadOnlyList<MediaFormat> formats, bool preferAac)
    {
        var alone = formats.Where(f => f.HasAudio && !f.HasVideo).ToList();
        var pool = alone.Count > 0 ? alone : formats.Where(f => f.HasAudio).ToList();
        if (pool.Count == 0) return null;
        var original = pool.OrderByDescending(f => f.Language);
        return (preferAac ? original.ThenByDescending(IsAac) : original).ThenByDescending(f => f.Bytes ?? 0).ThenByDescending(f => f.Bitrate ?? 0).First();
    }

    /// <summary>When the site does not say what is inside, the kind of file tells the most.</summary>
    private static bool PlaysEverywhere(MediaFormat format) => format.PlaysEverywhere
        || format.VideoCodecName.Length == 0 && format.Extension is "mp4" or "m4v" or "";

    private static bool IsAac(MediaFormat format) =>
        format.AudioCodec.StartsWith("mp4a", StringComparison.OrdinalIgnoreCase) || format.AudioCodec.StartsWith("aac", StringComparison.OrdinalIgnoreCase);

    private static string AudioName(MediaFormat format) => format.AudioCodec.ToLowerInvariant() switch
    {
        var c when c.StartsWith("opus") => "Opus",
        var c when c.StartsWith("mp4a") || c.StartsWith("aac") => "AAC",
        var c when c.StartsWith("mp3") => "MP3",
        var c when c.StartsWith("vorbis") => "Vorbis",
        var c when c.StartsWith("flac") => "FLAC",
        var c when c.StartsWith("ac-3") || c.StartsWith("ec-3") => "Dolby",
        _ => "",
    };

    private static long? SizeOf(MediaFormat format, double? seconds)
    {
        if (format.Bytes is > 0) return format.Bytes;
        if (format.Bitrate is > 0 && seconds is > 0) return (long)(format.Bitrate.Value * 1000 / 8 * seconds.Value);
        return null;
    }
}
