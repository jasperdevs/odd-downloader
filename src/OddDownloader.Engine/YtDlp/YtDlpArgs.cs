using System.Globalization;
using System.Text;
using OddDownloader.Engine.Links;
using OddDownloader.Engine.Media;

namespace OddDownloader.Engine.YtDlp;

/// <summary>Where the helpers are and how yt-dlp should behave, the same for every call.</summary>
public sealed record YtDlpSetup
{
    /// <summary>The folder with ffmpeg and ffprobe, or null to let yt-dlp look for them.</summary>
    public string? FfmpegFolder { get; init; }

    /// <summary>The Deno program some sites need to work out where their files are.</summary>
    public string? DenoPath { get; init; }

    /// <summary>yt-dlp keeps what it learned about a site here, so that the next link is faster.</summary>
    public string? CacheFolder { get; init; }

    /// <summary>
    /// The browser whose sign-ins yt-dlp may read, or null. Only set when the person turned it on.
    /// One of <see cref="Browsers"/>; anything else is ignored.
    /// </summary>
    public string? CookiesFromBrowser { get; init; }

    public static readonly string[] Browsers = ["brave", "chrome", "chromium", "edge", "firefox", "opera", "safari", "vivaldi", "whale"];
}

public sealed record DownloadRequest
{
    public required string Link { get; init; }
    public required string WorkFolder { get; init; }
    public required DownloadChoice Choice { get; init; }

    /// <summary>What yt-dlp said about this link a moment ago, or null to ask the site.</summary>
    public string? AnswerFile { get; init; }

    /// <summary>The place in a list, when the link is the list itself (a post with several videos).</summary>
    public int? ListItem { get; init; }

    public bool EmbedDetails { get; init; } = true;
    public bool EmbedChapters { get; init; } = true;
    public bool EmbedCover { get; init; } = true;
    public bool EmbedSubtitles { get; init; }
    public IReadOnlyList<string> SubtitleLanguages { get; init; } = [];

    /// <summary>Bytes per second, or null for no limit.</summary>
    public long? SpeedLimit { get; init; }

    /// <summary>Checked by <see cref="PassedOn"/>. They come last, so they win over the ones above.</summary>
    public IReadOnlyList<string> More { get; init; } = [];
}

/// <summary>
/// Builds the argument list for yt-dlp. Every value is its own argument, handed to the system as a list and never
/// through a shell, and the link always comes last, behind "--", so that nothing in it can be read as an option.
/// </summary>
public static class YtDlpArgs
{
    public const string FileMark = "ODD-FILE";
    public const string ProgressMark = "ODD-LOAD";
    private const string FromAnswer = "--load-info-json";
    public const string StepMark = "ODD-STEP";

    /// <summary>What yt-dlp writes for a field it does not have.</summary>
    public const string Missing = "NA";

    /// <summary>For a yt-dlp that is started ahead. It then reads the real options as text, as if they were in its file of settings.</summary>
    public static readonly string[] Waiting = ["--ignore-config", "--config-locations", "-"];

    /// <summary>The same options for a yt-dlp that is waiting, or null when they are not for one.</summary>
    internal static string? AsText(IReadOnlyList<string> arguments)
    {
        // Only what ends with a link. In a file of settings "--" would also hide what comes behind it, and a link with http in front is never an option.
        if (arguments.Count < 3 || !(arguments[^2] == FromAnswer || (arguments[^2] == "--" && arguments[^1].StartsWith("http", StringComparison.OrdinalIgnoreCase)))) return null;
        var text = new StringBuilder();
        for (var i = 0; i < arguments.Count; i++)
        {
            if (i == arguments.Count - 2 && arguments[i] == "--") continue;
            if (arguments[i].Contains('\0')) return null;
            // As Python's shlex.quote writes it: nothing means anything between single quotes.
            text.Append('\'').Append(arguments[i].Replace("'", "'\"'\"'", StringComparison.Ordinal)).Append("'\n");
        }
        return text.ToString();
    }

    public static List<string> Version() => ["--ignore-config", "--version"];

