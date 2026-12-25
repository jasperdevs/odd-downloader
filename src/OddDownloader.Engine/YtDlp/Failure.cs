namespace OddDownloader.Engine.YtDlp;

/// <summary>Why a link did not work, in the terms a person thinks in.</summary>
public enum FailureKind
{
    Unknown,
    Private,
    Removed,
    NeedsSignIn,
    NotInCountry,
    Protected,
    NotSupported,
    NothingThere,
    SiteChanged,
    TooManyRequests,
    Refused,
    NoNetwork,
    DiskFull,
    CannotWrite,
    HelperMissing,
    HelperBroken,
    LiveNow,

    /// <summary>A recording was ended before anything of the stream had come in.</summary>
    NothingRecorded,
    NotStarted,
    FormatGone,
    BrowserLocked,
    BadLink,
    Stopped,

    /// <summary>The file that was to be converted.</summary>
    FileGone,
    CannotConvert,
    NoSubtitles,
}

/// <summary>What might help, so that the window can offer it as a button.</summary>
public enum Remedy { None, TryAgain, TryLater, UpdateHelpers, TurnOnSignIn, CloseBrowser, FreeSpace, ChooseFolder, WaitUntilOver }

public sealed record Failure(FailureKind Kind, Remedy Remedy, string Detail)
{
    /// <summary>True when trying again by itself has a chance.</summary>
    public bool WorthRetrying => Kind is FailureKind.NoNetwork or FailureKind.Unknown or FailureKind.Refused;

    /// <summary>True when a newer yt-dlp is the likely cure.</summary>
    public bool UpdateMayHelp => Kind is FailureKind.SiteChanged or FailureKind.Refused or FailureKind.FormatGone;
}

/// <summary>Reads yt-dlp's error lines. The texts are yt-dlp's own, checked against its source and recorded output.</summary>
public static class FailureReader
{
    public static Failure Read(IEnumerable<string> errorLines)
    {
        Failure? best = null;
        var last = "";
        foreach (var raw in errorLines)
        {
            var line = raw.Trim();
            if (line.Length == 0) continue;
            var isError = line.StartsWith("ERROR:", StringComparison.Ordinal);
            if (isError) last = line;
            else if (last.Length == 0 && !line.StartsWith("WARNING:", StringComparison.Ordinal)) last = line;

            var found = Classify(line);
            if (found is null) continue;
            // The first clear reason on an ERROR line wins; a warning only counts when nothing else explains it.
            if (best is null || (isError && !best.Detail.StartsWith("ERROR:", StringComparison.Ordinal)))
                best = found with { Detail = line };
        }

        return best ?? new Failure(FailureKind.Unknown, Remedy.TryAgain, last);
    }

