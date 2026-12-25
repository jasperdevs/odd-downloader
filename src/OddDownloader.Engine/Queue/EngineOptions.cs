using OddDownloader.Engine.Media;

namespace OddDownloader.Engine.Queue;

/// <summary>What the person chose in the settings, as far as the engine cares.</summary>
public sealed record EngineOptions
{
    public required string Folder { get; init; }
    public int AtOnce { get; init; } = 2;

    /// <summary>Bytes per second for each download, or null for no limit.</summary>
    public long? SpeedLimit { get; init; }

    public bool Details { get; init; } = true;
    public bool Chapters { get; init; } = true;
    public bool Cover { get; init; } = true;
    public bool Subtitles { get; init; }
    public IReadOnlyList<string> SubtitleLanguages { get; init; } = ["en"];

    /// <summary>A folder of its own for each list, with the videos numbered.</summary>
    public bool ListFolders { get; init; } = true;

    /// <summary>Off until the person turns it on. The browser whose sign-ins yt-dlp may read.</summary>
    public string? SignInBrowser { get; init; }

    /// <summary>Try yt-dlp's daily build when a site has changed and the monthly one cannot cope yet.</summary>
    public bool DailyWhenNeeded { get; init; } = true;

    /// <summary>More options for yt-dlp, from the command line. Only those that <see cref="YtDlp.PassedOn"/> lets through.</summary>
    public IReadOnlyList<string> More { get; init; } = [];
}

public enum JobState { Waiting, Running, Paused, Done, Failed }

/// <summary>One download: what was asked for, and how far it is.</summary>
public sealed record Job
{
    public required string Id { get; init; }
    public required string Link { get; init; }
    public int? ListItem { get; set; }
    public string MediaId { get; set; } = "";
    public string Site { get; set; } = "";
    public string Title { get; set; } = "";
    public string? Picture { get; set; }
    public double? Seconds { get; set; }
    public required DownloadChoice Choice { get; init; }
    public long? ExpectedBytes { get; set; }

    /// <summary>The list it came from, for the folder and the number in the name.</summary>
    public string ListTitle { get; set; } = "";
    public int? ListNumber { get; set; }
    public int? ListCount { get; set; }

    public required string Folder { get; init; }
    public JobState State { get; set; }
    public YtDlp.FailureKind? Failure { get; set; }
    public YtDlp.Remedy Remedy { get; set; }
    public string FailureDetail { get; set; } = "";
    public IReadOnlyList<string> Files { get; set; } = [];
    public DateTimeOffset AddedAt { get; set; }
    public DateTimeOffset? EndedAt { get; set; }

    /// <summary>The same video in the same form. "Already there" means that this one's file still exists.</summary>
    public string Key => MakeKey(Site, MediaId, Link, ListItem, Choice);

    public static string MakeKey(string site, string mediaId, string link, int? listItem, DownloadChoice choice)
    {
        // For a file that is just somewhere on the web the id is its name, and "master" or "video" is everywhere.
        var isOwnId = mediaId.Length > 0 && site.Length > 0 && site is not "HTML5MediaEmbed";
        var what = isOwnId ? site.ToLowerInvariant() + ":" + mediaId : link + "#" + listItem;
        var form = choice.AudioOnly ? "audio-" + choice.Audio.ToString().ToLowerInvariant() : "video-" + (choice.MaxHeight?.ToString(System.Globalization.CultureInfo.InvariantCulture) ?? (choice.AnyCodec ? "best" : "plain"));
        var part = choice.Part is { IsEmpty: false } p
            ? "|" + string.Create(System.Globalization.CultureInfo.InvariantCulture, $"{p.Start}-{p.End}") + string.Join('/', p.Chapters)
            : "";
        return what + "|" + form + part;
    }
}

/// <summary>How a running download is doing. Not saved.</summary>
public sealed record JobProgress(YtDlp.Step Step, double? Share, long Bytes, double? BytesPerSecond, double? SecondsLeft, string Note = "");
