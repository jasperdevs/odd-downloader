using System.Text.Json;
using System.Text.Json.Serialization;
using OddDownloader.Engine.Files;
using OddDownloader.Engine.Media;
using OddDownloader.Engine.YtDlp;

namespace OddDownloader.Engine.Queue;

/// <summary>A link that was given and is not in the list of downloads yet.</summary>
public sealed record OpenLink
{
    public required string Link { get; init; }

    /// <summary>Downloaded as soon as it is known, with these choices. Null when the person decides first.</summary>
    public DownloadChoice? Choice { get; init; }
    public DateTimeOffset? StartAt { get; init; }
    public bool WholeList { get; init; }

    /// <summary>One of many that came together.</summary>
    public bool Together { get; init; }

    /// <summary>It is still in the box for many links, and nobody has pressed Download.</summary>
    public bool Draft { get; init; }

    /// <summary>What went wrong with it, or null.</summary>
    public Failure? Problem { get; init; }
}

[JsonSourceGenerationOptions(PropertyNamingPolicy = JsonKnownNamingPolicy.CamelCase, UseStringEnumConverter = true, DefaultIgnoreCondition = JsonIgnoreCondition.WhenWritingNull, IgnoreReadOnlyProperties = true)]
[JsonSerializable(typeof(List<OpenLink>))]
internal sealed partial class OpenLinksJson : JsonSerializerContext;

/// <summary>Keeps the links that are still being looked at, so that none is lost when the window closes or the computer goes off.</summary>
public sealed class OpenLinks(string dataFolder)
{
    private readonly string _path = Path.Combine(dataFolder, "links.json");
    private string? _written;

    public IReadOnlyList<OpenLink> Load()
    {
        try
        {
            return File.Exists(_path) ? [.. (JsonSerializer.Deserialize(File.ReadAllText(_path), OpenLinksJson.Default.ListOpenLink) ?? []).Where(l => !string.IsNullOrWhiteSpace(l?.Link))] : [];
        }
        catch (Exception e) when (e is JsonException or IOException or UnauthorizedAccessException or NotSupportedException) { return []; }
    }

    public void Save(IEnumerable<OpenLink> links)
    {
        var text = JsonSerializer.Serialize([.. links], OpenLinksJson.Default.ListOpenLink);
        if (text == _written || _written is null && text == "[]" && !File.Exists(_path)) return;
        try { SafeFile.WriteText(_path, text); _written = text; }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException) { /* The next change writes it again. */ }
    }
}
