namespace OddDownloader.Engine.YtDlp;

/// <summary>
/// Options that somebody passes on to yt-dlp. A list of what may, not of what may not: yt-dlp gets new options every
/// month. Left out on purpose is what OddDownloader does by itself (names, folders, what is printed), what starts other
/// programs or reads other settings, signs in with a password, or hides who is downloading.
/// </summary>
public static class PassedOn
{
    /// <summary>The option, and how many values it takes.</summary>
    public static readonly IReadOnlyDictionary<string, int> Known = new Dictionary<string, int>(StringComparer.Ordinal)
    {
        ["--format"] = 1, ["--format-sort"] = 1, ["--prefer-free-formats"] = 0, ["--check-formats"] = 0,
        ["--video-multistreams"] = 0, ["--audio-multistreams"] = 0, ["--merge-output-format"] = 1,
        ["--remux-video"] = 1, ["--recode-video"] = 1, ["--audio-quality"] = 1, ["--postprocessor-args"] = 1,
        ["--sponsorblock-remove"] = 1, ["--sponsorblock-mark"] = 1, ["--remove-chapters"] = 1, ["--force-keyframes-at-cuts"] = 0,
        ["--write-subs"] = 0, ["--write-auto-subs"] = 0, ["--embed-subs"] = 0, ["--sub-langs"] = 1, ["--sub-format"] = 1, ["--convert-subs"] = 1,
        ["--parse-metadata"] = 1, ["--replace-in-metadata"] = 3, ["--convert-thumbnails"] = 1, ["--embed-info-json"] = 0,
        ["--concurrent-fragments"] = 1, ["--retries"] = 1, ["--fragment-retries"] = 1, ["--extractor-retries"] = 1, ["--retry-sleep"] = 1,
        ["--throttled-rate"] = 1, ["--buffer-size"] = 1, ["--http-chunk-size"] = 1, ["--socket-timeout"] = 1,
        ["--sleep-requests"] = 1, ["--sleep-interval"] = 1, ["--max-sleep-interval"] = 1, ["--sleep-subtitles"] = 1,
        ["--min-filesize"] = 1, ["--max-filesize"] = 1, ["--abort-on-unavailable-fragments"] = 0,
        ["--force-ipv4"] = 0, ["--force-ipv6"] = 0, ["--referer"] = 1, ["--extractor-args"] = 1,
    };

    private static readonly Dictionary<string, string> Short = new(StringComparer.Ordinal)
    {
        ["-f"] = "--format", ["-S"] = "--format-sort", ["-N"] = "--concurrent-fragments", ["-R"] = "--retries", ["-4"] = "--force-ipv4", ["-6"] = "--force-ipv6",
    };

    /// <summary>The same for one line of text, as it is typed into a terminal: spaces separate, and quotes keep together.</summary>
    public static bool TryRead(string text, out IReadOnlyList<string> options, out string problem)
    {
        (options, problem) = ([], "");
        try { options = Read(Split(text)); return true; }
        catch (FormatException e) { problem = e.Message; return false; }
    }

    private static List<string> Split(string text)
    {
        var words = new List<string>();
        var word = new System.Text.StringBuilder();
        var (quote, isWord) = ('\0', false);
        foreach (var c in text)
        {
            if (quote != '\0') { if (c == quote) quote = '\0'; else word.Append(c); }
            else if (c is '"' or '\'') (quote, isWord) = (c, true);
            else if (char.IsWhiteSpace(c)) { if (isWord) { words.Add(word.ToString()); word.Clear(); isWord = false; } }
            else { word.Append(c); isWord = true; }
        }
        if (quote != '\0') throw new FormatException($"A {quote} is missing at the end.");
        if (isWord) words.Add(word.ToString());
        return words;
    }

    /// <summary>The options as yt-dlp gets them. Throws a FormatException that says which one can't be passed on.</summary>
    public static List<string> Read(IReadOnlyList<string> typed)
    {
        var args = new List<string>();
        for (var i = 0; i < typed.Count; i++)
        {
            var cut = typed[i].StartsWith("--", StringComparison.Ordinal) ? typed[i].IndexOf('=') : -1;
            var name = cut < 0 ? typed[i] : typed[i][..cut];
            name = Short.GetValueOrDefault(name, name);
            if (!Known.TryGetValue(name, out var values))
                throw new FormatException(name.StartsWith('-') ? $"{name} can't be passed on to yt-dlp." : $"\"{name}\" is no option of yt-dlp.");
            if (cut >= 0 && values != 1)
                throw new FormatException($"{name} can't be written with \"=\".");
            args.Add(name);
            if (cut >= 0) { args.Add(typed[i][(cut + 1)..]); continue; }
            for (; values > 0; values--)
            {
                if (++i >= typed.Count) throw new FormatException($"{name} needs something after it.");
                args.Add(typed[i]);
            }
        }
        return args;
    }
}
