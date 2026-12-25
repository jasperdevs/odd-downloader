using OddDownloader.Engine.Media;
using OddDownloader.Engine.Queue;
using OddDownloader.Engine.YtDlp;
using static OddDownloader.UI.Parts;
using Amount = OddDownloader.Engine.Media.Sizes;

namespace OddDownloader.UI;

/// <summary>Sizes, times and choices in words.</summary>
internal static class Words
{
    public static string Size(long bytes) => Amount.Say(bytes, OddSnap.Services.LocalizationService.CurrentCulture);

    /// <summary>"1080p 60 fps · 245 MB".</summary>
    public static string Say(Offer offer, double share)
    {
        var text = (offer.Name ?? offer.Height) is { } height ? height + "p" : T("Original quality");
        if (offer.FramesPerSecond is > 30)
            text += " " + T("{0} fps", offer.FramesPerSecond);
        if (offer.Hdr)
            text += " HDR";
        return text + SizeOf(offer, share);
    }

    private static string SizeOf(Offer offer, double share) =>
        offer.Bytes is { } bytes ? " · " + (offer.SizeIsGuess || share < 1 ? T("about {0}", Size((long)(bytes * share))) : Size(bytes)) : "";

    /// <summary>What can be asked for before anybody knows what a video offers. Only MP4 has a kind that plays everywhere.</summary>
    public static IReadOnlyList<(string Text, (int? Height, bool AnyCodec) Value)> Qualities(VideoKind kind, int? own) =>
    [
        .. kind == VideoKind.Mp4 ? new[] { (T("Best, plays everywhere"), ((int?)null, false)) } : [],
        (T("Best there is"), (null, true)),
        .. ChoiceMaker.UsualHeights.Union(own is { } height ? [height] : []).OrderDescending().Select(h => (h == 2160 ? "2160p (4K)" : h + "p", ((int?)h, false))),
    ];

    public static IReadOnlyList<(string Text, int? Value)> Rates(int? own) =>
        [(T("Best"), null), .. ChoiceMaker.UsualRates.Union(own is { } rate ? [rate] : []).OrderDescending().Select(r => (T("{0} kbit/s", r), (int?)r))];

    public static string Say(AudioKind kind) => kind switch { AudioKind.Original => T("As the site has it"), AudioKind.Opus => "Opus", _ => kind.ToString().ToUpperInvariant() };
    public static string Say(VideoKind kind) => kind == VideoKind.WebM ? "WebM" : kind.ToString().ToUpperInvariant();

    /// <summary>What a download is, or will be: "MP4 · 1080p".</summary>
    public static string Say(Job job, string? extension = null)
    {
        var kind = extension?.TrimStart('.').ToUpperInvariant() is { Length: > 0 } end ? end == "WEBM" ? "WebM" : end == "OPUS" ? "Opus" : end : job.Choice.AudioOnly ? Say(job.Choice.Audio) : Say(job.Choice.Video);
        var text = job.Choice.AudioOnly ? kind + (job.Choice is { AudioRate: { } rate } && ChoiceMaker.HasRate(job.Choice.Audio) ? " · " + T("{0} kbit/s", rate) : "")
            : (job.Height ?? (job.State == JobState.Done ? null : job.Choice.MaxHeight)) is { } height ? $"{kind} · {height}p" : kind;
        if (job.Choice.OnlySubtitles) return T("Subtitles");
        if (job.Choice.Part is not { IsEmpty: false } part) return text;
        return text + " · " + (part.Chapters.Count > 0
            ? part.Chapters.Count == 1 ? part.Chapters[0] : T("{0} chapters", part.Chapters.Count)
            : T("{0} to {1}", Times.Say(part.Start ?? 0), part.End is { } end2 ? Times.Say(end2) : T("the end")));
    }

    /// <summary>Said when a video does not have the size that was asked for, else empty.</summary>
    public static string Missing(int? asked, int? there) => asked is not { } wanted || there is not { } height || height == wanted ? ""
        : height < wanted ? T("There is no {0}p. The best is {1}p.", wanted, height) : height > wanted * 1.02 ? T("There is no {0}p. The smallest is {1}p.", wanted, height) : "";

    /// <summary>The path of a folder, short enough for a button. The end says the most.</summary>
    public static string Short(string path)
    {
        var home = Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);
        if (!OperatingSystem.IsWindows() && home.Length > 1 && path.StartsWith(home, StringComparison.Ordinal)) path = "~" + path[home.Length..];
        const int most = 32;
        if (path.Length <= most) return path;
        var parts = path.Split(System.IO.Path.DirectorySeparatorChar);
        var end = parts[^1];
        for (var i = parts.Length - 2; i > 0 && end.Length + parts[i].Length + parts[0].Length + 4 <= most; i--)
            end = parts[i] + System.IO.Path.DirectorySeparatorChar + end;
        return parts[0] + System.IO.Path.DirectorySeparatorChar + "…" + System.IO.Path.DirectorySeparatorChar + end;
    }

    public static string Say(JobProgress progress)
    {
        if (progress.Note.Length > 0)
            return progress.Note == "again" ? T("Trying again") : T("Getting the helpers");
        switch (progress.Step)
        {
            case Step.Recording: return progress.Bytes == 0 ? T("Waiting for the stream") : $"{T("Recording")} · {Times.Say(Math.Floor(progress.Recorded ?? 0))} · {Size(progress.Bytes)}";
            case Step.Joining: return T("Joining picture and sound");
            case Step.MakingAudio: return T("Making the audio file");
            case Step.WritingDetails: return T("Writing the details into the file");
            case Step.Cutting: return T("Cutting the part out");
            case Step.Converting: return progress.Share is { } done ? T("Converting, {0}", done.ToString("P0", OddSnap.Services.LocalizationService.CurrentCulture)) : T("Converting");
            case Step.Finishing: return T("Finishing");
        }

        var parts = new List<string>();
        if (progress.Share is { } share)
            parts.Add(share.ToString("P0", OddSnap.Services.LocalizationService.CurrentCulture));
        if (progress.Bytes > 0)
            parts.Add(progress.Share is > 0.01 and var known ? T("{0} of {1}", Size(progress.Bytes), Size((long)(progress.Bytes / known))) : Size(progress.Bytes));
        if (progress.BytesPerSecond is > 0 and var speed)
            parts.Add(T("{0}/s", Size((long)speed)));
        if (progress.SecondsLeft is > 0 and < 360000 and var left)
            parts.Add(Left(left));
        // All of it is here, and yt-dlp takes a moment to say so.
        if (progress is { Bytes: > 0, BytesPerSecond: null, SecondsLeft: null, Share: null or > 0.98 }) parts.Add(T("Finishing"));
        return parts.Count > 0 ? string.Join(" · ", parts) : T("Starting");
    }

    private static string Left(double seconds) => seconds switch
    {
        // In steps of five, so that it doesn't flicker.
        < 60 => T("{0} s left", Math.Max(5, Math.Ceiling(seconds / 5) * 5)),
        < 3600 => T("{0} min left", Math.Round(seconds / 60)),
        _ => T("{0} h left", Math.Round(seconds / 3600, 1)),
    };
}
