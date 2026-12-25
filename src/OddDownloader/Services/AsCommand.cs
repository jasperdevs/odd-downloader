using System.Globalization;
using Odd.Commands;
using OddDownloader.Engine.Media;
using OddDownloader.Engine.Queue;

namespace OddDownloader.Services;

/// <summary>"Copy as command": a download as the line that gets the same thing again.</summary>
internal static class AsCommand
{
    public const string Program = "odddownloader";

    public static string Line(Job job, string usualFolder) => Quoting.Line(Program, Words(job, usualFolder));

    internal static IReadOnlyList<string> Words(Job job, string usualFolder)
    {
        var choice = job.Choice;
        var kind = (choice.AudioOnly ? choice.Audio.ToString() : choice.Video.ToString()).ToLowerInvariant();
        string[] rate = choice is { AudioOnly: true, AudioRate: { } bits } ? ["--audio-quality", bits.ToString(CultureInfo.InvariantCulture)] : [];
        if (job.Source is { } file) return ["convert", file, "--to", kind, .. rate];
        var words = new List<string> { job.Link };
        if (job.ListItem is { } item) words.AddRange(["--items", item.ToString(CultureInfo.InvariantCulture)]);
        if (choice.OnlySubtitles) words.Add("--only-subtitles");
        else if (choice.AudioOnly) words.AddRange(["--audio", kind, .. rate]);
        else if (choice.MaxHeight is { } height) words.AddRange(["--quality", height.ToString(CultureInfo.InvariantCulture)]);
        else if (choice.AnyCodec) words.AddRange(["--quality", "best"]);
        if (choice is { AudioOnly: false, OnlySubtitles: false, Video: not VideoKind.Mp4 }) words.AddRange(["--format", kind]);
        if (choice.Sponsors != SponsorParts.Keep) words.AddRange(["--sponsors", choice.Sponsors.ToString().ToLowerInvariant()]);
        if (choice.SoundLanguage.Length > 0) words.AddRange(["--audio-language", choice.SoundLanguage]);
        if (choice.Part is { IsEmpty: false } part)
        {
            foreach (var chapter in part.Chapters) words.AddRange(["--chapter", chapter]);
            if (part.Chapters.Count == 0 && part.Start is { } from) words.AddRange(["--from", Exact(from)]);
            if (part.Chapters.Count == 0 && part.End is { } to) words.AddRange(["--to", Exact(to)]);
        }
        if (job.Folder != usualFolder) words.AddRange(["--output", job.Folder]);
        if (choice.More.Count > 0) words.AddRange(["--", .. choice.More]);
        return words;
    }

    /// <summary>1:20 when it is a whole second, else 80.5.</summary>
    private static string Exact(double seconds) => seconds == Math.Floor(seconds) ? Times.Say(seconds) : seconds.ToString("0.###", CultureInfo.InvariantCulture);
}
