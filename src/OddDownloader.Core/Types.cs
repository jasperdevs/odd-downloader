using OddDownloader.Engine.Media;

namespace OddDownloader.Engine.Media
{
    // The numbers of all of these are those of the lists in Rust.
    public enum AudioKind { Mp3, M4a, Original, Opus, Flac, Wav }

    /// <summary>The kind of file a video comes in.</summary>
    public enum VideoKind { Mp4, Mkv, WebM }

    /// <summary>Where somebody praises a product in a video. <see cref="More"/> also takes out intros, endings, and people who talk about their own things.</summary>
    public enum SponsorParts { Keep, Mark, Remove, More }

    public enum LiveState { No, LiveNow, NotStarted, JustEnded }

    /// <summary>What to get from a link.</summary>
    public sealed record DownloadChoice
    {
        public bool AudioOnly { get; set; }

        /// <summary>The largest picture wanted, as its shorter side, or null for the best there is.</summary>
        public int? MaxHeight { get; set; }

        /// <summary>Without a <see cref="MaxHeight"/>: the largest picture, also when only newer devices can play it.</summary>
        public bool AnyCodec { get; set; }
        public AudioKind Audio { get; set; } = AudioKind.Mp3;

        /// <summary>Kilobits per second for MP3, M4A and Opus, or null for the best.</summary>
        public int? AudioRate { get; set; }
        public VideoKind Video { get; set; }
        public SponsorParts Sponsors { get; set; }

        /// <summary>More options for yt-dlp.</summary>
        public IReadOnlyList<string> More { get; set; } = [];

        /// <summary>A short code such as "es", or empty for the original.</summary>
        public string SoundLanguage { get; set; } = "";

        /// <summary>The words as .srt files, and no video.</summary>
        public bool OnlySubtitles { get; set; }

        /// <summary>Only this part, or null for all of it.</summary>
        public PartChoice? Part { get; set; }
    }

    /// <summary>A part of a video: from one time to another, or whole chapters.</summary>
    public sealed record PartChoice
    {
        public double? Start { get; set; }
        public double? End { get; set; }
        public IReadOnlyList<string> Chapters { get; set; } = [];
        public bool IsEmpty => Start is null && End is null && Chapters.Count == 0;
    }

    /// <summary>One line of the quality list: a choice, and what is known about the file it gives.</summary>
    public sealed record Offer
    {
        public required DownloadChoice Choice { get; init; }
        public int? Height { get; init; }

        /// <summary>What sites and people call this size: 1920 x 800 is "1080p" too.</summary>
        public int? Name { get; init; }
        public int? FramesPerSecond { get; init; }
        public string Codec { get; init; } = "";
        public long? Bytes { get; init; }
        public bool SizeIsGuess { get; init; }

        /// <summary>False when the file may not play on older phones, televisions and editors.</summary>
        public bool PlaysEverywhere { get; init; } = true;
        public bool Hdr { get; init; }
    }

    public sealed record Chapter(string Title, double Start, double End);

    /// <summary>One of the files a site offers for a video. What else is known about it stays in Rust.</summary>
    public readonly record struct MediaFormat(bool HasVideo, bool HasAudio);

    /// <summary>One video of a playlist, channel, thread or post.</summary>
    public sealed record MediaEntry
    {
        public int Number { get; init; }

        /// <summary>Its place in the list, for a video that has no link of its own: one of several in a post.</summary>
        public int? ListItem { get; init; }

        /// <summary>True for a list inside a list, such as the Shorts of a channel.</summary>
        public bool IsList { get; init; }
        public string Id { get; init; } = "";
        public string Title { get; init; } = "";
        public string Link { get; init; } = "";
        public string Site { get; init; } = "";
        public string Uploader { get; init; } = "";
        public string? Picture { get; init; }
        public double? Seconds { get; init; }
        public LiveState Live { get; init; }
    }

    /// <summary>What a link leads to. All of it is in Rust, where it is asked for offers and made into downloads.</summary>
    public sealed record MediaInfo
    {
        public string Id { get; init; } = "";
        public string Title { get; init; } = "";
        public string Link { get; init; } = "";
        public string Site { get; init; } = "";
        public string Uploader { get; init; } = "";
        public string? Picture { get; init; }
        public double? Seconds { get; init; }
        public LiveState Live { get; init; }
        public bool IsList { get; init; }
        public string ListTitle { get; init; } = "";
        public IReadOnlyList<MediaEntry> Entries { get; init; } = [];
        public IReadOnlyList<MediaFormat> Formats { get; init; } = [];
        public IReadOnlyList<Chapter> Chapters { get; init; } = [];
        public IReadOnlyList<string> SubtitleLanguages { get; init; } = [];

        /// <summary>Whether the site has some that a computer has heard.</summary>
        public bool HasAutomaticSubtitles { get; init; }

        internal Kept Kept { get; init; } = null!;

        /// <summary>From what yt-dlp says. For tests: the real ones come from the <see cref="Queue.Fetcher"/>.</summary>
        internal static MediaInfo Parse(string json) => Rust.Run("info_read", new Ask().Text(json), Blocks.Info);

        private IReadOnlyList<Offer>? _offers;

        internal IReadOnlyList<Offer> Offers => _offers ??= Rust.Run("info_offers", new Ask().Kept(Kept), static (ref Answer a) => a.List(Blocks.Offer));
    }
}

