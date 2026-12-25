using System.Globalization;
using System.Text.Json;

namespace OddDownloader.Engine.YtDlp;

public enum Step { Loading, Joining, MakingAudio, WritingDetails, Cutting, Converting, Finishing, Recording }

/// <summary>One line of progress from yt-dlp.</summary>
public readonly record struct LoadLine(bool Finished, long Bytes, long? Total, double? BytesPerSecond, double? SecondsLeft, int? Piece, int? Pieces);

/// <summary>A finished file, as yt-dlp named it in the work folder, and what the real name is made of.</summary>
public sealed record FinishedFile(string Path, string Title, string SectionTitle, double? SectionStart, double? SectionEnd, string Id, int? ListNumber)
{
    public string Author { get; init; } = "";

    /// <summary>The day it was put on the site, as 20261224, or empty.</summary>
    public string Date { get; init; } = "";
    public string Site { get; init; } = "";

    /// <summary>The shorter side of the picture, which is what "1080p" means.</summary>
    public int? Size { get; init; }
}

/// <summary>Reads the lines OddDownloader asked yt-dlp to write. See <see cref="YtDlpArgs.Download"/>.</summary>
public static class OutputReader
{
    public static bool TryLoad(string line, out LoadLine load)
    {
        load = default;
        if (!line.StartsWith(YtDlpArgs.ProgressMark + "\t", StringComparison.Ordinal)) return false;
        var parts = line.Split('\t');
        if (parts.Length < 9) return false;

        var total = Whole(parts[3]) ?? Whole(parts[4]);
        load = new LoadLine(
            Finished: parts[1] == "finished",
            Bytes: Whole(parts[2]) ?? 0,
            Total: total is > 0 ? total : null,
            BytesPerSecond: Number(parts[5]) is { } speed and > 0 ? speed : null,
            SecondsLeft: Number(parts[6]) is { } left and >= 0 ? left : null,
            Piece: (int?)Whole(parts[7]),
            Pieces: (int?)Whole(parts[8]));
        return true;
    }

    public static bool TryStep(string line, out Step step, out bool started)
    {
        step = Step.Finishing;
        started = false;
        if (!line.StartsWith(YtDlpArgs.StepMark + "\t", StringComparison.Ordinal)) return false;
        var parts = line.Split('\t');
        if (parts.Length < 3) return false;

        started = parts[2] == "started";
        step = parts[1] switch
        {
            "Merger" => Step.Joining,
            "ExtractAudio" or "FFmpegExtractAudio" => Step.MakingAudio,
            "VideoConvertor" or "VideoRemuxer" => Step.Converting,
            "Metadata" or "EmbedThumbnail" or "EmbedSubtitle" or "FFmpegMetadata" or "FFmpegEmbedSubtitle" or "ThumbnailsConvertor" => Step.WritingDetails,
            "ModifyChapters" or "SplitChapters" => Step.Cutting,
            _ => Step.Finishing,
        };
        return true;
    }

    public static bool TryFile(string line, out FinishedFile? file)
    {
        file = null;
        if (!line.StartsWith(YtDlpArgs.FileMark + "\t", StringComparison.Ordinal)) return false;
        var parts = line.Split('\t');
        if (parts.Length < 8) return false;

        var path = Text(parts[1]);
        if (path.Length == 0) return false;
        file = new FinishedFile(path, Text(parts[2]), Text(parts[3]), JsonNumber(parts[4]), JsonNumber(parts[5]), Text(parts[6]), (int?)JsonNumber(parts[7]));
        // Those of an older version end here.
        if (parts.Length >= 13)
            file = file with { Author = Text(parts[8]), Date = Text(parts[9]), Site = Text(parts[10]), Size = JsonNumber(parts[11]) is > 0 and var width && JsonNumber(parts[12]) is > 0 and var height ? Media.ChoiceMaker.NameOf((int)width, (int)height) : null };
        return true;
    }

    /// <summary>The fields were written as JSON, so that any title survives any console: only plain letters are used.</summary>
    private static string Text(string json)
    {
        if (json == YtDlpArgs.Missing || json == "null") return "";
        try
        {
            using var document = JsonDocument.Parse(json);
            return document.RootElement.ValueKind switch
            {
                JsonValueKind.String => document.RootElement.GetString() ?? "",
                JsonValueKind.Number => document.RootElement.GetRawText(),
                _ => "",
            };
        }
        catch (JsonException)
        {
            return "";
        }
    }

    private static double? JsonNumber(string json) =>
        double.TryParse(json, NumberStyles.Float, CultureInfo.InvariantCulture, out var number) && double.IsFinite(number) ? number : null;

    private static long? Whole(string text) => Number(text) is { } number and >= 0 and < 1e18 ? (long)number : null;

    private static double? Number(string text) =>
        text != YtDlpArgs.Missing && double.TryParse(text, NumberStyles.Float, CultureInfo.InvariantCulture, out var number) && double.IsFinite(number) ? number : null;
}

/// <summary>
/// Turns the progress of several files (picture, then sound) into one bar that only moves forward.
/// </summary>
public sealed class ProgressMeter(long? expectedBytes)
{
    private long _done;
    private long _current;
    private long? _currentTotal;
    private double _shown;

    public long Bytes => _done + _current;

    public double? BytesPerSecond { get; private set; }
    public double? SecondsLeft { get; private set; }

    /// <summary>From 0 to 1, or null when nobody knows how much there is.</summary>
    public double? Share { get; private set; }

    public void Add(LoadLine line)
    {
        // The count starts again: the next file has begun.
        if (line.Bytes < _current && !line.Finished)
        {
            _done += Math.Max(_current, _currentTotal ?? 0);
            _current = 0;
        }

        _current = line.Bytes;
        _currentTotal = line.Total;
        BytesPerSecond = line.Finished ? null : line.BytesPerSecond;

        if (line.Finished)
        {
            _done += Math.Max(_current, 0);
            _current = 0;
            _currentTotal = null;
        }

        var known = _done + (_currentTotal ?? _current);
        long? total = expectedBytes is > 0 ? Math.Max(expectedBytes.Value, known) : _currentTotal is > 0 ? known : null;
        if (total is > 0)
        {
            // Just under full until the file is really in place.
            var share = Math.Min(0.99, (double)Bytes / total.Value);
            _shown = Math.Max(_shown, share);
            Share = _shown;
            var left = total.Value - Bytes;
            SecondsLeft = BytesPerSecond is > 0 && left > 0 ? left / BytesPerSecond.Value : line.Finished ? null : line.SecondsLeft;
        }
        else
        {
            Share = null;
            SecondsLeft = null;
        }
    }
}
