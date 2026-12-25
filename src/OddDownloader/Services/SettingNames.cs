using System.Globalization;
using System.IO;
using OddDownloader.Engine.Files;
using OddDownloader.Engine.Media;
using OddDownloader.Engine.YtDlp;

namespace OddDownloader.Services;

/// <summary>One setting for the command line.</summary>
/// <param name="Title">What the window calls it.</param>
/// <param name="Values">What it can be, for the help and for a value that makes no sense.</param>
/// <param name="Read">The value as it is saved, or null when it makes no sense.</param>
internal sealed record SettingName(string Name, string Title, string Values, Func<Preferences, string> Get, Func<string, string?> Read, Action<Preferences, string> Put);

/// <summary>All settings of the window under names that can be typed.</summary>
internal static class SettingNames
{
    public const string Terminal = "terminal", SignIn = "sign-in";

    /// <summary>What the command line asks of an open window to change one.</summary>
    public const string SetInWindow = "set";

    public static readonly IReadOnlyList<SettingName> All =
    [
        new("kind", "Video or audio", "video or audio", s => s.AudioOnly ? "audio" : "video", v => v.ToLowerInvariant() is "video" or "audio" ? v.ToLowerInvariant() : null, (s, v) => s.AudioOnly = v == "audio"),
        new("quality", "Quality", "plays-everywhere, best, or a height such as 1080", s => s.MaxHeight is { } h ? Text(h) : s.AnyCodec ? "best" : "plays-everywhere",
            v => v.ToLowerInvariant() is "best" or "plays-everywhere" ? v.ToLowerInvariant() : Whole(v.TrimEnd('p', 'P'), 100, 9999), (s, v) => (s.MaxHeight, s.AnyCodec) = (char.IsAsciiDigit(v[0]) ? Number(v) : null, v == "best")),
        new("format", "Format", string.Join(", ", Enum.GetNames<VideoKind>().Select(n => n.ToLowerInvariant())) + ", or subtitles for nothing else", s => s.OnlySubtitles ? "subtitles" : s.Video.ToString().ToLowerInvariant(),
            v => v.ToLowerInvariant() is var kind && kind == "subtitles" || Enum.GetNames<VideoKind>().Contains(v, StringComparer.OrdinalIgnoreCase) ? v.ToLowerInvariant() : null,
            (s, v) => { s.OnlySubtitles = v == "subtitles"; if (!s.OnlySubtitles) s.Video = Enum.Parse<VideoKind>(v, true); }),
        new("audio-quality", "Quality", "best, or kilobits per second from 32 to 512", s => s.AudioRate is { } rate ? Text(rate) : "best", v => v == "best" ? v : Whole(v, 32, 512), (s, v) => s.AudioRate = v == "best" ? null : Number(v)),
        One("audio-format", "Format", s => s.Audio, (s, v) => s.Audio = v),
        Switch("auto", "Auto", s => s.Auto, (s, on) => s.Auto = on),
        Switch("many-links", "Many links", s => s.ManyLinks, (s, on) => s.ManyLinks = on),
        Switch("notice-links", "Notice copied links", s => s.NoticeLinks, (s, on) => s.NoticeLinks = on),
        new("search-site", "Search on", string.Join(" or ", YtDlpArgs.Searches.Keys), s => s.SearchSite, v => YtDlpArgs.Searches.ContainsKey(v) ? v.ToLowerInvariant() : null, (s, v) => s.SearchSite = v),
        new("folder", "Folder", "a folder, or default", s => s.RealFolder, v => v.Length == 0 ? null : v == "default" ? "default" : Path.GetFullPath(v), (s, v) => s.Folder = v == "default" ? "" : v),
        new("at-once", "Downloads at the same time", "a number from 1 to 10", s => Text(s.AtOnce), v => Whole(v, 1, 10), (s, v) => s.AtOnce = Number(v)),
        new("speed-limit", "Speed limit", "a size for each second such as 2MB, or off", s => s.SpeedLimit is { } n ? n.ToString(CultureInfo.InvariantCulture) : "off", Speed,
            (s, v) => s.SpeedLimit = v == "off" ? null : long.Parse(v, CultureInfo.InvariantCulture)),
        new("file-names", "File names", "a pattern of " + string.Join(", ", NamePattern.Names.Select(n => "{" + n + "}")), s => s.FileNames, v => NamePattern.Check(v) is null ? v : null, (s, v) => s.FileNames = v),
        Switch("details", "Details", s => s.Details, (s, on) => s.Details = on),
        Switch("cover", "Cover", s => s.Cover, (s, on) => s.Cover = on),
        Switch("chapters", "Chapters", s => s.Chapters, (s, on) => s.Chapters = on),
        Switch("subtitles", "Subtitles", s => s.Subtitles, (s, on) => s.Subtitles = on),
        new("subtitle-languages", "Languages", "short codes such as en,de", s => string.Join(',', Preferences.Languages(s.SubtitleLanguages)), Codes, (s, v) => s.SubtitleLanguages = v),
        Switch("subtitle-files", "Save them beside the video", s => s.SubtitleFiles, (s, on) => s.SubtitleFiles = on),
        Switch("automatic-subtitles", "Also automatic ones", s => s.AutoSubtitles, (s, on) => s.AutoSubtitles = on),
        new("sound-language", "Language of the sound", "original, or a short code such as es", s => s.SoundLanguage.Length > 0 ? s.SoundLanguage : "original", v => v.Equals("original", StringComparison.OrdinalIgnoreCase) ? "original" : Codes(v) is { } code && !code.Contains(',') ? code : null,
            (s, v) => s.SoundLanguage = v == "original" ? "" : v),
        One("sponsor-parts", "Sponsor parts", s => s.Sponsors, (s, v) => s.Sponsors = v),
        Switch("playlist-folders", "A folder for each playlist", s => s.ListFolders, (s, on) => s.ListFolders = on),
        new(SignIn, "Use the sign-in of my browser", "off, " + string.Join(", ", YtDlpSetup.Browsers), s => s.SignInBrowser ?? "off",
            v => v == "off" || YtDlpSetup.Browsers.Contains(v) ? v : null, (s, v) => s.SignInBrowser = v == "off" ? null : v),
        Switch("daily-yt-dlp", "Use the daily yt-dlp when needed", s => s.DailyWhenNeeded, (s, on) => s.DailyWhenNeeded = on),
        new("yt-dlp-options", "Options for yt-dlp", "options such as \"-N 8\", or off", s => s.YtDlpOptions.Length > 0 ? s.YtDlpOptions : "off", v => v.Trim() is "off" or "" ? "off" : PassedOn.TryRead(v, out _, out _) ? v.Trim() : null,
            (s, v) => s.YtDlpOptions = v == "off" ? "" : v),
        Switch("keep-going", "Keep going when the window is closed", s => s.KeepRunning, (s, on) => s.KeepRunning = on),
        Switch("tell-when-done", "Tell me when a download is done", s => s.TellWhenDone, (s, on) => s.TellWhenDone = on),
        new("scale", "UI scale", "a number from 80 to 140", s => Text((int)Math.Round(s.UiScale * 100)), v => Whole(v.TrimEnd('%', ' '), 80, 140), (s, v) => s.UiScale = Number(v) / 100d),
        Switch("animations", "Disable animations", s => !s.NoAnimations, (s, on) => s.NoAnimations = !on),
        Switch("look-for-updates", "Look for updates when it starts", s => s.CheckForUpdates, (s, on) => s.CheckForUpdates = on),
        Switch("show-news", "Show what's new after an update", s => s.ShowNews, (s, on) => s.ShowNews = on),
        Switch(Terminal, "Use in the terminal", _ => TerminalCommand.IsPossible && TerminalCommand.IsOn, (s, on) => s.Terminal = on),
    ];

