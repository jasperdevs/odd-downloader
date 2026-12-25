using OddDownloader.Engine.YtDlp;

namespace OddDownloader.Tests;

public class FailureTests
{
    [Theory]
    [InlineData("ERROR: [youtube] a: Private video. Sign in if you've been granted access to this video. Use --cookies-from-browser or --cookies for the authentication.", FailureKind.Private)]
    [InlineData("ERROR: [youtube] a: Sign in to confirm you’re not a bot. Use --cookies-from-browser or --cookies for the authentication.", FailureKind.NeedsSignIn)]
    [InlineData("ERROR: [youtube] a: Sign in to confirm your age. This video may be inappropriate for some users.", FailureKind.NeedsSignIn)]
    [InlineData("ERROR: [youtube] a: Join this channel to get access to members-only content like this video, and other exclusive perks.", FailureKind.NeedsSignIn)]
    [InlineData("ERROR: [youtube] a: Video unavailable", FailureKind.Removed)]
    [InlineData("ERROR: [youtube] a: Video unavailable. The uploader has not made this video available in your country", FailureKind.NotInCountry)]
    [InlineData("ERROR: [x] a: This video is not available from your location due to geo restriction", FailureKind.NotInCountry)]
    [InlineData("ERROR: [x] a: This video is DRM protected", FailureKind.Protected)]
    [InlineData("ERROR: Unsupported URL: https://example.com/", FailureKind.NotSupported)]
    [InlineData("ERROR: \r[download] Got error: Did not get any data blocks", FailureKind.NothingThere)]
    [InlineData("ERROR: [x] a: No video formats found!; please report this issue on  https://github.com/yt-dlp/yt-dlp/issues", FailureKind.NothingThere)]
    [InlineData("ERROR: [x] a: Unable to extract title; please report this issue on  https://github.com/yt-dlp/yt-dlp/issues", FailureKind.SiteChanged)]
    [InlineData("ERROR: [generic] nothing: Unable to download webpage: HTTP Error 404: Not Found (caused by <HTTPError 404: Not Found>)", FailureKind.Removed)]
    [InlineData("ERROR: [x] a: Unable to download webpage: HTTP Error 429: Too Many Requests (caused by <HTTPError 429: Too Many Requests>)", FailureKind.TooManyRequests)]
    [InlineData("ERROR: unable to download video data: HTTP Error 403: Forbidden", FailureKind.Refused)]
    [InlineData("ERROR: [x] a: Unable to download webpage: [Errno 11001] getaddrinfo failed (caused by TransportError('[Errno 11001] getaddrinfo failed'))", FailureKind.NoNetwork)]
    [InlineData("ERROR: unable to write data: [Errno 28] No space left on device", FailureKind.DiskFull)]
    [InlineData("ERROR: unable to open for writing: [Errno 13] Permission denied: 'x'", FailureKind.CannotWrite)]
    [InlineData("ERROR: ffmpeg not found. Please install or provide the path using --ffmpeg-location", FailureKind.HelperMissing)]
    [InlineData("ERROR: [x] a: Requested format is not available. Use --list-formats for a list of available formats", FailureKind.FormatGone)]
    [InlineData("ERROR: [youtube] a: This live event will begin in 3 hours.", FailureKind.NotStarted)]
    [InlineData("ERROR: Could not copy Chrome cookie database. See  https://github.com/yt-dlp/yt-dlp/issues/7271  for more info", FailureKind.BrowserLocked)]
    [InlineData("ERROR: Failed to decrypt with DPAPI. See  https://github.com/yt-dlp/yt-dlp/issues/10927  for more info", FailureKind.BrowserLocked)]
    [InlineData("ERROR: something new", FailureKind.Unknown)]
    [InlineData("", FailureKind.Unknown)]
    public void SaysWhy(string line, FailureKind expected) => Assert.Equal(expected, FailureReader.Read([line]).Kind);

    [Fact]
    public void AnErrorExplainsMoreThanAWarning()
    {
        var failure = FailureReader.Read(["WARNING: [youtube] a: Signature solving failed: Some (or all) formats may be missing.", "ERROR: [youtube] a: Private video"]);
        Assert.Equal(FailureKind.Private, failure.Kind);
        Assert.StartsWith("ERROR", failure.Detail);
    }

    [Fact]
    public void EveryReasonHasWords()
    {
        foreach (var kind in Enum.GetValues<FailureKind>())
        {
            var (title, help) = FailureWords.Say(kind);
            Assert.NotEmpty(title);
            Assert.DoesNotContain("—", title + help);
        }
    }
}
