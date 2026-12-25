using System.Text.Json.Serialization;
using OddDownloader.Engine.Queue;

namespace OddDownloader.Cli;

// What --json writes. These names are a promise: more may come, but none goes, changes, or means something else.
// docs/COMMANDS.md lists them, and a test compares.

/// <summary>One file, or one link that did not work.</summary>
internal sealed record GotRow
{
    public string Link { get; init; } = "";
    public string? Title { get; init; }
    public string? Output { get; init; }
    public long? Bytes { get; init; }
    public double? Seconds { get; init; }
    public bool? AlreadyThere { get; init; }
    public string? Error { get; init; }
    public string? Message { get; init; }
    public string? Detail { get; init; }
}

/// <summary>What --dry-run would get.</summary>
internal sealed record PlanRow
{
    public string Link { get; init; } = "";
    public string Title { get; init; } = "";
    public string Folder { get; init; } = "";
    public string Quality { get; init; } = "";
    public long? Bytes { get; init; }
    public double? Seconds { get; init; }
    public bool AlreadyThere { get; init; }
}

internal sealed record InfoRow
{
    public string Link { get; init; } = "";
    public string? Title { get; init; }
    public string? Site { get; init; }
    public string? By { get; init; }
    public double? Seconds { get; init; }
    public string? Live { get; init; }
    public IReadOnlyList<VideoRow>? Videos { get; init; }
    public IReadOnlyList<QualityRow>? Qualities { get; init; }
    public IReadOnlyList<ChapterRow>? Chapters { get; init; }
    public IReadOnlyList<string>? Subtitles { get; init; }
    public string? Error { get; init; }
    public string? Message { get; init; }
    public string? Detail { get; init; }
}

internal sealed record VideoRow(int Number, string Title, string Link, double? Seconds);
internal sealed record QualityRow(int? Height, int? FramesPerSecond, string Codec, long? Bytes, bool PlaysEverywhere);
internal sealed record ChapterRow(string Title, double Start, double End);
internal sealed record FoundRow(int Number, string Title, string Link, string? By, double? Seconds, string? Picture);
internal sealed record FollowRow(int Number, string Title, string Link, string Folder, DateTimeOffset? LookedAt, string? Error, string? Message);
internal sealed record PresetRow(string Name, string Kind, string Quality, string Format, string Folder);
internal sealed record SettingRow(string Name, string Value, string Title, string Values);
internal sealed record PartRow(string Name, string? Version, string? Before, string? Newest, bool? IsNew);

[JsonSourceGenerationOptions(PropertyNamingPolicy = JsonKnownNamingPolicy.CamelCase, DefaultIgnoreCondition = JsonIgnoreCondition.WhenWritingNull)]
[JsonSerializable(typeof(GotRow))]
[JsonSerializable(typeof(PlanRow))]
[JsonSerializable(typeof(InfoRow))]
[JsonSerializable(typeof(QueueRow))]
[JsonSerializable(typeof(FoundRow))]
[JsonSerializable(typeof(FollowRow))]
[JsonSerializable(typeof(PresetRow))]
[JsonSerializable(typeof(SettingRow))]
[JsonSerializable(typeof(PartRow))]
internal sealed partial class Rows : JsonSerializerContext;
