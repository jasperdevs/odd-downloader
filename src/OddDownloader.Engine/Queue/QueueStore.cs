using System.Text.Json;
using System.Text.Json.Serialization;
using OddDownloader.Engine.Files;

namespace OddDownloader.Engine.Queue;

internal sealed record DoneFile(string Key, string Path);

internal sealed record QueueContent
{
    public List<Job> Jobs { get; set; } = [];
    public List<DoneFile> Done { get; set; } = [];
}

[JsonSourceGenerationOptions(WriteIndented = false, PropertyNamingPolicy = JsonKnownNamingPolicy.CamelCase, UseStringEnumConverter = true,
    DefaultIgnoreCondition = JsonIgnoreCondition.WhenWritingNull, IgnoreReadOnlyProperties = true)]
[JsonSerializable(typeof(QueueContent))]
internal sealed partial class QueueJson : JsonSerializerContext;

/// <summary>Remembers the queue over a restart, and which files are already there.</summary>
internal sealed class QueueStore(string path)
{
    private const int MostDone = 20000;

    public QueueContent Load()
    {
        try
        {
            if (!File.Exists(path)) return new QueueContent();
            return JsonSerializer.Deserialize(File.ReadAllText(path), QueueJson.Default.QueueContent) ?? new QueueContent();
        }
        catch (Exception e) when (e is JsonException or IOException or UnauthorizedAccessException or NotSupportedException)
        {
            // Kept aside, so that nothing is lost for good.
            try { File.Copy(path, path + ".broken", overwrite: true); } catch (Exception f) when (f is IOException or UnauthorizedAccessException) { }
            return new QueueContent();
        }
    }

    public void Save(QueueContent content)
    {
        if (content.Done.Count > MostDone) content.Done.RemoveRange(0, content.Done.Count - MostDone);
        SafeFile.WriteText(path, JsonSerializer.Serialize(content, QueueJson.Default.QueueContent));
    }
}
