using System.Text.RegularExpressions;

namespace OddDownloader.Engine.Links;

/// <summary>Finds the links in pasted or dropped text. Only what is plainly a web address gets to yt-dlp.</summary>
public static partial class LinkReader
{
    /// <summary>More than this in one paste is a mistake, not a wish.</summary>
    public const int Most = 500;

    private const int LongestLink = 4096;

    /// <summary>An apostrophe can be part of an address. It only ends one that begins after an apostrophe too, as in the source of a page.</summary>
    [GeneratedRegex(@"(?<=')https?://[^\s<>""'`\u0000-\u001F]+|https?://[^\s<>""`\u0000-\u001F]+", RegexOptions.IgnoreCase | RegexOptions.CultureInvariant)]
    private static partial Regex LinkPattern();

    [GeneratedRegex(@"^(?:www\.)?(?:[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?\.)+[a-z]{2,24}(?:[/?#][^\s]*)?$", RegexOptions.IgnoreCase | RegexOptions.CultureInvariant)]
    private static partial Regex BareAddress();

    /// <summary>A line that is nothing but the address of a file with real spaces in its name.</summary>
    [GeneratedRegex(@"^[ \t]*https?://[^\s<>""]+/[^\r\n<>""/:?#]* [^\r\n<>""/:?#]*\.(?:mp4|mkv|webm|mov|m4v|avi|mp3|m4a|opus|ogg|flac|wav|m3u8)(?=[ \t]*\r?$)", RegexOptions.IgnoreCase | RegexOptions.CultureInvariant | RegexOptions.Multiline, 1000)]
    private static partial Regex FileAddress();

    /// <summary>Every link in the text, in order, each one once.</summary>
    public static IReadOnlyList<string> Find(string? text)
    {
        var found = new List<string>();
        if (string.IsNullOrWhiteSpace(text)) return found;

        text = FileAddress().Replace(text, m => m.Value.Replace(" ", "%20"));
        var seen = new HashSet<string>(StringComparer.Ordinal);
        foreach (Match match in LinkPattern().Matches(text))
        {
            if (TryClean(match.Value, out var link) && seen.Add(link))
            {
                found.Add(link);
                if (found.Count >= Most) return found;
            }
        }

        if (found.Count > 0) return found;

        // "example.com/watch?v=1" without the https:// in front, one per line.
        foreach (var line in text.Split('\n', StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries))
        {
            if (line.Length <= LongestLink && BareAddress().IsMatch(line)
                && TryClean("https://" + line, out var link) && seen.Add(link))
            {
                found.Add(link);
                if (found.Count >= Most) break;
            }
        }

        return found;
    }

    /// <summary>
    /// True for an http or https address with a host. Everything else is refused: yt-dlp also understands
    /// "ytsearch:", file paths and its own options, and none of those may come from a paste.
    /// </summary>
    public static bool TryClean(string? raw, out string link)
    {
        link = "";
        if (string.IsNullOrWhiteSpace(raw)) return false;

        var text = raw.Trim().TrimEnd('.', ',', ';', ')', ']', '}', '>', '!', '?', '\'', '"');
        // A closing bracket belongs to the link when it has its opening one: .../Film_(2008)
        if (raw.Trim().EndsWith(')') && Count(text, '(') > Count(text, ')')) text += ")";

        if (text.Length is 0 or > LongestLink) return false;
        if (!Uri.TryCreate(text, UriKind.Absolute, out var uri)) return false;
        if (uri.Scheme != Uri.UriSchemeHttp && uri.Scheme != Uri.UriSchemeHttps) return false;
        if (string.IsNullOrEmpty(uri.Host)) return false;
        if (!string.IsNullOrEmpty(uri.UserInfo)) return false;

        foreach (var c in text)
            if (char.IsControl(c) || char.IsWhiteSpace(c)) return false;

        link = uri.AbsoluteUri;
        return true;
    }

    /// <summary>True for a link to one video that was opened from a list, so that both can be offered.</summary>
    public static bool IsVideoInList(string link)
    {
        if (!Uri.TryCreate(link, UriKind.Absolute, out var uri)) return false;
        var query = uri.Query.TrimStart('?').Split('&');
        var hasList = query.Any(p => p.StartsWith("list=", StringComparison.Ordinal) && p.Length > 5);
        var hasVideo = query.Any(p => p.StartsWith("v=", StringComparison.Ordinal) && p.Length > 2) || uri.Host.Equals("youtu.be", StringComparison.OrdinalIgnoreCase);
        return hasList && hasVideo;
    }

    /// <summary>The site that asks a small riddle in JavaScript before it gives out its files. Deno solves it.</summary>
    public static bool NeedsJavaScript(string link)
    {
        if (!Uri.TryCreate(link, UriKind.Absolute, out var uri)) return false;
        var host = uri.Host;
        return host.Equals("youtu.be", StringComparison.OrdinalIgnoreCase)
            || host.Equals("youtube.com", StringComparison.OrdinalIgnoreCase) || host.EndsWith(".youtube.com", StringComparison.OrdinalIgnoreCase)
            || host.Equals("youtube-nocookie.com", StringComparison.OrdinalIgnoreCase) || host.EndsWith(".youtube-nocookie.com", StringComparison.OrdinalIgnoreCase);
    }

    private static int Count(string text, char wanted)
    {
        var count = 0;
        foreach (var c in text) if (c == wanted) count++;
        return count;
    }
}