    private static Failure? Classify(string line)
    {
        if (line.StartsWith("WARNING:", StringComparison.Ordinal))
        {
            // Only warnings that explain a failure which has no ERROR line of its own.
            if (Has(line, "does not pass filter (!is_live)")) return Make(FailureKind.LiveNow, Remedy.WaitUntilOver);
            return null;
        }

        if (Has(line, "does not pass filter (!is_live)")) return Make(FailureKind.LiveNow, Remedy.WaitUntilOver);

        if (Has(line, "No space left on device") || Has(line, "[Errno 28]") || Has(line, "not enough space on the disk") || Has(line, "Disk quota exceeded"))
            return Make(FailureKind.DiskFull, Remedy.FreeSpace);

        if (Has(line, "DRM") || Has(line, "Widevine")) return Make(FailureKind.Protected, Remedy.None);

        if (Has(line, "Could not copy") && Has(line, "cookie") || Has(line, "database is locked") || Has(line, "Failed to decrypt with DPAPI")
            || Has(line, "could not find") && Has(line, "cookies database") || Has(line, "unsupported browser"))
            return Make(FailureKind.BrowserLocked, Remedy.CloseBrowser);

        if (Has(line, "This live event will begin") || Has(line, "Premieres in") || Has(line, "This live event has not started")
            || Has(line, "is not currently live") || Has(line, "The channel is not currently live") || Has(line, "is offline"))
            return Make(FailureKind.NotStarted, Remedy.TryLater);

        if (Has(line, "Private video") || Has(line, "video is private") || Has(line, "This video is private") || Has(line, "is private")
            || Has(line, "private account") || Has(line, "protected tweets") || Has(line, "This account is private"))
            return Make(FailureKind.Private, Remedy.TurnOnSignIn);

        if (Has(line, "in your country") || Has(line, "not available from your location") || Has(line, "geo restrict")
            || Has(line, "geo-restrict") || Has(line, "geo restriction") || Has(line, "georestricted") || Has(line, "geoblocked") || Has(line, "geo-blocked")
            || Has(line, "not available in your region") || Has(line, "is not available in your location")
            || Has(line, "available in your territory") || Has(line, "only available in"))
            return Make(FailureKind.NotInCountry, Remedy.None);

        if (Has(line, "Sign in to confirm") || Has(line, "age-restricted") || Has(line, "age restricted") || Has(line, "confirm your age")
            || Has(line, "--cookies-from-browser") || Has(line, "--cookies ") || Has(line, "login required") || Has(line, "Login required")
            || Has(line, "requires authentication") || Has(line, "members-only") || Has(line, "members only") || Has(line, "Join this channel")
            || Has(line, "only available for registered users") || Has(line, "You need to log in") || Has(line, "requires login")
            || Has(line, "is only available to subscribers") || Has(line, "account credentials") || Has(line, "NSFW tweet")
            || Has(line, "premium") && Has(line, "only") || Has(line, "requires payment") || Has(line, "purchase") || Has(line, "rental"))
            return Make(FailureKind.NeedsSignIn, Remedy.TurnOnSignIn);

        if (Has(line, "HTTP Error 429") || Has(line, "Too Many Requests") || Has(line, "rate-limit") || Has(line, "rate limit"))
            return Make(FailureKind.TooManyRequests, Remedy.TryLater);

        if (Has(line, "ffmpeg not found") || Has(line, "ffprobe and ffmpeg not found") || Has(line, "ffmpeg is not installed")
            || Has(line, "You have requested merging of multiple formats but ffmpeg is not installed") || Has(line, "ffprobe not found"))
            return Make(FailureKind.HelperMissing, Remedy.UpdateHelpers);

        if (Has(line, "Video unavailable") || Has(line, "has been removed") || Has(line, "was removed") || Has(line, "been deleted")
            || Has(line, "no longer available") || Has(line, "has been terminated") || Has(line, "account associated with this video has been")
            || Has(line, "HTTP Error 404") || Has(line, "HTTP Error 410") || Has(line, "does not exist") || Has(line, "Video not found")
            || Has(line, "This video is unavailable") || Has(line, "This video is not available") || Has(line, "copyright claim")
            || Has(line, "The uploader has not made this video available") || Has(line, "Not found"))
            return Make(FailureKind.Removed, Remedy.None);

        if (Has(line, "Unsupported URL")) return Make(FailureKind.NotSupported, Remedy.UpdateHelpers);

        if (Has(line, "No video formats found") || Has(line, "No video could be found") || Has(line, "There is no video in this")
            || Has(line, "Did not get any data blocks") || Has(line, "The downloaded file is empty") || Has(line, "There's no video in this") || Has(line, "No media found") || Has(line, "no formats found"))
            return Make(FailureKind.NothingThere, Remedy.None);

        if (Has(line, "is not a valid URL") || Has(line, "Invalid URL")) return Make(FailureKind.BadLink, Remedy.None);

        if (Has(line, "Requested format is not available")) return Make(FailureKind.FormatGone, Remedy.UpdateHelpers);

        if (Has(line, "Postprocessing:") || Has(line, "Conversion failed") || Has(line, "ffmpeg exited with code"))
            return Make(FailureKind.HelperBroken, Remedy.TryAgain);

        if (Has(line, "Permission denied") || Has(line, "[Errno 13]") || Has(line, "Access is denied") || Has(line, "Read-only file system")
            || Has(line, "[WinError 5]") || Has(line, "[WinError 32]") || Has(line, "unable to open for writing"))
            return Make(FailureKind.CannotWrite, Remedy.ChooseFolder);

        if (Has(line, "getaddrinfo failed") || Has(line, "Name or service not known") || Has(line, "Temporary failure in name resolution")
            || Has(line, "nodename nor servname") || Has(line, "Network is unreachable") || Has(line, "No route to host")
            || Has(line, "Connection refused") || Has(line, "timed out") || Has(line, "Connection reset") || Has(line, "Failed to resolve")
            || Has(line, "[Errno 11001]") || Has(line, "[WinError 10060]") || Has(line, "[WinError 10061]") || Has(line, "[WinError 10054]")
            || Has(line, "Unable to connect") || Has(line, "TransportError") || Has(line, "Remote end closed connection")
            || Has(line, "SSL:") || Has(line, "IncompleteRead") || Has(line, "The read operation timed out"))
            return Make(FailureKind.NoNetwork, Remedy.TryAgain);

        if (Has(line, "Unable to extract") || Has(line, "please report this issue") || Has(line, "nsig extraction failed")
            || Has(line, "Signature extraction failed") || Has(line, "Failed to parse JSON") || Has(line, "Failed to extract")
            || Has(line, "confirm you are on the latest version") || Has(line, "An extractor error has occurred")
            || Has(line, "challenge solving failed") || Has(line, "No supported JavaScript runtime") || Has(line, "KeyError")
            || Has(line, "Only images are available") || Has(line, "n challenge"))
            return Make(FailureKind.SiteChanged, Remedy.UpdateHelpers);

        if (Has(line, "HTTP Error 403") || Has(line, "HTTP Error 401") || Has(line, "Forbidden") || Has(line, "HTTP Error 5")
            || Has(line, "blocked") || Has(line, "captcha") || Has(line, "Cloudflare"))
            return Make(FailureKind.Refused, Remedy.UpdateHelpers);

        return null;
    }

    private static Failure Make(FailureKind kind, Remedy remedy) => new(kind, remedy, "");

    private static bool Has(string line, string part) => line.Contains(part, StringComparison.OrdinalIgnoreCase);
}