namespace OddDownloader.Engine.Queue
{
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

        /// <summary>A file that is here already, and only gets another form. Nothing is downloaded then.</summary>
        public string? Source { get; init; }

        /// <summary>Not before this time, or null for as soon as there is room.</summary>
        public DateTimeOffset? StartAt { get; set; }

        /// <summary>A stream that was live when the link was given. It is recorded until it is over, or until somebody ends it.</summary>
        public bool Live { get; set; }

        /// <summary>The recording was ended. What is there becomes the file.</summary>
        public bool Stopped { get; set; }

        /// <summary>How far a paused one had come, from 0 to 1.</summary>
        public double? Came { get; set; }

        /// <summary>The size of the picture that it has, or will have as far as anybody knows.</summary>
        public int? Height { get; set; }

        /// <summary>What was left out so that the rest works, as a sentence, or empty.</summary>
        public string Note { get; set; } = "";

        /// <summary>The height to ask for when it is not the one of the choice: a wide film that is called 1080p has 800.</summary>
        public int? Pick { get; init; }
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

        public static string MakeKey(string site, string mediaId, string link, int? listItem, DownloadChoice choice) =>
            Rust.Run("make_key", new Ask().Text(site).Text(mediaId).Text(link).Maybe(listItem).Put(choice), static (ref Answer a) => a.Text());
    }

    /// <summary>How a running download is doing. Not saved.</summary>
    public sealed record JobProgress(YtDlp.Step Step, double? Share, long Bytes, double? BytesPerSecond, double? SecondsLeft, string Note = "")
    {
        /// <summary>How long a stream has been recorded.</summary>
        public double? Recorded { get; init; }
    }

    /// <summary>A playlist or a channel whose new videos come by themselves.</summary>
    public sealed record Followed
    {
        public required string Id { get; init; }
        public required string Link { get; init; }
        public string Title { get; init; } = "";
        public required DownloadChoice Choice { get; init; }
        public required string Folder { get; init; }
        public DateTimeOffset? LookedAt { get; init; }

        /// <summary>Why the last look did not work, or null.</summary>
        public YtDlp.FailureKind? Problem { get; init; }
    }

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
        public YtDlp.Failure? Problem { get; init; }
    }

    /// <summary>A link or a download that did not work, with the reason in terms a person can use.</summary>
    public sealed class FetchException(YtDlp.Failure failure) : Exception(failure.Kind + ": " + failure.Detail)
    {
        public YtDlp.Failure Failure => failure;
    }
}

namespace OddDownloader.Engine.YtDlp
{
    public enum Step { Loading, Joining, MakingAudio, WritingDetails, Cutting, Converting, Finishing, Recording }

    /// <summary>Why a link did not work, in the terms a person thinks in.</summary>
    public enum FailureKind
    {
        Unknown, Private, Removed, NeedsSignIn, NotInCountry, Protected, NotSupported, NothingThere, SiteChanged, TooManyRequests, Refused, NoNetwork, DiskFull,
        CannotWrite, HelperMissing, HelperBroken, LiveNow, NothingRecorded, NotStarted, FormatGone, BrowserLocked, BadLink, Stopped, FileGone, CannotConvert, NoSubtitles,
    }

    /// <summary>What might help, so that the window can offer it as a button.</summary>
    public enum Remedy { None, TryAgain, TryLater, UpdateHelpers, TurnOnSignIn, CloseBrowser, FreeSpace, ChooseFolder, WaitUntilOver }

    public sealed record Failure(FailureKind Kind, Remedy Remedy, string Detail);

    public sealed record RunResult(int ExitCode, IReadOnlyList<string> Output, IReadOnlyList<string> Errors);

    /// <summary>Starts a program. Only for tests, which put recorded output in its place: the real one is in Rust.</summary>
    public interface IProgramRunner
    {
        /// <param name="onOutput">Called for every line the program writes, while it runs.</param>
        Task<RunResult> RunAsync(string program, IReadOnlyList<string> arguments, Action<string>? onOutput, CancellationToken stop, bool keepOutput = true);
    }
}

namespace OddDownloader.Engine.Tools
{
    public enum Tool { YtDlp, Ffmpeg, Deno }

    public static class ToolNames
    {
        public static string Name(this Tool tool) => tool switch { Tool.YtDlp => "yt-dlp", Tool.Ffmpeg => "FFmpeg", _ => "Deno" };
    }

    public sealed record ToolState
    {
        public string? Current { get; init; }
        public string? Previous { get; init; }
        public bool Proven { get; init; }
        public IReadOnlyList<string> Bad { get; init; } = [];
        public DateTimeOffset? CheckedAt { get; init; }
        public DateTimeOffset? InstalledAt { get; init; }
    }

    public readonly record struct ToolProgress(Tool Tool, long Bytes, long? Total, bool Unpacking);

    public sealed class ToolException(string message, Exception? inner = null) : Exception(message, inner);

    /// <summary>The web, for the helpers. Only for tests: the real one is in Rust.</summary>
    public interface IWeb
    {
        /// <summary>Where the address leads, without going there.</summary>
        Task<string> RedirectAsync(string address, CancellationToken stop);
        Task<byte[]> BytesAsync(string address, CancellationToken stop);
        Task SaveAsync(string address, string path, Action<long, long?>? progress, CancellationToken stop);
    }
}
