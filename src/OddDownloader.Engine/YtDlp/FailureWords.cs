namespace OddDownloader.Engine.YtDlp;

/// <summary>What went wrong and what helps, in plain words. English; the window translates it.</summary>
public static class FailureWords
{
    /// <summary>The short word for programs: "needs-sign-in". It never changes.</summary>
    public static string Name<T>(T kind) where T : struct, Enum => System.Text.Json.JsonNamingPolicy.KebabCaseLower.ConvertName(kind.ToString());

    /// <summary>Both parts as sentences, for a terminal.</summary>
    public static string Sentence(FailureKind kind)
    {
        var (title, help) = Say(kind);
        return title + "." + (help.Length == 0 ? "" : " " + help + (help[^1] is '.' or '/' ? "" : "."));
    }

    public static (string Title, string Help) Say(FailureKind kind) => kind switch
    {
        FailureKind.Private => ("This video is private", "Only people its owner has invited can see it."),
        FailureKind.Removed => ("This video is gone", "It was deleted, or the link has a mistake in it."),
        FailureKind.NeedsSignIn => ("The site wants you to sign in", "Open the link in your browser to check. You can let OddDownloader use that sign-in in Settings."),
        FailureKind.NotInCountry => ("Not available in your country", "Its owner has limited where it can be watched."),
        FailureKind.Protected => ("This video is copy-protected", "OddDownloader does not get around copy protection."),
        FailureKind.NotSupported => ("No video found on this page", "Open the video itself and copy the link from there."),
        FailureKind.NothingThere => ("There is no video here", "Check that the link leads to a post with a video or sound."),
        FailureKind.SiteChanged => ("The site has changed", "The downloader needs an update for it. One usually comes within a few days."),
        FailureKind.TooManyRequests => ("Too many downloads from this site", "It has stopped answering you for a while. Try again in an hour."),
        FailureKind.Refused => ("The site refused the download", "Try again later. If it keeps happening, the site has probably changed."),
        FailureKind.NoNetwork => ("No connection to the site", "Check the link and your internet connection, then try again."),
        FailureKind.DiskFull => ("Not enough space", "Free some space or choose another folder. It goes on where it stopped."),
        FailureKind.CannotWrite => ("The file could not be saved", "Choose another folder, or check that this one is not write-protected."),
        FailureKind.HelperMissing => ("A part could not be downloaded", "OddDownloader needs yt-dlp and FFmpeg. Check your connection, then try again."),
        FailureKind.HelperBroken => ("The file could not be finished", "Try again. If it keeps happening, paste the link once more, with another quality."),
        FailureKind.LiveNow => ("This is live now", "Paste its own link to record it, or wait until the stream is over."),
        FailureKind.NothingRecorded => ("Nothing was recorded", "The stream had not begun to come in. Try again."),
        FailureKind.NotStarted => ("This has not started yet", "You can download it when it is over."),
        FailureKind.FormatGone => ("This quality is gone", "Add the link again to see what there is now."),
        FailureKind.BrowserLocked => ("Your browser keeps its sign-in locked", "Close the browser completely and try again. On Windows, only Firefox works for sure."),
        FailureKind.BadLink => ("This is not a link to a page", "A link starts with https://"),
        FailureKind.Stopped => ("Stopped", ""),
        FailureKind.FileGone => ("The file is gone", "It was moved or deleted before it could be converted."),
        FailureKind.CannotConvert => ("The file could not be converted", "Choose another format. The file itself stays as it is."),
        FailureKind.NoSubtitles => ("No subtitles in your languages", "Settings has the languages to look for."),
        _ => ("This did not work", "Try again. The details say what the downloader reported."),
    };
}