    /// <summary>Asks what a link leads to. A list comes back with its entries only, which is fast.</summary>
    public static List<string> Probe(string link, YtDlpSetup setup, bool wholeList)
    {
        var args = Common(setup);
        args.AddRange(["--dump-single-json", "--flat-playlist", "--no-warnings"]);
        args.Add(wholeList ? "--yes-playlist" : "--no-playlist");
        End(args, link);
        return args;
    }

    public static List<string> Download(DownloadRequest request, YtDlpSetup setup)
    {
        var args = Common(setup);
        var choice = request.Choice;

        args.AddRange(["--newline", "--progress", "--no-simulate", "--progress-delta", "0.25"]);
        args.AddRange(["--progress-template",
            $"download:{ProgressMark}\t%(progress.status)s\t%(progress.downloaded_bytes)s\t%(progress.total_bytes)s\t%(progress.total_bytes_estimate)s\t%(progress.speed)s\t%(progress.eta)s\t%(progress.fragment_index)s\t%(progress.fragment_count)s"]);
        args.AddRange(["--progress-template", $"postprocess:{StepMark}\t%(progress.postprocessor)s\t%(progress.status)s"]);
        args.AddRange(["--print",
            $"after_move:{FileMark}\t%(filepath)j\t%(title)j\t%(section_title)j\t%(section_start)j\t%(section_end)j\t%(id)j\t%(playlist_index)j"]);

        // In the work folder the names are short and plain. The real name is given when the file is moved into place.
        args.AddRange(["--paths", request.WorkFolder]);
        args.AddRange(["--output", "%(autonumber)s-%(section_number|0)s-%(id).60B.%(ext)s"]);
        args.AddRange(["--restrict-filenames", "--windows-filenames", "--no-mtime", "--continue", "--part"]);

        args.AddRange(["--retries", "10", "--fragment-retries", "10", "--retry-sleep", "exp=1:5", "--concurrent-fragments", "4"]);

        // A stream that is still running has no end to download to.
        args.AddRange(["--match-filters", "!is_live"]);

        if (request.ListItem is { } item and > 0)
            args.AddRange(["--yes-playlist", "--playlist-items", item.ToString(CultureInfo.InvariantCulture)]);
        else
            // A link that turns out to be a list must not fetch all of it: which ones is chosen before.
            args.AddRange(["--no-playlist", "--playlist-items", "1"]);

        if (choice.AudioOnly)
        {
            switch (choice.Audio)
            {
                case AudioKind.Mp3:
                    args.AddRange(["--format", "ba/b", "--extract-audio", "--audio-format", "mp3", "--audio-quality", "0"]);
                    break;
                case AudioKind.M4a:
                    args.AddRange(["--format", "ba[ext=m4a]/ba[acodec^=mp4a]/ba/b", "--extract-audio", "--audio-format", "m4a", "--audio-quality", "0"]);
                    break;
                default:
                    args.AddRange(["--format", "ba/b", "--extract-audio"]);
                    break;
            }
        }
        else
        {
            // "-sr" is a picture the site made bigger itself. It is only taken when there is nothing else.
            var formats = "bv*[format_id!$=-sr]+ba/b[format_id!$=-sr]/bv*+ba/b";
            // When nobody asked for a size, the largest that plays everywhere, unless that one is small.
            if (choice is { MaxHeight: null, AnyCodec: false })
            {
                var plain = string.Create(CultureInfo.InvariantCulture, $"[format_id!$=-sr][vcodec~='^(avc|h264)'][height>={ChoiceMaker.LeastGood}][width>={ChoiceMaker.LeastGood}]");
                formats = $"bv*{plain}+ba/b{plain}/{formats}";
            }
            args.AddRange(["--format", formats]);
            // The original language before a dubbed one. The largest picture up to the one asked for ("res" is its shorter side); then smooth before choppy; then H.264 and AAC, which play
            // everywhere, before codecs that only newer devices know.
            var height = choice.MaxHeight is > 0 ? "res:" + choice.MaxHeight.Value.ToString(CultureInfo.InvariantCulture) : "res";
            args.AddRange(["--format-sort", $"lang,{height},fps,vcodec:h264,acodec:aac"]);
            args.AddRange(["--merge-output-format", "mp4/mkv"]);
        }

        if (request.EmbedDetails) args.Add("--embed-metadata");
        if (request.EmbedChapters) args.Add("--embed-chapters");
        if (request.EmbedCover) args.Add("--embed-thumbnail");
        if (request.EmbedSubtitles && !choice.AudioOnly)
        {
            var languages = SubtitleList(request.SubtitleLanguages);
            if (languages.Length > 0) args.AddRange(["--embed-subs", "--sub-langs", languages]);
        }

        if (choice.Part is { IsEmpty: false } part)
        {
            if (part.Chapters.Count > 0)
            {
                foreach (var chapter in part.Chapters)
                    args.AddRange(["--download-sections", "^" + EscapeForPython(chapter) + "$"]);
            }
            else
            {
                var from = Clock(part.Start ?? 0);
                var to = part.End is { } end ? Clock(end) : "inf";
                args.AddRange(["--download-sections", $"*{from}-{to}"]);
                // Without this the cut lands on the nearest full picture, seconds away from what was asked for.
                args.Add("--force-keyframes-at-cuts");
            }
        }

        if (request.SpeedLimit is { } limit and > 0)
            args.AddRange(["--limit-rate", limit.ToString(CultureInfo.InvariantCulture)]);

        args.AddRange(PassedOn.Read(request.More));
        if (request.AnswerFile is { } answer) args.AddRange([FromAnswer, answer]);
        else End(args, request.Link);
        return args;
    }