    public static SettingName? Find(string name) => All.FirstOrDefault(s => s.Name.Equals(name, StringComparison.OrdinalIgnoreCase));

    private static SettingName Switch(string name, string title, Func<Preferences, bool> get, Action<Preferences, bool> put) => new(name, title, "on or off",
        s => get(s) ? "on" : "off", v => v.ToLowerInvariant() is "on" or "true" or "yes" ? "on" : v.ToLowerInvariant() is "off" or "false" or "no" ? "off" : null, (s, v) => put(s, v == "on"));

    /// <summary>One of a few, under the names that they have in the program.</summary>
    private static SettingName One<T>(string name, string title, Func<Preferences, T> get, Action<Preferences, T> put) where T : struct, Enum => new(name, title, string.Join(", ", Enum.GetNames<T>().Select(n => n.ToLowerInvariant())),
        s => get(s).ToString().ToLowerInvariant(), v => v.All(char.IsAsciiLetterOrDigit) && !char.IsAsciiDigit(v.FirstOrDefault()) && Enum.TryParse<T>(v, true, out var one) ? one.ToString().ToLowerInvariant() : null, (s, v) => put(s, Enum.Parse<T>(v, true)));

    private static string Text(int number) => number.ToString(CultureInfo.InvariantCulture);
    private static int Number(string text) => int.Parse(text, CultureInfo.InvariantCulture);
    private static string? Whole(string text, int from, int to) =>
        int.TryParse(text, NumberStyles.None, CultureInfo.InvariantCulture, out var number) && number >= from && number <= to ? Text(number) : null;

    private static string? Speed(string text)
    {
        if (text is "off" or "0") return "off";
        var unit = text.ToUpperInvariant().TrimEnd('B').TrimEnd();
        var times = unit.Length == 0 ? 0 : unit[^1] switch { 'K' => 1 << 10, 'M' => 1 << 20, 'G' => 1 << 30, _ => 1 };
        return double.TryParse(times > 1 ? unit[..^1] : unit, NumberStyles.AllowDecimalPoint | NumberStyles.AllowTrailingWhite, CultureInfo.InvariantCulture, out var number) && number * times is >= 1000 and < 1e12
            ? ((long)(number * times)).ToString(CultureInfo.InvariantCulture) : null;
    }

    internal static string? Codes(string text)
    {
        var parts = text.Split([',', ' ', ';'], StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries);
        var codes = Preferences.Languages(text);
        return parts.Length > 0 && parts.All(p => codes.Contains(p, StringComparer.OrdinalIgnoreCase)) ? string.Join(',', codes) : null;
    }
}
