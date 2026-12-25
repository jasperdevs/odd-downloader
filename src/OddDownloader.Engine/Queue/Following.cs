using System.Text.Json;
using System.Text.Json.Serialization;
using OddDownloader.Engine.Files;
using OddDownloader.Engine.Media;
using OddDownloader.Engine.YtDlp;

namespace OddDownloader.Engine.Queue;

/// <summary>A playlist or a channel whose new videos come by themselves.</summary>
public sealed record Followed
{
    public required string Id { get; init; }
    public required string Link { get; init; }
    public string Title { get; init; } = "";
    public required DownloadChoice Choice { get; init; }
    public required string Folder { get; init; }

    /// <summary>What was in it already, so that only new ones come.</summary>
    public IReadOnlyList<string> Seen { get; init; } = [];
    public DateTimeOffset? LookedAt { get; init; }

    /// <summary>Why the last look did not work, or null.</summary>
    public FailureKind? Problem { get; init; }
}

internal sealed record FollowedContent
{
    public List<Followed> Lists { get; set; } = [];
}

[JsonSourceGenerationOptions(PropertyNamingPolicy = JsonKnownNamingPolicy.CamelCase, UseStringEnumConverter = true, DefaultIgnoreCondition = JsonIgnoreCondition.WhenWritingNull, IgnoreReadOnlyProperties = true)]
[JsonSerializable(typeof(FollowedContent))]
internal sealed partial class FollowingJson : JsonSerializerContext;

/// <summary>
/// The lists that are followed. They are read from the disk every time, because the window and the command line change
/// the same ones.
/// </summary>
public sealed class Following(string dataFolder, TimeProvider? clock = null)
{
    /// <summary>Often enough for a video of today, and seldom enough for any site.</summary>
    public static readonly TimeSpan Between = TimeSpan.FromHours(6);

    private readonly TimeProvider _clock = clock ?? TimeProvider.System;
    private readonly string _path = Path.Combine(dataFolder, "following.json");
    private readonly Lock _lock = new();
    private readonly SemaphoreSlim _looking = new(1, 1);

    /// <summary>On any thread.</summary>
    public event Action? Changed;

    public IReadOnlyList<Followed> All { get { lock (_lock) return Load().Lists; } }

    public bool Has(string link) => All.Any(f => f.Link == link);

    /// <summary>From now on what is new in this list comes. What is in it today is known.</summary>
    public Followed Add(MediaInfo list, DownloadChoice choice, string folder)
    {
        var one = new Followed
        {
            Id = Guid.NewGuid().ToString("N")[..12], Link = list.Link, Title = list.ListTitle.Length > 0 ? list.ListTitle : list.Link, Choice = choice with { Part = null }, Folder = folder,
            Seen = [.. list.Entries.Where(IsThere).Select(Name)], LookedAt = _clock.GetUtcNow(),
        };
        Change(all => { all.RemoveAll(f => f.Link == one.Link); all.Add(one); });
        return one;
    }

    public void Remove(string id) => Change(all => all.RemoveAll(f => f.Id == id));

    /// <summary>Looks at those whose time has come, or at all of them, and returns the downloads for what is new.</summary>
    public async Task<IReadOnlyList<Job>> LookAsync(Fetcher fetcher, DownloadQueue queue, bool all, CancellationToken stop)
    {
        var jobs = new List<Job>();
        var asked = 0;
        await _looking.WaitAsync(stop).ConfigureAwait(false);
        try
        {
            foreach (var one in All)
            {
                if (!all && one.LookedAt is { } at && _clock.GetUtcNow() - at < Between) continue;
                // One after the other with a breath between them. Many at once look like an attack.
                if (asked++ > 0) await Task.Delay(TimeSpan.FromSeconds(3), _clock, stop).ConfigureAwait(false);
                try
                {
                    var info = await fetcher.LookUpAsync(one.Link, true, queue.Options, stop).ConfigureAwait(false);
                    var seen = one.Seen.ToHashSet(StringComparer.Ordinal);
                    var fresh = info.Entries.Where(e => IsThere(e) && !seen.Contains(Name(e))).ToList();
                    var made = queue.MakeJobs(info, fresh, one.Choice).Select(job => job with { Folder = one.Folder, ListNumber = null, ListCount = null })
                        .Where(job => queue.AlreadyThere(job.Key) is null && !queue.IsQueued(job.Key)).ToList();
                    // Noted before they are downloaded: whoever removes one from the list does not get it again.
                    Replace(one with { Seen = [.. one.Seen, .. fresh.Select(Name)], LookedAt = _clock.GetUtcNow(), Problem = null });
                    jobs.AddRange(made);
                }
                catch (FetchException e) { Replace(one with { LookedAt = _clock.GetUtcNow(), Problem = e.Failure.Kind }); }
            }
        }
        finally { _looking.Release(); }
        return jobs;
    }

    private static bool IsThere(MediaEntry entry) => entry.Live is not (LiveState.LiveNow or LiveState.NotStarted);
    private static string Name(MediaEntry entry) => entry.Id.Length > 0 ? entry.Id : entry.Link;

    /// <summary>Unless it was removed meanwhile.</summary>
    private void Replace(Followed one) => Change(all => { var at = all.FindIndex(f => f.Id == one.Id); if (at >= 0) all[at] = one; });

    private void Change(Action<List<Followed>> change)
    {
        lock (_lock)
        {
            var content = Load();
            change(content.Lists);
            try { SafeFile.WriteText(_path, JsonSerializer.Serialize(content, FollowingJson.Default.FollowedContent)); }
            catch (Exception e) when (e is IOException or UnauthorizedAccessException) { /* It looks again the next time. */ }
        }
        Changed?.Invoke();
    }

    private FollowedContent Load()
    {
        try { return File.Exists(_path) ? JsonSerializer.Deserialize(File.ReadAllText(_path), FollowingJson.Default.FollowedContent) ?? new() : new(); }
        catch (Exception e) when (e is JsonException or IOException or UnauthorizedAccessException or NotSupportedException)
        {
            try { File.Copy(_path, _path + ".broken", overwrite: true); } catch (Exception f) when (f is IOException or UnauthorizedAccessException) { }
            return new();
        }
    }
}
