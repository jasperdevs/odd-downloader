using System.Text.Json.Serialization;
using OddDownloader.Engine.YtDlp;

namespace OddDownloader.Engine.Queue;

/// <summary>One download as the command line shows it. Its names are a promise: more may come, but none goes or changes.</summary>
public sealed record QueueRow
{
    public int Number { get; init; }
    public string Id { get; init; } = "";
    public string State { get; init; } = "";
    public string Title { get; init; } = "";
    public string Link { get; init; } = "";
    public string Folder { get; init; } = "";
    /// <summary>Only while it waits for a time.</summary>
    public DateTimeOffset? StartsAt { get; init; }
    /// <summary>From 0 to 1, while it runs.</summary>
    public double? Progress { get; init; }
    public double? BytesPerSecond { get; init; }
    public double? SecondsLeft { get; init; }
    public IReadOnlyList<string>? Files { get; init; }
    public string? Error { get; init; }
    public string? Message { get; init; }
}

/// <summary>What the command line wants done with the list of the window.</summary>
public sealed record QueueRequest(string What, IReadOnlyList<string> Names, IReadOnlyList<Job>? Jobs = null);

/// <param name="Rows">The downloads it was about.</param>
/// <param name="Unknown">Names that are not in the list.</param>
/// <param name="Problem">Why nothing was done, or null.</param>
public sealed record QueueAnswer(IReadOnlyList<QueueRow> Rows, IReadOnlyList<string> Unknown, string? Problem = null);

[JsonSourceGenerationOptions(PropertyNamingPolicy = JsonKnownNamingPolicy.CamelCase, UseStringEnumConverter = true,
    DefaultIgnoreCondition = JsonIgnoreCondition.WhenWritingNull, IgnoreReadOnlyProperties = true)]
[JsonSerializable(typeof(QueueRequest))]
[JsonSerializable(typeof(QueueAnswer))]
public sealed partial class QueueControlJson : JsonSerializerContext;

/// <summary>
/// The buttons of the window's list as words. The window does it with its own list when it is open. When it is not,
/// the command line does the same with the list on the disk.
/// </summary>
public static class QueueControl
{
    public const string Show = "show", Add = "add", Pause = "pause", Resume = "resume", Remove = "remove", First = "first", Clear = "clear", ClearFailed = "clear-failed", Forget = "forget";

    public static QueueAnswer Do(DownloadQueue queue, QueueRequest request)
    {
        var jobs = queue.Jobs;
        var (unknown, chosen) = (new List<string>(), new List<Job>());
        // All names first: the numbers change as soon as one is gone.
        foreach (var name in request.Names)
        {
            var job = int.TryParse(name, System.Globalization.NumberStyles.None, System.Globalization.CultureInfo.InvariantCulture, out var number) && number >= 1 && number <= jobs.Count
                ? jobs[number - 1] : jobs.FirstOrDefault(j => j.Id == name);
            if (job is null) unknown.Add(name);
            else if (!chosen.Contains(job)) chosen.Add(job);
        }

        var all = request.Names.Count == 0;
        switch (request.What)
        {
            case Show:
                if (all) chosen = [.. jobs];
                break;
            case Add:
                chosen = [.. request.Jobs ?? []];
                queue.Add(chosen);
                break;
            case Pause:
                chosen = [.. (all ? jobs : chosen).Where(j => j.State is JobState.Waiting or JobState.Running)];
                foreach (var job in chosen) queue.Pause(job.Id);
                break;
            case Resume:
                // As the window does: "Resume all" leaves alone what did not work.
                chosen = [.. (all ? jobs : chosen).Where(j => j.State == JobState.Paused || (!all && j.State == JobState.Failed))];
                foreach (var job in chosen) queue.Resume(job.Id);
                break;
            case First:
                chosen = [.. chosen.Where(j => j.State == JobState.Waiting)];
                foreach (var job in Enumerable.Reverse(chosen)) queue.MoveToFront(job.Id);
                break;
            case Remove:
                var gone = Rows(queue, jobs, chosen);
                foreach (var job in chosen) queue.Remove(job.Id);
                return new QueueAnswer(gone, unknown);
            case Clear or ClearFailed:
                var failed = request.What == ClearFailed;
                var over = Rows(queue, jobs, [.. jobs.Where(j => j.State == (failed ? JobState.Failed : JobState.Done))]);
                queue.ClearEnded(failed);
                return new QueueAnswer(over, unknown);
            case Forget:
                queue.ForgetDone();
                return new QueueAnswer([], unknown);
            default:
                return new QueueAnswer([], unknown, "This OddDownloader does not know that yet. Close its window, then try again.");
        }
        return new QueueAnswer(Rows(queue, queue.Jobs, chosen), unknown);
    }

    private static List<QueueRow> Rows(DownloadQueue queue, IReadOnlyList<Job> now, IReadOnlyList<Job> chosen)
    {
        var rows = new List<QueueRow>();
        for (var i = 0; i < now.Count; i++)
        {
            var job = now[i];
            if (!chosen.Any(c => c.Id == job.Id)) continue;
            var progress = queue.Progress(job.Id);
            rows.Add(new QueueRow
            {
                Number = i + 1, Id = job.Id, State = job.State == JobState.Failed ? "problem" : FailureWords.Name(job.State), Title = job.Title, Link = job.Link, Folder = job.Folder,
                StartsAt = queue.IsLater(job) ? job.StartAt : null,
                Progress = progress?.Share, BytesPerSecond = progress?.BytesPerSecond, SecondsLeft = progress?.SecondsLeft,
                Files = job.Files.Count > 0 ? job.Files : null,
                Error = job.Failure is { } kind ? FailureWords.Name(kind) : null,
                Message = job.Failure is { } why ? FailureWords.Sentence(why) : null,
            });
        }
        return rows;
    }
}
