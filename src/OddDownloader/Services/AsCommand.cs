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
        var words = new List<string> { job.Link };
        var choice = job.Choice;
        if (job.ListItem is { } item) words.AddRange(["--items", item.ToString(CultureInfo.InvariantCulture)]);
        if (choice.AudioOnly) words.AddRange(["--audio", choice.Audio.ToString().ToLowerInvariant()]);
        else if (choice.MaxHeight is { } height) words.AddRange(["--quality", height.ToString(CultureInfo.InvariantCulture)]);
        else if (choice.AnyCodec) words.AddRange(["--quality", "best"]);
        if (choice.Part is { IsEmpty: false } part)
        {
            foreach (var chapter in part.Chapters) words.AddRange(["--chapter", chapter]);
            if (part.Chapters.Count == 0 && part.Start is { } from) words.AddRange(["--from", Exact(from)]);
            if (part.Chapters.Count == 0 && part.End is { } to) words.AddRange(["--to", Exact(to)]);
        }
        if (job.Folder != usualFolder) words.AddRange(["--output", job.Folder]);
        return words;
    }

    /// <summary>1:20 when it is a whole second, else 80.5.</summary>
    private static string Exact(double seconds) => seconds == Math.Floor(seconds) ? Times.Say(seconds) : seconds.ToString("0.###", CultureInfo.InvariantCulture);
}
