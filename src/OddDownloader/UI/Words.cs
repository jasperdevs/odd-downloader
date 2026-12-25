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
        var text = offer.Height is { } height ? height + "p" : T("Original quality");
        if (offer.FramesPerSecond is > 30)
            text += " " + T("{0} fps", offer.FramesPerSecond);
        if (offer.Hdr)
            text += " HDR";
        return text + SizeOf(offer, share);
    }

    public static string SayAudio(Offer offer, double share)
    {
        var text = offer.Choice.Audio switch
        {
            AudioKind.Mp3 => "MP3",
            AudioKind.M4a => "M4A",
            _ => offer.Codec.Length > 0 ? T("Original ({0})", offer.Codec) : T("Original"),
        };
        return text + SizeOf(offer, share);
    }

    private static string SizeOf(Offer offer, double share) =>
        offer.Bytes is { } bytes ? " · " + (offer.SizeIsGuess || share < 1 ? T("about {0}", Size((long)(bytes * share))) : Size(bytes)) : "";

    /// <summary>For several videos at once, where nobody knows yet what each of them offers.</summary>
    public static (string Text, DownloadChoice Value)[] ListQualities() =>
    [
        (T("Plays everywhere"), new DownloadChoice()),
        (T("Best quality"), new DownloadChoice { AnyCodec = true }),
        .. ChoiceMaker.UsualHeights.Select(h => (T("Up to {0}p", h), new DownloadChoice { MaxHeight = h })),
    ];

    public static string Say(DownloadChoice choice)
    {
        var text = choice.AudioOnly
            ? choice.Audio switch { AudioKind.Mp3 => "MP3", AudioKind.M4a => "M4A", _ => T("Original sound") }
            : choice.MaxHeight is { } height ? T("Up to {0}p", height) : choice.AnyCodec ? T("Best quality") : T("Plays everywhere");
        if (choice.Part is not { IsEmpty: false } part)
            return text;
        return text + " · " + (part.Chapters.Count > 0
            ? part.Chapters.Count == 1 ? part.Chapters[0] : T("{0} chapters", part.Chapters.Count)
            : T("{0} to {1}", Times.Say(part.Start ?? 0), part.End is { } end ? Times.Say(end) : T("the end")));
    }

    public static string Say(JobProgress progress)
    {
        if (progress.Note.Length > 0)
            return T(progress.Note);
        switch (progress.Step)
        {
            case Step.Joining: return T("Joining picture and sound");
            case Step.MakingAudio: return T("Making the audio file");
            case Step.WritingDetails: return T("Writing the details into the file");
            case Step.Cutting: return T("Cutting the part out");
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
        return parts.Count > 0 ? string.Join(" · ", parts) : T("Starting");
    }

    private static string Left(double seconds) => seconds switch
    {
        < 60 => T("less than a minute left"),
        < 90 => T("1 minute left"),
        < 3600 => T("{0} minutes left", Math.Round(seconds / 60)),
        < 5400 => T("1 hour left"),
        _ => T("{0} hours left", Math.Round(seconds / 3600)),
    };
}