    private static List<string> Common(YtDlpSetup setup)
    {
        // The person's own yt-dlp settings and plugins stay out of it: the app has to behave the same for everyone.
        var args = new List<string> { "--ignore-config", "--no-plugin-dirs", "--encoding", "utf-8", "--color", "never", "--socket-timeout", "20" };

        if (!string.IsNullOrEmpty(setup.CacheFolder)) args.AddRange(["--cache-dir", setup.CacheFolder]);
        if (!string.IsNullOrEmpty(setup.FfmpegFolder)) args.AddRange(["--ffmpeg-location", setup.FfmpegFolder]);
        if (!string.IsNullOrEmpty(setup.DenoPath)) args.AddRange(["--js-runtimes", "deno:" + setup.DenoPath]);

        if (setup.CookiesFromBrowser is { } browser && Array.IndexOf(YtDlpSetup.Browsers, browser) >= 0)
            args.AddRange(["--cookies-from-browser", browser]);

        return args;
    }

    private static void End(List<string> args, string link)
    {
        if (!LinkReader.TryClean(link, out var clean))
            throw new ArgumentException("Not a web address.", nameof(link));
        args.Add("--");
        args.Add(clean);
    }

    /// <summary>"en" also takes "en-US" and "en-GB".</summary>
    private static string SubtitleList(IReadOnlyList<string> languages)
    {
        var parts = new List<string>();
        foreach (var language in languages)
        {
            var code = language.Trim();
            if (code.Length is 0 or > 12 || !char.IsAsciiLetter(code[0])) continue;
            if (!code.All(c => char.IsAsciiLetterOrDigit(c) || c == '-' || c == '_')) continue;
            parts.Add(code);
            parts.Add(code + "-.*");
        }
        return string.Join(',', parts.Distinct());
    }

    /// <summary>1:02:03.5 for yt-dlp's time ranges.</summary>
    internal static string Clock(double seconds)
    {
        if (!double.IsFinite(seconds) || seconds < 0) seconds = 0;
        var whole = (long)Math.Floor(seconds);
        var rest = seconds - whole;
        var text = string.Create(CultureInfo.InvariantCulture, $"{whole / 3600}:{whole / 60 % 60:00}:{whole % 60:00}");
        if (rest >= 0.001) text += rest.ToString(".###", CultureInfo.InvariantCulture);
        return text;
    }

    /// <summary>A chapter title as a pattern that matches only itself, the way Python's re.escape writes it.</summary>
    internal static string EscapeForPython(string text)
    {
        var escaped = new StringBuilder(text.Length + 8);
        foreach (var c in text)
        {
            if (c < 128 && !char.IsAsciiLetterOrDigit(c) && c != '_') escaped.Append('\\');
            escaped.Append(c);
        }
        return escaped.ToString();
    }
}
